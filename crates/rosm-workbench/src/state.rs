//! Presentation state consumes observed worker results; it never establishes ownership.
use rosm_runtime::protocol::Identity;
use rosm_workspace::{EntryPoint, LaunchArgument};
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
}
impl View {
    /// The five peer views in tab order. Capabilities is not a view: it is a
    /// read-only Help menu window that renders `CAPABILITIES` (#84).
    pub const ALL: [Self; 5] = [
        Self::Packages,
        Self::Graph,
        Self::Scene,
        Self::Runs,
        Self::Recordings,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Packages => "Packages",
            Self::Graph => "Graph",
            Self::Scene => "Scene",
            Self::Runs => "Runs",
            Self::Recordings => "Recordings",
        }
    }
}

/// The capability table the Help menu window shows. Each row is a capability
/// name and its status phrase. The table is fixed per build, so the window and
/// the tests read this one list and the content cannot drift (#84).
pub const CAPABILITIES: [(&str, &str); 9] = [
    (
        "Workspace build and Python launch",
        "Selected pinned runtime; explicit build and owned process supervision",
    ),
    (
        "Graph and message preview",
        "Native observer; known generated message support and bounded previews",
    ),
    (
        "External nodes",
        "Observe without authority to stop their processes",
    ),
    (
        "Simulation",
        "Explicit Harmonic configuration; native scene and observed world control",
    ),
    (
        "Typed ROS–Harmonic bridge",
        "Explicit Clock, Pose, IMU and body-frame Twist mappings; bulk sensors remain unsupported",
    ),
    (
        "Services, actions, lifecycle and parameters in the UI",
        "Not implemented in this workbench increment",
    ),
    (
        "Independent Ubuntu LAN",
        "Awaiting separate-host qualification",
    ),
    (
        "Scientific fidelity and performance",
        "Not qualified; reference calibration and release measurements remain",
    ),
    (
        "Developer ID and hosted CI",
        "Deferred; current development uses source builds and local checks",
    ),
];

/// Rejection returned when a Build or Start request arrives during an active run.
pub const OWNED_OPERATION_ACTIVE: &str = "An owned operation is already active";

/// The Packages view text for a package that declares no entry point (#82).
pub const NO_ENTRY_POINTS: &str = "No entry points declared";
/// The Packages view text under the selected entry point row (#82).
pub const SELECTED_PROGRAM: &str = "Selected program";

/// The entry point the program was selected from, by package and entry name.
/// It survives a build, which re-resolves the program path (#82).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedEntryPoint {
    pub package: String,
    pub name: String,
}

/// The strings the Packages view builds for one entry point row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryPointRow {
    /// The button label: the name and the kind.
    pub label: String,
    /// False when the entry point cannot be selected; `reason` then says why.
    pub selectable: bool,
    pub reason: Option<String>,
    /// A readability note shown under the row.
    pub note: Option<String>,
}

/// The one place the entry point row strings are built (#82).
pub fn entry_point_row(entry: &EntryPoint) -> EntryPointRow {
    EntryPointRow {
        label: format!("{} · {}", entry.name, entry.kind.label()),
        selectable: entry.unselectable.is_none(),
        reason: entry.unselectable.clone(),
        note: entry.note.clone(),
    }
}

/// The one place a launch argument line is built: the name, the default or
/// `required`, and the description when declared (#82).
pub fn launch_argument_row(argument: &LaunchArgument) -> String {
    let mut row = match &argument.default {
        Some(default) => format!("{} · default {default}", argument.name),
        None => format!("{} · required", argument.name),
    };
    if let Some(description) = &argument.description {
        row.push_str(" · ");
        row.push_str(description);
    }
    row
}

/// The visual weight of a state. Each tone resolves to visual system token
/// names through `tokens()`. The UI maps those names to its color constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    Plain,
    Muted,
    Amber,
    Coral,
}

/// The `DESIGN.md` color token names a tone renders with (#83). A tone with no
/// background keeps the surface it sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneTokens {
    pub background: Option<&'static str>,
    pub text: &'static str,
}

impl Tone {
    /// The tone name as the workbench development document writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Muted => "muted",
            Self::Amber => "amber",
            Self::Coral => "coral",
        }
    }

    /// The token names this tone renders with. This is the only place the
    /// mapping lives, so the next token change is one edit.
    pub fn tokens(self) -> ToneTokens {
        match self {
            Self::Plain => ToneTokens {
                background: None,
                text: "text",
            },
            Self::Muted => ToneTokens {
                background: None,
                text: "muted",
            },
            Self::Amber => ToneTokens {
                background: None,
                text: "diagnostic-text",
            },
            Self::Coral => ToneTokens {
                background: Some("failure-background"),
                text: "failure-text",
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopPhase {
    Graceful,
    Terminate,
    Kill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnedFailure {
    CleanupRequested,
    UnresolvedAfterKill,
}

/// The owned build or program run. Every variant has exactly one display string.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnedRun {
    #[default]
    Idle,
    Building,
    Starting,
    Running,
    Stopping(StopPhase),
    Finished {
        kind: String,
        exit: Option<i32>,
    },
    Failed(OwnedFailure),
}

/// Typed inputs to the owned-run transition table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedInput {
    BuildRequested,
    StartRequested,
    Observed,
    StopRequested,
    Escalated(StopPhase),
    Unresolved,
    Finished { kind: String, exit: Option<i32> },
    ConnectionFailed,
}

impl OwnedRun {
    fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Building | Self::Starting | Self::Running | Self::Stopping(_)
        )
    }
    /// Pure transition table. No I/O, no timers and no supervisor.
    pub fn apply(self, input: OwnedInput) -> Result<Self, &'static str> {
        match input {
            OwnedInput::BuildRequested | OwnedInput::StartRequested if self.is_active() => {
                Err(OWNED_OPERATION_ACTIVE)
            }
            OwnedInput::BuildRequested => Ok(Self::Building),
            OwnedInput::StartRequested => Ok(Self::Starting),
            OwnedInput::Observed => Ok(match self {
                Self::Starting => Self::Running,
                other => other,
            }),
            OwnedInput::StopRequested => match self {
                Self::Building | Self::Starting | Self::Running => {
                    Ok(Self::Stopping(StopPhase::Graceful))
                }
                stopping @ Self::Stopping(_) => Ok(stopping),
                _ => Err("No owned run to stop"),
            },
            OwnedInput::Escalated(phase) if self.is_active() => Ok(Self::Stopping(phase)),
            OwnedInput::Escalated(_) => Err("No owned run is stopping"),
            OwnedInput::Unresolved => match self {
                Self::Stopping(_) => Ok(Self::Failed(OwnedFailure::UnresolvedAfterKill)),
                _ => Err("No owned run is stopping"),
            },
            OwnedInput::Finished { kind, exit } => match self {
                unresolved @ Self::Failed(OwnedFailure::UnresolvedAfterKill) => Ok(unresolved),
                active if active.is_active() => Ok(Self::Finished { kind, exit }),
                _ => Err("No owned run to finish"),
            },
            OwnedInput::ConnectionFailed => Ok(Self::Failed(OwnedFailure::CleanupRequested)),
        }
    }
    /// The exact user-visible string for this state.
    pub fn display(&self) -> String {
        match self {
            Self::Idle => "No owned run".into(),
            Self::Building => "Building workspace…".into(),
            Self::Starting => "Starting program…".into(),
            Self::Running => "Owned program active".into(),
            Self::Stopping(StopPhase::Graceful) => "Stopping owned execution…".into(),
            Self::Stopping(StopPhase::Terminate) => {
                "Stopping owned execution… terminate sent".into()
            }
            Self::Stopping(StopPhase::Kill) => "Stopping owned execution… kill sent".into(),
            Self::Finished { kind, exit } => format!("{kind} finished: {exit:?}"),
            Self::Failed(OwnedFailure::CleanupRequested) => {
                "Failed; owned cleanup requested".into()
            }
            Self::Failed(OwnedFailure::UnresolvedAfterKill) => {
                "Failed; owned processes unresolved after kill".into()
            }
        }
    }
    /// The tone for this state (#78). A finished run with a nonzero or unknown
    /// exit is amber so an unexpected end is never read as a quiet success.
    pub fn tone(&self) -> Tone {
        match self {
            Self::Idle | Self::Finished { exit: Some(0), .. } => Tone::Muted,
            Self::Building
            | Self::Starting
            | Self::Running
            | Self::Stopping(StopPhase::Graceful) => Tone::Plain,
            Self::Stopping(StopPhase::Terminate | StopPhase::Kill) | Self::Finished { .. } => {
                Tone::Amber
            }
            Self::Failed(_) => Tone::Coral,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldOperation {
    Pause,
    Resume,
    Reset,
    Start,
}
impl WorldOperation {
    /// The protocol request name, also used in the display strings.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Reset => "reset",
            Self::Start => "start",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pause" => Some(Self::Pause),
            "resume" => Some(Self::Resume),
            "reset" => Some(Self::Reset),
            "start" => Some(Self::Start),
            _ => None,
        }
    }
}

/// The simulation world as observed through the coordinator.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum World {
    #[default]
    NotConfigured,
    Starting,
    Running,
    Paused,
    Pending(WorldOperation),
    Invalidated,
    Stopped,
    Failed {
        operation: WorldOperation,
        reason: String,
    },
}

/// Typed inputs to the world transition table. The identity comparison for a
/// completion stays in the backend; the table only sees the observed facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldInput {
    Configured,
    Observed {
        paused: bool,
    },
    Requested(WorldOperation),
    Completed {
        operation: WorldOperation,
        paused: bool,
        time_zero: bool,
        generation_advanced: bool,
    },
    Failed {
        operation: WorldOperation,
        reason: String,
    },
    Invalidated,
    Stopped,
    /// Returns a Failed world to the last observed Running or Paused state.
    Cleared {
        paused: bool,
    },
}

impl World {
    fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::NotConfigured | Self::Invalidated | Self::Stopped
        )
    }
    fn observed(paused: bool) -> Self {
        if paused { Self::Paused } else { Self::Running }
    }
    /// Pure transition table. A terminal world ignores late observations,
    /// requests and failures until a new simulation is configured. A reset
    /// completion is judged from every state, because a reset invalidates the
    /// old generation before it completes with the next one.
    pub fn apply(self, input: WorldInput) -> Self {
        match input {
            WorldInput::Configured => Self::Starting,
            WorldInput::Invalidated => Self::Invalidated,
            WorldInput::Stopped => Self::Stopped,
            WorldInput::Completed {
                operation: WorldOperation::Reset,
                paused,
                time_zero,
                generation_advanced,
            } => {
                let unmet: Vec<&str> = [
                    (paused, "world not paused"),
                    (time_zero, "simulation time not zero"),
                    (generation_advanced, "generation not advanced by one"),
                ]
                .into_iter()
                .filter_map(|(met, reason)| (!met).then_some(reason))
                .collect();
                if unmet.is_empty() {
                    Self::Paused
                } else {
                    Self::Failed {
                        operation: WorldOperation::Reset,
                        reason: unmet.join(", "),
                    }
                }
            }
            _ if self.is_terminal() => self,
            WorldInput::Observed { paused } => Self::observed(paused),
            WorldInput::Requested(operation) => Self::Pending(operation),
            WorldInput::Completed { paused, .. } => Self::observed(paused),
            WorldInput::Failed { operation, reason } => Self::Failed { operation, reason },
            WorldInput::Cleared { paused } => match self {
                Self::Failed { .. } => Self::observed(paused),
                other => other,
            },
        }
    }
    /// The exact user-visible string for this state.
    pub fn display(&self) -> String {
        match self {
            Self::NotConfigured => "No simulation".into(),
            Self::Starting => "Waiting for native world observations".into(),
            Self::Running => "running".into(),
            Self::Paused => "paused".into(),
            Self::Pending(operation) => {
                format!(
                    "{} requested; awaiting observed completion",
                    operation.name()
                )
            }
            Self::Invalidated => "Invalidated".into(),
            Self::Stopped => "Simulation stopped".into(),
            Self::Failed { operation, reason } => format!("{} failed: {reason}", operation.name()),
        }
    }
    /// The tone for this state (#78).
    pub fn tone(&self) -> Tone {
        match self {
            Self::NotConfigured | Self::Stopped => Tone::Muted,
            Self::Starting | Self::Running | Self::Paused | Self::Pending(_) => Tone::Plain,
            Self::Invalidated => Tone::Amber,
            Self::Failed { .. } => Tone::Coral,
        }
    }
}

/// One accessible status region: a stable id, the display string as its
/// label and the tone the UI maps to a visual token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusNode {
    pub id: &'static str,
    pub label: String,
    pub tone: Tone,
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
    /// The entry point the program was selected from, or `None` for a file
    /// chosen with the picker (#82).
    #[serde(default)]
    pub selected_entry_point: Option<SelectedEntryPoint>,
    /// The launch arguments the selected launch file declares. Shown only;
    /// overrides are not passed to Start (#82).
    #[serde(default)]
    pub launch_arguments: Vec<LaunchArgument>,
    pub preview: Option<Value>,
    pub owned: OwnedRun,
    /// A built overlay exists for the selected workspace. The backend sets it
    /// from its own `built` handle after a program run finishes, so it cannot be
    /// derived from the owned-run state alone and stays a boolean (#76).
    pub build_ready: bool,
    pub log: VecDeque<String>,
    pub log_dropped: u64,
    pub runs: Vec<Value>,
    /// The original output of the selected historical record, read through
    /// the run record reader so a compressed log reads as its plain text
    /// (#80). The id says which record the text belongs to.
    #[serde(default)]
    pub historical_output: Option<(String, String)>,
    /// The record id and the original error of the last failed delete, shown
    /// next to that record (#80). Cleared by a successful delete.
    #[serde(default)]
    pub delete_failure: Option<(String, String)>,
    pub scene: Option<Value>,
    pub world: World,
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
            selected_entry_point: None,
            launch_arguments: Vec::new(),
            preview: None,
            owned: OwnedRun::Idle,
            build_ready: false,
            log: VecDeque::new(),
            log_dropped: 0,
            runs: Vec::new(),
            historical_output: None,
            delete_failure: None,
            scene: None,
            world: World::NotConfigured,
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
    /// The two status regions. This is the only source of the status labels
    /// the UI shows and announces, so the accessible label is the display
    /// string by construction (#78).
    pub fn status_nodes(&self) -> [StatusNode; 2] {
        [
            StatusNode {
                id: "owned-run-status",
                label: self.owned.display(),
                tone: self.owned.tone(),
            },
            StatusNode {
                id: "world-status",
                label: self.world.display(),
                tone: self.world.tone(),
            },
        ]
    }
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
    /// The selected historical record, when the selection names a record in
    /// the list.
    pub fn historical_record(&self) -> Option<&Value> {
        let id = self.historical.as_deref()?;
        self.runs.iter().find(|run| run["id"] == id)
    }
    /// Delete run record is enabled only when a historical record is selected
    /// and that record is not live (#80). The backend refuses again by the
    /// active operation, so this guard is the view's, not the only one.
    pub fn can_delete_record(&self, id: &str) -> bool {
        self.historical.as_deref() == Some(id)
            && self.historical_record().is_some_and(|run| {
                run["historical"] == true && run["compression"]["state"] != "started"
            })
    }
    /// A Failed world is still a live lease: the coordinator answered, so Stop
    /// must stay available and the workspace controls stay held (#76). An
    /// Invalidated world is also live: every reset invalidates the previous
    /// generation before it completes, and the coordinator keeps running until
    /// it reports Stopped or exits. Stop stays the way out of a hung reset.
    fn world_live(&self) -> bool {
        matches!(
            self.world,
            World::Starting
                | World::Running
                | World::Paused
                | World::Pending(_)
                | World::Invalidated
                | World::Failed { .. }
        )
    }
    /// Stop acts on a build, a program or a live simulation lease.
    pub fn can_stop(&self) -> bool {
        self.historical.is_none()
            && (matches!(
                self.owned,
                OwnedRun::Building | OwnedRun::Starting | OwnedRun::Running
            ) || self.world_live())
    }
    /// An owned operation or a live simulation holds the workspace controls.
    pub fn is_busy(&self) -> bool {
        self.owned.is_active() || self.world_live()
    }
    /// An entry point row is enabled when the entry point is selectable and
    /// no owned operation holds the controls (#82).
    pub fn can_select_entry_point(&self, entry: &EntryPoint) -> bool {
        entry.unselectable.is_none() && !self.is_busy()
    }
    pub fn can_start_simulation(&self) -> bool {
        self.world == World::Paused
            && !self.owned.is_active()
            && self.historical.is_none()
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
impl PublishedState {
    /// Drive the owned-run table in place. An unchanged state is read through
    /// `Deref` and writes nothing, so a quiet poll publishes no revision. A
    /// rejection becomes the diagnostic.
    pub(crate) fn apply_owned(&mut self, input: OwnedInput) -> Result<(), &'static str> {
        match self.value.owned.clone().apply(input) {
            Ok(next) => {
                if self.value.owned != next {
                    std::ops::DerefMut::deref_mut(self).owned = next;
                }
                Ok(())
            }
            Err(reason) => {
                std::ops::DerefMut::deref_mut(self).diagnostic = Some(reason.into());
                Err(reason)
            }
        }
    }
    /// Drive the world table in place and return the settled state.
    pub(crate) fn apply_world(&mut self, input: WorldInput) -> World {
        let next = self.value.world.clone().apply(input);
        if self.value.world != next {
            std::ops::DerefMut::deref_mut(self).world = next.clone();
        }
        next
    }
}
