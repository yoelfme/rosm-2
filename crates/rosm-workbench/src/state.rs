//! Presentation state consumes observed worker results; it never establishes ownership.
use rosm_runtime::protocol::Identity;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Packages,
    Graph,
    Scene,
    Runs,
    Recordings,
    Capabilities,
}
impl View {
    pub const ALL: [Self; 6] = [
        Self::Packages,
        Self::Graph,
        Self::Scene,
        Self::Runs,
        Self::Recordings,
        Self::Capabilities,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Packages => "Packages",
            Self::Graph => "Graph",
            Self::Scene => "Scene",
            Self::Runs => "Runs",
            Self::Recordings => "Recordings",
            Self::Capabilities => "Capabilities",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkbenchState {
    pub view: View,
    pub historical: Option<String>,
    pub context: Option<Identity>,
    pub graph: Option<Value>,
    pub observation_selection: Option<Value>,
    pub sample: Option<Value>,
    pub diagnostic: Option<String>,
    pub workspace: Option<Value>,
    pub selection_path: Option<String>,
    pub entrypoint: Option<String>,
    pub arguments: Vec<String>,
    pub preview: Option<Value>,
    pub operation: String,
    pub owned_active: bool,
    pub build_ready: bool,
    pub log: VecDeque<String>,
    pub log_dropped: u64,
    pub runs: Vec<Value>,
    pub scene: Option<Value>,
    pub world_state: String,
    pub bridge: Option<rosm_bridge::BridgeStatus>,
    pub bridge_evidence: Option<String>,
    pub scene_identity: Option<Identity>,
    pub entities: Option<Value>,
    pub picked: Option<Value>,
    pub presentation: VecDeque<Value>,
    pub control_timings: VecDeque<Value>,
    #[serde(default)]
    pub input_feedback: VecDeque<Value>,
    #[serde(skip)]
    pub input_feedback_sequence: u64,
    #[serde(skip)]
    pub pending_view_feedback: Option<(u64, View, std::time::Instant)>,
    #[serde(skip)]
    pub frame_received_at: Option<std::time::Instant>,
    pub frame_descriptor: Option<rosm_scene::FrameDescriptor>,
    #[serde(skip)]
    pub frame: Option<std::sync::Arc<rosm_scene::OwnedFrame>>,
}
impl Default for WorkbenchState {
    fn default() -> Self {
        Self {
            view: View::Packages,
            historical: None,
            context: None,
            graph: None,
            observation_selection: None,
            sample: None,
            diagnostic: None,
            workspace: None,
            selection_path: None,
            entrypoint: None,
            arguments: Vec::new(),
            preview: None,
            operation: "No owned run".into(),
            owned_active: false,
            build_ready: false,
            log: VecDeque::new(),
            log_dropped: 0,
            runs: Vec::new(),
            scene: None,
            world_state: "No simulation".into(),
            bridge: None,
            bridge_evidence: None,
            scene_identity: None,
            entities: None,
            picked: None,
            frame_descriptor: None,
            frame: None,
            frame_received_at: None,
            presentation: VecDeque::new(),
            control_timings: VecDeque::new(),
            input_feedback: VecDeque::new(),
            input_feedback_sequence: 0,
            pending_view_feedback: None,
        }
    }
}
impl WorkbenchState {
    pub fn begin_scene(&mut self, identity: Identity) {
        self.invalidate_scene();
        self.scene_identity = Some(identity);
    }
    pub fn invalidate_scene(&mut self) {
        self.scene_identity = None;
        self.entities = None;
        self.picked = None;
        self.frame = None;
        self.frame_descriptor = None;
        self.frame_received_at = None;
    }
    pub fn accept_frame(&mut self, identity: &Identity, frame: rosm_scene::OwnedFrame) {
        if self.scene_identity.as_ref() != Some(identity)
            || identity.run.as_ref().map(|r| r.generation) != Some(frame.descriptor.run_generation)
        {
            return;
        }
        if self
            .frame_descriptor
            .as_ref()
            .is_some_and(|previous| frame.descriptor.sequence <= previous.sequence)
        {
            return;
        }
        self.frame_received_at = Some(std::time::Instant::now());
        self.frame_descriptor = Some(frame.descriptor.clone());
        self.frame = Some(std::sync::Arc::new(frame));
    }

    pub fn connect(&mut self, identity: Identity) {
        self.context = Some(identity);
        self.graph = None;
        self.sample = None;
        self.diagnostic = None;
    }
    pub fn observe(&mut self, identity: &Identity, graph: Value) {
        if self.context.as_ref() == Some(identity) {
            self.graph = Some(graph);
        }
    }
    pub fn disconnect(&mut self, diagnostic: impl Into<String>) {
        self.context = None;
        self.observation_selection = None;
        self.graph = None;
        self.sample = None;
        self.diagnostic = Some(diagnostic.into());
    }
    pub fn show_history(&mut self, run: impl Into<String>) {
        self.historical = Some(run.into());
        self.view = View::Runs;
    }
    pub fn can_stop(&self) -> bool {
        self.owned_active && self.historical.is_none()
    }
    pub fn can_start_simulation(&self) -> bool {
        self.owned_active
            && self.historical.is_none()
            && self.world_state == "paused"
            && self.scene.as_ref().is_some_and(|scene| {
                scene["world"]["state"] == "paused"
                    && scene["programs_stopped"] == true
                    && scene["recording"]["active"] == false
            })
    }
    pub fn append_log(&mut self, value: impl Into<String>) {
        let value = value.into();
        for line in value.lines() {
            if self.log.len() == 240 {
                self.log.pop_front();
                self.log_dropped += 1;
            }
            self.log.push_back(line.chars().take(2000).collect());
        }
    }
}

// Every mutable state access advances the publication revision, including scene
// and paint-feedback threads. Readers can check it without copying the payload.
pub(crate) struct PublishedState {
    pub(crate) value: WorkbenchState,
    pub(crate) revision: u64,
}
impl Default for PublishedState {
    fn default() -> Self {
        Self {
            value: WorkbenchState::default(),
            revision: 1,
        }
    }
}
impl std::ops::Deref for PublishedState {
    type Target = WorkbenchState;
    fn deref(&self) -> &Self::Target {
        &self.value
    }
}
impl std::ops::DerefMut for PublishedState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.revision = self.revision.wrapping_add(1);
        &mut self.value
    }
}
