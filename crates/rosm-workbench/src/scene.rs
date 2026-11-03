//! One latest immutable frame, a merging camera queue and an independent worker lease.
use crate::state::PublishedState;
use rosm_scene::{CameraCommand, SceneConfig, SceneSession};
use std::{
    sync::{Arc, Mutex, Weak},
    thread,
    time::{Duration, Instant},
};
pub struct SceneHandle {
    /// Commands the worker has not read yet. Input faster than the worker
    /// is merged into this queue, never dropped (#259).
    commands: Arc<Mutex<Vec<CameraCommand>>>,
}
impl SceneHandle {
    pub fn start(config: SceneConfig, state: Arc<Mutex<PublishedState>>) -> Self {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let queue: Weak<Mutex<Vec<CameraCommand>>> = Arc::downgrade(&commands);
        thread::spawn(move || {
            let identity = config.identity.clone();
            let result: rosm_scene::Result<()> = (|| {
                let mut session = SceneSession::start(config)?;
                let mut visible = true;
                let mut inspected = Instant::now() - Duration::from_secs(2);
                loop {
                    if state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .scene_identity
                        .as_ref()
                        != Some(&identity)
                    {
                        return Ok(());
                    }
                    // The handle is gone: the scene is closed.
                    let Some(queue) = queue.upgrade() else {
                        return Ok(());
                    };
                    let batch =
                        std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
                    drop(queue);
                    for command in batch {
                        if let CameraCommand::Visible { visible: value } = &command {
                            visible = *value;
                        }
                        let pick = matches!(command, CameraCommand::Pick { .. });
                        let detail = session.command(command)?;
                        if pick {
                            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                            if s.scene_identity.as_ref() == Some(&identity) {
                                s.picked = Some(detail);
                            }
                        }
                    }
                    if visible {
                        if let Some(frame) = session.frame()? {
                            state
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .accept_frame(&identity, frame);
                        }
                        if inspected.elapsed() > Duration::from_secs(1) {
                            let entities = session.scene()?;
                            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                            if s.scene_identity.as_ref() == Some(&identity) {
                                s.scene_diagnostics = entities["diagnostics"].clone();
                                s.entities = Some(entities);
                            }
                            inspected = Instant::now();
                        }
                    }
                    thread::sleep(Duration::from_millis(if visible { 16 } else { 50 }));
                }
            })();
            if let Err(error) = result {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                if s.scene_identity.as_ref() == Some(&identity) {
                    s.invalidate_scene();
                    s.diagnostic = Some(format!("Scene disconnected: {error}"));
                }
            }
        });
        Self { commands }
    }
    pub fn command(&self, command: CameraCommand) {
        merge(
            &mut self.commands.lock().unwrap_or_else(|e| e.into_inner()),
            command,
        );
    }
}
/// Queue `command` after `queue`, merged into the last command when both
/// move the camera the same way: orbit and pan steps add, zoom amounts add,
/// and a resize or a visibility change replaces the one before it.
fn merge(queue: &mut Vec<CameraCommand>, command: CameraCommand) {
    use CameraCommand::*;
    match (queue.last_mut(), command) {
        (Some(Orbit { x, y }), Orbit { x: dx, y: dy })
        | (Some(Pan { x, y }), Pan { x: dx, y: dy }) => {
            *x += dx;
            *y += dy;
        }
        (Some(Zoom { amount }), Zoom { amount: more }) => *amount += more,
        (Some(last @ Resize { .. }), next @ Resize { .. })
        | (Some(last @ Visible { .. }), next @ Visible { .. }) => *last = next,
        (_, command) => queue.push(command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_camera_input_is_merged_not_dropped() {
        let mut queue = Vec::new();
        // Twelve arrow keys and twenty scroll steps before the worker reads.
        for _ in 0..12 {
            merge(&mut queue, CameraCommand::Orbit { x: 10., y: 0. });
        }
        for _ in 0..20 {
            merge(&mut queue, CameraCommand::Zoom { amount: 0.25 });
        }
        merge(&mut queue, CameraCommand::Orbit { x: 0., y: -10. });
        merge(
            &mut queue,
            CameraCommand::Pick {
                x: 0.5,
                y: 0.5,
                sequence: 3,
            },
        );
        merge(
            &mut queue,
            CameraCommand::Pick {
                x: 0.1,
                y: 0.1,
                sequence: 4,
            },
        );
        merge(
            &mut queue,
            CameraCommand::Resize {
                width: 10,
                height: 10,
            },
        );
        merge(
            &mut queue,
            CameraCommand::Resize {
                width: 20,
                height: 30,
            },
        );
        let sent: Vec<_> = queue
            .into_iter()
            .map(|command| serde_json::to_value(command).unwrap())
            .collect();
        assert_eq!(
            sent,
            [
                serde_json::json!({"command": "orbit", "x": 120.0, "y": 0.0}),
                serde_json::json!({"command": "zoom", "amount": 5.0}),
                serde_json::json!({"command": "orbit", "x": 0.0, "y": -10.0}),
                // Every pick answers its own click.
                serde_json::json!({"command": "pick", "x": 0.5, "y": 0.5, "sequence": 3}),
                serde_json::json!({"command": "pick", "x": 0.1, "y": 0.1, "sequence": 4}),
                serde_json::json!({"command": "resize", "width": 20, "height": 30}),
            ]
        );
    }
}
