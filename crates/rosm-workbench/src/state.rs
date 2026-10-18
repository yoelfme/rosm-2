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
}
impl Default for WorkbenchState {
    fn default() -> Self {
        Self {
            view: View::Packages,
            historical: None,
            context: None,
            graph: None,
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
        }
    }
}
impl WorkbenchState {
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
