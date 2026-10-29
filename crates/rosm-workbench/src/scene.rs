//! One latest immutable frame, a bounded camera queue and an independent worker lease.
use crate::state::PublishedState;
use rosm_scene::{CameraCommand, SceneConfig, SceneSession};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
pub struct SceneHandle {
    commands: SyncSender<CameraCommand>,
}
impl SceneHandle {
    pub fn start(config: SceneConfig, state: Arc<Mutex<PublishedState>>) -> Self {
        let (commands, receiver) = mpsc::sync_channel(16);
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
                    for _ in 0..16 {
                        match receiver.try_recv() {
                            Ok(command) => {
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
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => return Ok(()),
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
    pub fn command(&self, command: CameraCommand) -> Result<(), String> {
        self.commands
            .try_send(command)
            .map_err(|e| format!("Camera command not sent: {e}"))
    }
}
