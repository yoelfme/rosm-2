//! One latest immutable frame, a merging camera queue and an independent worker lease.
use crate::state::{Camera, PublishedState};
use crate::tokens;
use rosm_scene::{CameraCommand, SceneConfig, SceneSession};
use serde_json::Value;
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
                let mut camera = Camera::default();
                let mut visible = true;
                let mut inspected = Instant::now() - Duration::from_secs(2);
                // The overlay revision last read, the geometry the worker
                // draws and when it was sent (#354); `None` once the worker
                // could not draw one.
                let mut overlaid = Some((0, Value::Null, Instant::now()));
                // The palette the worker paints its grid and sky in (#356).
                let mut themed: Option<tokens::Palette> = None;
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
                        let before = camera;
                        let command = aim(&mut camera, command);
                        let turned = matches!(
                            command,
                            CameraCommand::Focus { .. } | CameraCommand::ResetCamera
                        );
                        let detail = session.command(command)?;
                        // Focus and reset turn the camera in the worker.
                        if turned
                            && let (Some(yaw), Some(pitch)) = (
                                detail["camera_yaw"].as_f64(),
                                detail["camera_pitch"].as_f64(),
                            )
                        {
                            camera = Camera { yaw, pitch };
                        }
                        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                        if s.scene_identity.as_ref() == Some(&identity) {
                            if pick {
                                s.picked = Some(detail);
                            }
                            if camera != before {
                                s.camera = camera;
                            }
                        }
                    }
                    let palette = tokens::palette();
                    if themed.as_ref() != Some(palette) {
                        themed = Some(*palette);
                        // The overlay colours are tokens too: draw them again.
                        if let Some((read, _, _)) = &mut overlaid {
                            *read = u64::MAX;
                        }
                        // A worker that cannot paint a theme keeps the world's colours.
                        if let Err(error) = session.command(theme(palette)) {
                            state
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .append_workbench(
                                    "scene",
                                    crate::state::Severity::Warn,
                                    format!("Scene theme not applied: {error}"),
                                );
                        }
                    }
                    if visible {
                        if let Some(frame) = session.frame()? {
                            state
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .accept_frame(&identity, frame);
                        }
                        // New overlay geometry goes at most ten times a second.
                        // A worker that cannot draw it keeps the scene; the
                        // reason goes to the Workbench output once.
                        // Only a change goes, and nothing while every layer
                        // is empty and nothing is drawn (#349).
                        let geometry = overlaid
                            .as_mut()
                            .filter(|(_, _, sent)| sent.elapsed() >= Duration::from_millis(100))
                            .and_then(|(read, drawn, _)| {
                                let s = state.lock().unwrap_or_else(|e| e.into_inner());
                                let revision = s.scene_feed.revision;
                                if revision == *read {
                                    return None;
                                }
                                *read = revision;
                                let geometry = s.overlay_geometry();
                                (geometry != *drawn && !(empty(&geometry) && empty(drawn)))
                                    .then_some(geometry)
                            });
                        if let Some(geometry) = geometry {
                            let read = overlaid.as_ref().map_or(0, |(read, _, _)| *read);
                            overlaid = Some((read, geometry.clone(), Instant::now()));
                            if let Err(error) = session.overlay(geometry) {
                                overlaid = None;
                                state
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .append_workbench(
                                        "scene",
                                        crate::state::Severity::Warn,
                                        format!("Scene overlays not drawn: {error}"),
                                    );
                            }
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
/// No layer of an overlay request has a point; `Null` is nothing drawn.
fn empty(geometry: &Value) -> bool {
    geometry.as_object().is_none_or(|layers| {
        layers
            .values()
            .all(|layer| layer["points"].as_array().is_none_or(Vec::is_empty))
    })
}
/// The worker command that paints the grid, the sky and the ground of `palette`.
fn theme(palette: &tokens::Palette) -> CameraCommand {
    let rgb = |name: &str| {
        let value = palette.color(name);
        [16, 8, 0].map(|shift| f64::from((value >> shift) & 0xff) / 255.)
    };
    CameraCommand::Theme {
        grid: rgb("scene-grid"),
        sky: rgb("scene-sky"),
        ground: rgb("scene-ground-fill"),
    }
}
/// The command the worker gets for `command`: an orbit step becomes the
/// absolute `look` of `camera` turned by it, and a `look` keeps the pitch
/// limits, so the window's gizmo follows the direction sent (#352).
fn aim(camera: &mut Camera, command: CameraCommand) -> CameraCommand {
    match command {
        CameraCommand::Orbit { x, y } => *camera = camera.orbit(x, y),
        CameraCommand::Look { yaw, pitch } => *camera = Camera { yaw, pitch }.clamped(),
        command => return command,
    }
    camera.look()
}
/// Queue `command` after `queue`, merged into the last command when both
/// move the camera the same way: orbit and pan steps add, zoom amounts add,
/// and a look, a resize or a visibility change replaces the one before it.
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
        | (Some(last @ Look { .. }), next @ Look { .. })
        | (Some(last @ Visible { .. }), next @ Visible { .. }) => *last = next,
        (_, command) => queue.push(command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_all_off_overlay_request_counts_as_nothing_drawn() {
        let state = crate::state::WorkbenchState::default();
        assert!(empty(&state.overlay_geometry()));
        assert!(empty(&Value::Null));
        assert!(!empty(
            &serde_json::json!({"scan": {"points": [0., 0., 0.]}})
        ));
    }

    #[test]
    fn the_theme_paints_the_ground_of_each_palette() {
        let ground = |palette| match theme(palette) {
            CameraCommand::Theme { ground, .. } => ground,
            _ => unreachable!(),
        };
        // `scene-ground-fill`: #1d2227 dark, #e6eaef light (#359).
        assert_eq!(ground(&tokens::DARK), [29., 34., 39.].map(|c| c / 255.));
        assert_eq!(ground(&tokens::LIGHT), [230., 234., 239.].map(|c| c / 255.));
    }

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
            CameraCommand::Look {
                yaw: 1.,
                pitch: 0.5,
            },
        );
        merge(
            &mut queue,
            CameraCommand::Look {
                yaw: 2.,
                pitch: 0.6,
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
                serde_json::json!({"command": "look", "yaw": 2.0, "pitch": 0.6}),
                serde_json::json!({"command": "resize", "width": 20, "height": 30}),
            ]
        );
    }

    #[test]
    fn an_orbit_step_reaches_the_worker_as_a_look_within_the_pitch_limits() {
        let mut camera = Camera::default();
        let sent = aim(&mut camera, CameraCommand::Orbit { x: 0., y: 1000. });
        let limit = 89f64.to_radians();
        assert!(matches!(sent, CameraCommand::Look { pitch, .. } if pitch == limit));
        assert_eq!(camera.pitch, limit);
        let sent = aim(
            &mut camera,
            CameraCommand::Look {
                yaw: 0.,
                pitch: -1.,
            },
        );
        assert!(matches!(sent, CameraCommand::Look { pitch, .. } if pitch == 5f64.to_radians()));
        assert!(matches!(
            aim(&mut camera, CameraCommand::Pan { x: 1., y: 0. }),
            CameraCommand::Pan { .. }
        ));
    }
}
