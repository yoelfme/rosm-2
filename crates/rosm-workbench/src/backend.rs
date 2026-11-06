use crate::{
    client::{self, Client},
    console::{self, CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE},
    run_record::{
        self, BUILD_RECORD_IN_USE, CONSOLE_KIND, LIVE_RUN_CANNOT_BE_DELETED,
        RECORD_BEING_COMPRESSED,
    },
    state::{
        CONSOLE_NEEDS_RUNTIME, ConsoleInput, ConsoleSession, Endpoint, Environment,
        EvaluationMemory, EvaluationRequest, GraphSelection, InputField,
        LAUNCH_FILE_BESIDE_SIMULATION, LISTED_RECORDS, LaunchForm, LifecycleCompletion,
        LifecycleInput, LifecycleLabel, LifecycleOperation, LifecycleRequest, LifecycleTransition,
        OWNED_OPERATION_ACTIVE, OutputSource, OwnedInput, ParameterCompletion, ParameterInput,
        ParameterOperation, ParameterRequest, ProgramArguments, PublishedState, SelectedEntryPoint,
        SelectedNode, Severity, StopPhase, View, WorkbenchState, World, WorldInput, WorldOperation,
        launch_argument_pairs, outcome_word, parse_parameter_text, value_text,
    },
};
use rosm_runtime::{
    context::Selection,
    protocol::{self, Event, Outcome, RunIdentity},
    supervision::UNRESOLVED_AFTER_KILL,
    warmup,
};
use rosm_workspace::{
    BuiltWorkspace, INSTALL_KIND, LAUNCH_KIND, LaunchArgument, OwnedOperation, PreparedWorkspace,
    Workspace, from_launch, is_launch_file,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The name prefix of a startup file `rosm2 open` wrote under the temporary
/// directory for this window alone; `read_startup` removes such a file once
/// it has read it (#94).
pub const STARTUP_FILE_PREFIX: &str = "rosm2-open-";

/// The refusal of an install when no `pixi.toml` sits beside the selected
/// `runtime.json` (#121).
pub const NO_MANIFEST_BESIDE_SELECTION: &str = "No pixi.toml beside the selected runtime";
/// The banner after a runtime change: a new selection, or an install that
/// rewrote the selected lock (#121). The graph is connected again on purpose.
pub const RUNTIME_CHANGED: &str = "Runtime changed; connect graph explicitly";

/// The startup configuration from its JSON file, as the window reads its one
/// argument. A file whose name starts with `STARTUP_FILE_PREFIX` was written
/// by `rosm2 open` for this start alone and is removed once read; a removal
/// failure is ignored, since the file was read. Any other file is kept.
pub fn read_startup(path: &Path) -> Result<Startup, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let startup = serde_json::from_reader::<_, Startup>(file).map_err(|e| e.to_string())?;
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(STARTUP_FILE_PREFIX))
    {
        let _ = fs::remove_file(path);
    }
    Ok(startup)
}

/// Open simulation needs the runtime selection the coordinator reads the ROS
/// side from (#189).
/// The converted configuration and the conversion report in the run record
/// of a simulation opened from a launch file (#326).
pub const CONVERTED_CONFIGURATION: &str = "simulation.sim.yaml";
pub const CONVERSION_REPORT: &str = "conversion-report.txt";
pub const SELECT_RUNTIME_FIRST: &str = "Select a runtime before opening a simulation";
/// The Harmonic native binary is named by the startup, like the scene and
/// bridge binaries (#189).
pub const HARMONIC_NATIVE_REQUIRED: &str =
    "Select harmonic_native in startup configuration to open a simulation";
/// The banner while Start program beside a simulation checks its context (#259).
pub const STARTING_PROGRAM: &str = "Starting program…";
/// Start program beside a simulation needs the coordinator's observed ROS
/// selection, which its first completion carries (#192).
pub const SIMULATION_CONTEXT_NOT_OBSERVED: &str =
    "The simulation's ROS context is not observed yet";
/// A configuration's `bridge` mapping set needs the bridge binary the startup
/// names (#191).
pub const BRIDGE_NATIVE_REQUIRED: &str =
    "The configuration declares a bridge; set bridge_native in the startup configuration";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Startup {
    pub workspace: Option<PathBuf>,
    pub selection: Option<PathBuf>,
    pub program: Option<PathBuf>,
    #[serde(default)]
    pub arguments: Vec<String>,
    pub supervisor: Option<PathBuf>,
    pub evidence_root: Option<PathBuf>,
    pub editor: Option<Vec<String>>,
    pub scene_native: Option<PathBuf>,
    pub harmonic_native: Option<PathBuf>,
    pub bridge_native: Option<PathBuf>,
    pub start_simulation: Option<PathBuf>,
    pub repository: Option<PathBuf>,
    /// The `pixi` executable for installs (#121), in place of the login
    /// path lookup. Tests and packaged runs name it; a path that is not a
    /// file is refused like an absent pixi.
    pub pixi: Option<PathBuf>,
}
#[derive(Clone, Debug)]
pub enum Command {
    Open(PathBuf),
    SelectRuntime(PathBuf),
    SelectProgram(PathBuf),
    /// Select the program from a discovered entry point by package name and
    /// entry name (#82).
    SelectEntryPoint {
        package: String,
        name: String,
    },
    Build,
    /// Run `pixi install` on the manifest beside the selected runtime as an
    /// owned operation with a record of kind `install` (#121).
    Install,
    /// Replace the arguments field text. The text is split in the state and
    /// the vector goes to the next Start; a live run is never changed (#89).
    SetArguments(String),
    Start,
    Stop,
    Observe,
    Graph,
    /// Turn the Scene overlays on and off (#354), in `SceneOverlay` order.
    /// The observer reads their topics from the next graph request, which
    /// goes at once when the graph is connected.
    SceneOverlays([bool; 3]),
    Sample {
        name: String,
        kind: String,
    },
    /// Select a node of the current graph and list its parameters (#79).
    /// Selecting a node clears the selected topic.
    SelectNode {
        name: String,
        namespace: String,
    },
    /// Return to the default selection, the owned node or the first node
    /// (#166). Escape sends it.
    ResetSelection,
    /// List the parameters of the selected node again.
    ListParameters,
    /// Read the named parameters of the selected node, or all of them for
    /// an empty list.
    GetParameters {
        names: Vec<String>,
    },
    /// Set one parameter from the value field text. The text is parsed as
    /// the declared type, or as the type a `{type}:` prefix names.
    SetParameter {
        name: String,
        text: String,
    },
    /// Set several parameters in one atomic request. Each value is parsed
    /// before anything is sent.
    SetParametersAtomically {
        values: Vec<(String, String)>,
    },
    /// The first edit of a text field clears its refusal (#139).
    FieldEdited(InputField),
    /// Read the lifecycle state and the offered transitions of the selected
    /// node again, without a transition (#81).
    RefreshLifecycle,
    /// Request one offered lifecycle transition by its id. The change is one
    /// worker operation; the backend reads the state back afterwards.
    RequestTransition {
        id: u8,
    },
    View(View),
    /// The second pane's view of the split view, or `None` for one pane
    /// (#351). The scene renders while either pane shows Scene.
    Split(Option<View>),
    History(String),
    /// Show an earlier run's output in the run output, or this session's
    /// with `None` (#153).
    JournalRun(Option<String>),
    /// Delete the historical record with this id after the view's
    /// confirmation (#80). Refused for the live run.
    DeleteRecord(String),
    Editor,
    /// Hand a file and line a traceback named to the editor command (#158).
    EditAt {
        path: String,
        line: u32,
    },
    Simulation(PathBuf),
    /// A launch file picked in Open simulation…: read its declared
    /// arguments for the form (#326).
    LaunchForm(PathBuf),
    /// Convert a launch file in memory and open the result (#326). With
    /// `evaluate`, the user chose to run the file to read it (spec #320 Q10).
    SimulationFromLaunch {
        file: PathBuf,
        arguments: Vec<(String, String)>,
        evaluate: bool,
    },
    Camera(rosm_scene::CameraCommand),
    StartSimulation,
    Pause,
    Resume,
    Reset,
    /// Open a console session on the terminal replica the window created
    /// (#100, ADR 0004). The launcher under the supervisor attaches the
    /// login shell to it with the selected context exported on top.
    OpenConsole {
        /// The session's recorded output (#101): every read of the primary
        /// as a stamped chunk. The backend writes it into the record.
        output: async_channel::Receiver<console::OutputChunk>,
        replica: PathBuf,
    },
    /// Close the console session: a hangup, then the existing escalation.
    CloseConsole,
}
/// Cursor for a consumer's last copied presentation state.
#[derive(Default)]
pub struct StateRevision(u64);

pub struct Controller {
    state: Arc<Mutex<PublishedState>>,
    commands: SyncSender<Command>,
    /// The backend thread; `close` joins it so `Drop for Backend` runs
    /// before the process exits.
    thread: Option<thread::JoinHandle<()>>,
}
#[derive(Clone)]
pub struct PresentationProbe {
    state: Arc<Mutex<PublishedState>>,
}
impl PresentationProbe {
    /// Start at the application action handler, excluding OS/automation dispatch.
    /// A same-view selection cancels any previous pending switch without a sample.
    pub fn view_requested(
        &self,
        previous: View,
        target: View,
        started: std::time::Instant,
    ) -> Option<u64> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.pending_view_feedback = None;
        s.input_feedback_sequence = s.input_feedback_sequence.checked_add(1)?;
        if previous == target {
            return None;
        }
        let id = s.input_feedback_sequence;
        s.pending_view_feedback = Some((id, target, started));
        Some(id)
    }

    /// Called after submitting the requested view's visible content for paint.
    /// Older views, superseded requests and repeated paints cannot complete it.
    pub fn view_painted(&self, request_id: u64, painted: View) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some((pending_id, target, started)) = s.pending_view_feedback else {
            return;
        };
        if pending_id != request_id || target != painted {
            return;
        }
        s.pending_view_feedback = None;
        let sample = json!({"request_id":request_id,"target_view":painted,
            "handler_to_paint_submit_ms":started.elapsed().as_secs_f64()*1000.,
            "measurement":"view-switch action handler to target-view paint submission; excludes OS input dispatch, GPU completion, scanout and native world completion"});
        s.input_feedback.push_back(sample);
        if s.input_feedback.len() > 120 {
            s.input_feedback.pop_front();
        }
    }

    pub fn submitted(
        &self,
        identity: &rosm_runtime::protocol::Identity,
        sequence: u64,
        received: std::time::Instant,
    ) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.scene_identity.as_ref() != Some(identity)
            || s.presentation
                .back()
                .is_some_and(|r| r["sequence"] == sequence && r["identity"] == json!(identity))
        {
            return;
        }
        let sample = json!({"identity":identity,"sequence":sequence,"received_to_paint_submit_ms":received.elapsed().as_secs_f64()*1000.,"measurement":"consumer receipt to GPUI paint submission; not GPU presentation or sensor latency"});
        s.presentation.push_back(sample);
        if s.presentation.len() > 120 {
            s.presentation.pop_front();
        }
    }
}
impl Controller {
    pub fn presentation_probe(&self) -> PresentationProbe {
        PresentationProbe {
            state: self.state.clone(),
        }
    }
    pub fn start(startup: Startup) -> Self {
        let state = Arc::new(Mutex::new(PublishedState::default()));
        let (commands, receiver) = mpsc::sync_channel(32);
        let shared = state.clone();
        let thread = thread::spawn(move || {
            let mut backend = Backend::new(startup, shared.clone());
            if let Err(error) = backend.initialize() {
                backend.error(error);
            }
            loop {
                match receiver.recv_timeout(Duration::from_millis(30)) {
                    Ok(command) => {
                        if let Err(error) = backend.command(command) {
                            backend.error(error);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                if let Err(error) = backend.poll() {
                    backend.fail(error);
                }
                for _ in 0..8 {
                    match receiver.try_recv() {
                        Ok(command) => {
                            if let Err(error) = backend.command(command) {
                                backend.error(error);
                            }
                        }
                        Err(TryRecvError::Empty) => {
                            if std::mem::take(&mut backend.previews_stale)
                                && let Err(error) = backend.refresh_previews()
                            {
                                backend.error(error);
                            }
                            break;
                        }
                        Err(TryRecvError::Disconnected) => return,
                    }
                }
            }
        });
        Self {
            state,
            commands,
            thread: Some(thread),
        }
    }
    /// End the backend: the command channel closes, the thread drops its
    /// `Backend` (bridge stopped, owned leases released) and is joined. A
    /// command sent after this is reported as not sent.
    pub fn close(&mut self) {
        let (closed, _) = mpsc::sync_channel(1);
        drop(std::mem::replace(&mut self.commands, closed));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
    pub fn snapshot(&self) -> WorkbenchState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// Copy only a newly published state. Unchanged UI ticks take the mutex
    /// briefly without cloning history, graph data, logs, or frame metadata.
    pub fn snapshot_if_changed(&self, cursor: &mut StateRevision) -> Option<WorkbenchState> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if cursor.0 == state.revision {
            return None;
        }
        cursor.0 = state.revision;
        Some(state.value.clone())
    }
    pub fn send(&self, command: Command) {
        if let Err(error) = self.commands.try_send(command) {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.diagnostic = Some(format!("Command not sent: {error}"));
        }
    }
}
struct Active {
    operation: OwnedOperation,
    kind: &'static str,
    id: String,
    /// The manifest an install solves (#121). The record names it here:
    /// the public command redacts an argument that holds the home path.
    manifest: Option<PathBuf>,
    /// The last escalation phase applied to the owned-run table. The
    /// supervisor's own final cleanup can repeat a phase the guardian already
    /// reported, and a repeat must not become a table rejection (#77).
    phase: Option<protocol::StopPhase>,
    /// An install's native library step (#60), its stop flag and whether it ended.
    warm_up: Option<thread::JoinHandle<Result<String, String>>>,
    cancel: Arc<AtomicBool>,
    warmed: bool,
}
impl ConsoleActive {
    /// Drain the chunks the reader sent into the recorder. Returns the log
    /// line of a write failure, once: the recorder is dropped with it and
    /// the session goes on unrecorded.
    fn record_output(&mut self) -> Option<String> {
        let recorder = self.recorder.as_mut()?;
        while let Ok(chunk) = self.output.try_recv() {
            if let Err(error) = recorder.append(&chunk) {
                self.recorder = None;
                return Some(console::console_message(
                    console::RECORD_WRITE_FAILED,
                    error,
                ));
            }
        }
        None
    }
}
/// The live console session (#100): a view of the window, not an owned
/// run, so Stop owned run and Reset never reach it.
struct ConsoleActive {
    operation: OwnedOperation,
    id: String,
    phase: Option<protocol::StopPhase>,
    /// The output chunks the window's reader sends, drained on every poll
    /// into the recorder (#101). A recorder that failed to write is dropped
    /// and the failure is logged once; the session itself goes on.
    output: async_channel::Receiver<console::OutputChunk>,
    recorder: Option<console::Recorder>,
}
/// The one parameter request in flight for the selected node (#79). A
/// completion is accepted only when the request id and the node still match.
struct ParameterInflight {
    id: String,
    node: SelectedNode,
    operation: ParameterOperation,
}
/// The one lifecycle request in flight for the selected node (#81). A
/// completion is accepted only when the request id and the node still match.
struct LifecycleInflight {
    id: String,
    node: SelectedNode,
    operation: LifecycleOperation,
}
struct Backend {
    startup: Startup,
    state: Arc<Mutex<PublishedState>>,
    workspace: Option<Workspace>,
    prepared: Option<PreparedWorkspace>,
    built: Option<BuiltWorkspace>,
    selection: Option<Selection>,
    active: Option<Active>,
    console: Option<ConsoleActive>,
    observer: Option<Client>,
    simulation: Option<Client>,
    scene: Option<crate::scene::SceneHandle>,
    /// The second pane's view, as the window last sent it (#351).
    split: Option<View>,
    bridge: Option<rosm_bridge::BridgeSession>,
    bridge_permitted: bool,
    /// Reset world… pressed while the program beside the simulation was
    /// live: the coordinator's reset follows the program's end (#193).
    pending_reset: bool,
    /// The opened configuration's `bridge` mapping set (#191), validated at open.
    bridge_mappings: Option<rosm_bridge::MappingSet>,
    simulation_evidence: Option<PathBuf>,
    /// Per capture file of the simulation run, the bytes already forwarded
    /// and the unterminated line after them (#155, #201).
    simulation_stderr: std::collections::BTreeMap<PathBuf, (u64, Vec<u8>)>,
    simulation_selection: Option<Selection>,
    sequence: u64,
    reported: std::time::Instant,
    /// When the live-run graph timer last requested the graph (#110).
    graph_refreshed: std::time::Instant,
    pending_build: Option<PathBuf>,
    pending_run: Option<PathBuf>,
    /// The arguments changed since the last preview refresh (#106). The
    /// refresh runs once the command queue is empty, so a burst of keystrokes
    /// costs one preview and the argument rows follow the field at once.
    previews_stale: bool,
    requested_sample: Option<(String, String)>,
    sample_inflight: Option<(String, String, String)>,
    /// The Image preview's ring (#227), created at the first Image sample
    /// and dropped with the observer that maps it.
    preview_ring: Option<rosm_scene::SharedRing>,
    parameter_inflight: Option<ParameterInflight>,
    lifecycle_inflight: Option<LifecycleInflight>,
    /// The node whose automatic selection was refused, so the refusal is
    /// reported once and not asked again on every poll.
    refused_node: Option<SelectedNode>,
    /// Record folders a compression thread is working on, so one folder is
    /// never compressed by two threads (#80).
    compressing: Arc<Mutex<HashSet<PathBuf>>>,
    /// The launch files the user chose to evaluate (#326).
    evaluation_memory: EvaluationMemory,
}
impl Backend {
    fn new(startup: Startup, state: Arc<Mutex<PublishedState>>) -> Self {
        Self {
            startup,
            state,
            workspace: None,
            prepared: None,
            built: None,
            selection: None,
            active: None,
            console: None,
            observer: None,
            simulation: None,
            scene: None,
            split: None,
            bridge: None,
            bridge_permitted: false,
            pending_reset: false,
            bridge_mappings: None,
            simulation_evidence: None,
            simulation_stderr: std::collections::BTreeMap::new(),
            simulation_selection: None,
            sequence: 0,
            reported: std::time::Instant::now(),
            graph_refreshed: std::time::Instant::now(),
            pending_build: None,
            pending_run: None,
            previews_stale: false,
            requested_sample: None,
            sample_inflight: None,
            preview_ring: None,
            parameter_inflight: None,
            lifecycle_inflight: None,
            refused_node: None,
            compressing: Arc::new(Mutex::new(HashSet::new())),
            evaluation_memory: EvaluationMemory::default(),
        }
    }
    fn edit(&self, f: impl FnOnce(&mut WorkbenchState)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }
    /// Drive the owned-run table. A rejection becomes the diagnostic and the error.
    fn owned(&self, input: OwnedInput) -> client::Result<()> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .apply_owned(input)
            .map_err(Into::into)
    }
    /// Drive the world table and return the state it settled on.
    fn world(&self, input: WorldInput) -> World {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .apply_world(input)
    }
    /// Build, Install and Start need a resting owned run. An open simulation
    /// is not one for Build and Start, which work beside it; Install stays
    /// exclusive of everything (#192, #193).
    fn ensure_owned_available(&self, input: OwnedInput) -> client::Result<()> {
        if self.active.is_some()
            || (self.simulation.is_some() && input == OwnedInput::InstallRequested)
        {
            return Err(OWNED_OPERATION_ACTIVE.into());
        }
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state
            .owned
            .clone()
            .apply(input)
            .map(drop)
            .map_err(Into::into)
    }
    /// A refused submit of a text field: shown under the field, recorded in
    /// the run output, never in the banner (#139).
    fn field_error(&self, field: InputField, error: String) {
        self.edit(|s| {
            s.append_workbench("workbench", Severity::Error, format!("Error: {error}"));
            s.field_errors.insert(field, error);
        });
    }
    fn error(&self, error: String) {
        self.edit(|s| {
            s.append_workbench("workbench", Severity::Error, format!("Error: {error}"));
            s.diagnostic = Some(error);
        });
    }
    /// Open a simulation: a configuration file, or a launch file's
    /// conversion (#326), which the run record keeps beside its
    /// `workbench-run.json`.
    fn simulation(
        &mut self,
        path: PathBuf,
        conversion: Option<from_launch::Conversion>,
    ) -> client::Result<()> {
        if self.active.is_some() || self.simulation.is_some() {
            return Err("Stop the current run before opening a simulation".into());
        }
        let runtime = self.startup.selection.clone().ok_or(SELECT_RUNTIME_FIRST)?;
        let native = self
            .startup
            .harmonic_native
            .clone()
            .ok_or(HARMONIC_NATIVE_REQUIRED)?;
        // A `*.sim.yaml` file is version 3 (#321), read to the v2 shape, as
        // is a launch file's conversion (#326).
        let configuration = if let Some(conversion) = &conversion {
            let read = rosm_runtime::simulation_v3::read(&conversion.configuration)
                .map_err(|e| format!("simulation configuration: {e}"))?;
            serde_json::to_value(read).map_err(|e| e.to_string())?
        } else if path.to_string_lossy().ends_with(".sim.yaml") {
            rosm_runtime::reset::read_value(&path).map_err(|e| e.to_string())?
        } else {
            client::read_json(&path)?
        };
        let bridge_mappings = match configuration.get("bridge") {
            Some(_) if self.startup.bridge_native.is_none() => {
                return Err(BRIDGE_NATIVE_REQUIRED.into());
            }
            Some(bridge) => {
                let mappings: rosm_bridge::MappingSet = serde_json::from_value(bridge.clone())
                    .map_err(|e| format!("Bridge mappings refused: {e}"))?;
                mappings
                    .validate()
                    .map_err(|e| format!("Bridge mappings refused: {e}"))?;
                Some(mappings)
            }
            None => None,
        };
        self.bridge_mappings = bridge_mappings;
        self.observer = None;
        self.preview_ring = None;
        self.requested_sample = None;
        self.sample_inflight = None;
        self.parameter_inflight = None;
        self.lifecycle_inflight = None;
        self.edit(|s| s.disconnect("Connecting simulation context…"));
        let dir = self.directory("simulation")?;
        // Reserve durable history before any process can start. The coordinator
        // receives a fresh child directory; its own exclusive-create contract stays intact.
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| e.to_string())?;
        // The run record keeps the conversion: the configuration, the files
        // beside it and the report. Nothing goes into the workspace (#326).
        let launch_file = conversion.as_ref().map(|_| path.clone());
        let path = match &conversion {
            Some(conversion) => {
                let write = |name: &str, text: &str| {
                    fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))
                };
                write(CONVERTED_CONFIGURATION, &conversion.configuration)?;
                for (name, text) in &conversion.files {
                    write(name, text)?;
                }
                let report = conversion.report.text();
                write(CONVERSION_REPORT, &report)?;
                self.edit(|s| {
                    s.append_workbench(
                        "simulation",
                        Severity::Info,
                        format!("Converted {}:", path.display()),
                    );
                    for line in report.lines() {
                        s.append_workbench("simulation", Severity::Info, line.to_owned());
                    }
                });
                dir.join(CONVERTED_CONFIGURATION)
            }
            None => path,
        };
        let mut record = json!({"id":dir.file_name().unwrap().to_string_lossy(),"started_at_unix_ns":history_started_at(&json!({"id":dir.file_name().unwrap().to_string_lossy()})),"kind":"simulation","status":"starting","evidence":dir,"configuration":path,"launch_file":launch_file,"identity":null,"historical":false});
        let mut file =
            fs::File::create(dir.join("workbench-run.json")).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut file, &record).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        run_record::annotate(&mut record, &dir);
        self.edit(|s| {
            s.runs.insert(0, record);
            s.runs.truncate(LISTED_RECORDS);
        });
        self.simulation_evidence = Some(dir.clone());
        self.simulation_stderr.clear();
        self.simulation = Some(Client::spawn_with_repository(
            &self.supervisor(),
            "reset-run",
            &path,
            &[&runtime, &native],
            &dir.join("coordinator"),
            self.startup.repository.as_deref(),
        )?);
        self.bridge_permitted = true;
        // The helpers the configuration declares, with the node name
        // each expects, so the Graph attributes their nodes (#182).
        let helpers = configuration["helpers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|helper| {
                (
                    helper["name"].as_str().unwrap_or("").to_owned(),
                    helper["node"].as_str().map(str::to_owned),
                )
            })
            .collect();
        let robot_models = configuration["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|model| model["name"].as_str().map(str::to_owned))
            .collect();
        self.edit(|s| {
            s.historical = None;
            s.diagnostic = None;
            s.view = View::Scene;
            s.bridge = None;
            s.bridge_evidence = None;
            s.helper_nodes = helpers;
            s.robot_models = robot_models;
        });
        self.world(WorldInput::Configured);
        // The simulation is open: a selected script with an empty
        // field takes the use_sim_time text (#194).
        let mut filled = false;
        self.edit(|s| filled = s.prefill_sim_time());
        self.previews_stale |= filled;
        Ok(())
    }
    fn fail(&mut self, error: String) {
        if let Err(cleanup) = self.stop_bridge() {
            self.error(format!("Bridge cleanup unconfirmed: {cleanup}"));
        }
        self.active = None;
        self.observer = None;
        self.preview_ring = None;
        self.requested_sample = None;
        self.sample_inflight = None;
        self.parameter_inflight = None;
        self.lifecycle_inflight = None;
        let simulation_lost = self.simulation.take().is_some();
        self.scene = None;
        {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.scene = None;
            s.live_build_record = None;
            s.live_run = None;
            s.launch_nodes.clear();
            s.program_nodes.clear();
            s.invalidate_scene();
            s.disconnect("Worker connection failed; live data invalidated");
            // The table accepts a connection failure from every state.
            let _ = s.apply_owned(OwnedInput::ConnectionFailed);
            if simulation_lost {
                s.apply_world(WorldInput::Stopped);
            }
        }
        self.error(error);
    }
    fn supervisor(&self) -> PathBuf {
        self.startup.supervisor.clone().unwrap_or_else(|| {
            std::env::current_exe()
                .unwrap_or_default()
                .with_file_name("rosm-supervisor")
        })
    }
    fn initialize(&mut self) -> client::Result<()> {
        // One root for every launch, named in the Workbench tab: a window
        // built in a worktree whose target dir sits in another checkout
        // reads that checkout's worker scripts (#274).
        match rosm_runtime::assets::RuntimeAssets::resolve(self.startup.repository.as_deref()) {
            Ok(assets) => {
                let root = assets.root().to_owned();
                let line = format!("{WORKER_SCRIPTS_FROM} {}", root.display());
                self.edit(|s| s.append_workbench("repository", Severity::Info, line));
                self.startup.repository = Some(root);
            }
            Err(e) if self.startup.repository.is_some() => return Err(e.to_string()),
            // No root found: each launch refuses with the resolver's reason.
            Err(_) => {}
        }
        // The startup list prefills the field once; after that the field is
        // the source of truth and the list is not consulted again (#89).
        let arguments = ProgramArguments::from_vector(self.startup.arguments.clone());
        self.edit(|s| s.arguments = arguments);
        if let Some(path) = self.startup.workspace.clone() {
            self.command(Command::Open(path))?;
        }
        if let Some(path) = self.startup.selection.clone() {
            self.command(Command::SelectRuntime(path))?;
        }
        if let Some(path) = self.startup.program.clone() {
            self.command(Command::SelectProgram(path))?;
        }
        if let Some(path) = self.startup.start_simulation.clone() {
            self.command(Command::Simulation(path))?;
        }
        Ok(())
    }
    /// The `pixi` executable for an install (#121): the startup's named path,
    /// else the first `pixi` on the login shell's path.
    fn pixi(&self) -> client::Result<PathBuf> {
        match &self.startup.pixi {
            Some(path) => path.is_file().then(|| path.clone()),
            None => console::login_path(std::env::vars())
                .and_then(|path| console::find_on_path(&path, "pixi")),
        }
        .ok_or_else(|| console::PIXI_NOT_FOUND.into())
    }
    /// The `pixi.toml` beside the selected `runtime.json`, when one exists
    /// (#120, #121). The selection file is the one source: `SelectRuntime`
    /// replaces it, so the header and the Build refusal name the same manifest.
    fn manifest(&self) -> Option<PathBuf> {
        self.startup
            .selection
            .as_deref()
            .and_then(rosm_workspace::manifest_path)
    }
    /// Drop the observer and every request in flight to it, and show the
    /// disconnect diagnostic: the runtime or the workspace changed.
    fn disconnect(&mut self, diagnostic: &str) {
        self.observer = None;
        self.preview_ring = None;
        self.requested_sample = None;
        self.sample_inflight = None;
        self.parameter_inflight = None;
        self.lifecycle_inflight = None;
        self.edit(|s| s.disconnect(diagnostic));
    }
    /// The runs directory: the explicit evidence root, or `.rosm/runs` under
    /// the open workspace. Every run record is a direct child of it.
    fn runs_root(&self) -> Option<PathBuf> {
        self.startup
            .evidence_root
            .clone()
            .or_else(|| self.workspace.as_ref().map(|w| w.root.join(".rosm/runs")))
    }
    fn directory(&mut self, kind: &str) -> client::Result<PathBuf> {
        let root = self.runs_root().ok_or("open a workspace before running")?;
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        self.sequence += 1;
        Ok(root.join(format!(
            "{kind}-{}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos(),
            self.sequence
        )))
    }
    fn prepare(&mut self) -> client::Result<()> {
        self.edit(|s| s.preparing = true);
        let prepared = self.prepare_workspace();
        self.edit(|s| s.preparing = false);
        prepared
    }
    fn prepare_workspace(&mut self) -> client::Result<()> {
        let had_build = self.built.take().is_some();
        self.prepared = None;
        self.edit(|s| {
            s.build_ready = false;
            s.build_loaded = false;
            s.preview = None;
        });
        if had_build {
            self.refresh_entry_points()?;
        }
        // The Packages view header (#122): the pixi lookup runs a login shell,
        // so it is made once here, and only when there is a manifest to install.
        let manifest = self.manifest();
        let environment = self.selection.as_ref().map(|selection| Environment {
            prefix: selection.runtime_prefix.display().to_string(),
            lock: selection
                .runtime_lock
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            pixi: manifest
                .as_ref()
                .and_then(|_| self.pixi().ok())
                .map(|pixi| pixi.display().to_string()),
            manifest: manifest
                .as_ref()
                .map(|manifest| manifest.display().to_string()),
            installed: selection.runtime_prefix.exists(),
        });
        self.edit(|s| s.environment = environment);
        if let (Some(workspace), Some(selection)) = (&self.workspace, &self.selection) {
            // The rows are published before the preparation, which a
            // missing blocking dependency refuses (#120).
            let mut prefixes = selection.overlays.clone();
            prefixes.push(selection.runtime_prefix.clone());
            let missing = workspace.missing_dependencies(&prefixes);
            self.edit(|s| s.missing_dependencies = missing);
            if !selection.runtime_prefix.exists() {
                return Err(if manifest.is_some() {
                    crate::state::NOT_INSTALLED_PRESS_INSTALL
                } else {
                    crate::state::NOT_INSTALLED_NO_MANIFEST
                }
                .into());
            }
            let prepared = workspace.prepare_with_manifest(
                selection.clone(),
                self.startup.repository.as_deref(),
                manifest.as_deref(),
            )?;
            self.prepared = Some(prepared);
            self.pending_build = None;
            self.pending_run = None;
            self.refresh_previews()?;
        }
        Ok(())
    }
    /// Resolve an entry point of the open workspace to a program path. The
    /// path must pass the same boundary as the file command (#82).
    fn resolve_entry_point(
        &self,
        selected: &SelectedEntryPoint,
    ) -> client::Result<(PathBuf, Vec<LaunchArgument>)> {
        let workspace = self.workspace.as_ref().ok_or("Open a workspace first")?;
        let package = workspace
            .packages
            .iter()
            .find(|p| p.name == selected.package)
            .ok_or_else(|| format!("No package {} in this workspace", selected.package))?;
        let entry = package
            .entry_points
            .iter()
            .find(|e| e.name == selected.name)
            .ok_or_else(|| {
                format!(
                    "No entry point {} in package {}",
                    selected.name, selected.package
                )
            })?;
        if let Some(reason) = &entry.unselectable {
            return Err(reason.clone());
        }
        let path = fs::canonicalize(&entry.path).map_err(|e| e.to_string())?;
        // A built console script or executable lives in the build's install
        // space, which an explicit evidence root puts outside the workspace (#221).
        let install = self
            .install_space()
            .and_then(|install| fs::canonicalize(install).ok());
        let inside = path.starts_with(&workspace.root)
            || install.is_some_and(|install| path.starts_with(install));
        if !inside || !path.is_file() {
            return Err(
                "Choose a program inside this workspace or its build's install space".into(),
            );
        }
        Ok((path, entry.arguments.clone()))
    }
    /// The install space of the current successful build, if any (#221).
    fn install_space(&self) -> Option<PathBuf> {
        self.built
            .as_ref()
            .map(|built| built.build_evidence.join("install"))
    }
    /// Rerun entry point discovery against the install space of the current
    /// successful build, or against none, and republish the packages. A
    /// selected entry point stays selected and its program path follows the
    /// new resolution; a resolution that fails keeps the previous path (#82).
    fn refresh_entry_points(&mut self) -> client::Result<()> {
        let Some(workspace) = self.workspace.take() else {
            return Ok(());
        };
        let install = self.install_space();
        let workspace = workspace.with_install(install.as_deref());
        self.edit(|s| s.workspace = Some(json!(workspace)));
        self.workspace = Some(workspace);
        let selected = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .selected_entry_point
            .clone();
        if let Some(selected) = selected
            && let Ok((path, arguments)) = self.resolve_entry_point(&selected)
        {
            self.edit(|s| {
                s.entrypoint = Some(path.display().to_string());
                s.launch_arguments = arguments;
            });
        }
        Ok(())
    }
    fn refresh_previews(&mut self) -> client::Result<()> {
        if self.prepared.is_none() || self.active.is_some() {
            return Ok(());
        }
        if self.pending_build.is_none() {
            self.pending_build = Some(self.directory("build")?);
        }
        let build_path = self.pending_build.as_ref().unwrap();
        let build = json!({"evidence":build_path,"identity":self.prepared.as_ref().unwrap().identity(),"command":self.prepared.as_ref().unwrap().build_preview(build_path)?});
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut program = json!({"entrypoint":state.entrypoint,"arguments":state.arguments.vector,"availability":"Build first to resolve the generated overlay"});
        if self.built.is_some()
            && let Some(script) = state.entrypoint
        {
            // A launch file's record is a launch run (#131), named by its kind.
            let kind = if is_launch_file(Path::new(&script)) {
                LAUNCH_KIND
            } else {
                "run"
            };
            if !self.pending_run.as_ref().is_some_and(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(&format!("{kind}-")))
            }) {
                self.pending_run = Some(self.directory(kind)?);
            }
            let path = self.pending_run.as_ref().unwrap();
            let run = RunIdentity {
                id: path.file_name().unwrap().to_string_lossy().into_owned(),
                generation: 1,
            };
            let command = self.built.as_ref().unwrap().python_preview(
                Path::new(&script),
                &state.arguments.vector,
                run.clone(),
                path,
            )?;
            let mut identity = self.built.as_ref().unwrap().identity().clone();
            identity.run = Some(run.clone());
            program = json!({"evidence":path,"identity":identity,"run":run,"command":command});
        }
        self.edit(|s| {
            s.preview = Some(json!({"build":build,"program":program}));
            s.build_ready = self.built.is_some();
            s.build_loaded = self.built.is_some();
        });
        Ok(())
    }
    fn request_latest_sample(&mut self) -> client::Result<()> {
        if self.sample_inflight.is_none()
            && let Some((name, kind)) = &self.requested_sample
        {
            let mut arguments = json!({"topic":name,"type":kind});
            if kind == IMAGE {
                if self.preview_ring.is_none() {
                    self.preview_ring =
                        Some(rosm_scene::SharedRing::create().map_err(|e| e.to_string())?);
                }
                let ring = self.preview_ring.as_ref().map(rosm_scene::SharedRing::name);
                arguments["ring"] = json!({"name":ring,"buffers":rosm_scene::SLOT_COUNT,
                    "max_bytes":rosm_scene::MAX_SLOT_BYTES});
            }
            let result = self
                .observer
                .as_mut()
                .ok_or("Connect graph first")?
                .request_tracked("sample", arguments);
            match result {
                Ok(id) => self.sample_inflight = Some((id, name.clone(), kind.clone())),
                // A full bounded queue is backpressure, not lost process ownership.
                // Keep only the latest selection and retry after completions drain.
                Err(client::RequestError::Capacity) => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(())
    }
    /// Parse one value field text as the declared type of the named row, or
    /// as the type a prefix names. A text that does not parse marks only its
    /// row and is the error, so nothing is sent (#79).
    /// The parameter value to send, or `None` after a refused parse, which is
    /// shown at the value field.
    fn parse_parameter(&self, name: &str, text: &str) -> client::Result<Option<serde_json::Value>> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let declared = state
            .parameters
            .rows
            .iter()
            .find(|row| row.name == name)
            .map(|row| row.type_name.clone())
            .ok_or_else(|| {
                let node = state
                    .parameters
                    .node
                    .as_ref()
                    .map(SelectedNode::fully_qualified)
                    .unwrap_or_default();
                format!("No parameter {name} on {node}")
            })?;
        let (type_name, value) = parse_parameter_text(text, &declared);
        let Some(value) = value else {
            // The table rejection would become the banner; it belongs to the field.
            let banner = state.diagnostic.clone();
            let error = state
                .apply_parameters(ParameterInput::ParseRefused {
                    name: name.into(),
                    type_name,
                })
                .unwrap_err();
            state.diagnostic = banner;
            drop(state);
            self.field_error(InputField::ParameterValue, error);
            return Ok(None);
        };
        Ok(Some(
            json!({"name": name, "type": type_name, "value": value}),
        ))
    }
    /// Check the request against the table on a copy, send it, then apply it.
    /// A refused request or a request the client cannot send changes nothing.
    fn request_parameters(
        &mut self,
        request: ParameterRequest,
        arguments: serde_json::Value,
    ) -> client::Result<()> {
        let node = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state
                .parameters
                .apply_check(ParameterInput::Requested(request.clone()))?;
            state.parameters.node.clone().ok_or("No node selected")?
        };
        self.send_parameter_request(node, request.operation(), arguments)?;
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .apply_parameters(ParameterInput::Requested(request))
    }
    fn send_parameter_request(
        &mut self,
        node: SelectedNode,
        operation: ParameterOperation,
        mut arguments: serde_json::Value,
    ) -> client::Result<()> {
        let observer = self
            .observer
            .as_mut()
            .filter(|observer| observer.live)
            .ok_or("Connect the native graph before a parameter operation")?;
        arguments["node"] = json!(node.name);
        arguments["namespace"] = json!(node.namespace);
        let id = observer
            .request_tracked(operation.request(), arguments)
            .map_err(|e| e.to_string())?;
        self.parameter_inflight = Some(ParameterInflight {
            id,
            node,
            operation,
        });
        self.edit(|s| s.diagnostic = None);
        Ok(())
    }
    /// Check the lifecycle request against the table on a copy, send it, then
    /// apply it. A refused request or a request the client cannot send changes
    /// nothing (#81).
    fn request_lifecycle(
        &mut self,
        request: LifecycleRequest,
        arguments: serde_json::Value,
    ) -> client::Result<()> {
        let (node, operation) = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let operation = state
                .lifecycle
                .apply_check(LifecycleInput::Requested(request.clone()))?
                .ok_or("No lifecycle operation to send")?;
            let node = state.lifecycle.node.clone().ok_or("No node selected")?;
            (node, operation)
        };
        self.send_lifecycle_request(&node, operation, arguments)?;
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .apply_lifecycle(LifecycleInput::Requested(request))
            .map(|_| ())
    }
    fn send_lifecycle_request(
        &mut self,
        node: &SelectedNode,
        operation: LifecycleOperation,
        arguments: serde_json::Value,
    ) -> client::Result<()> {
        let observer = self
            .observer
            .as_mut()
            .ok_or("Connect the native graph before a lifecycle operation")?;
        self.lifecycle_inflight = Some(send_lifecycle(observer, node, operation, arguments)?);
        self.edit(|s| s.diagnostic = None);
        Ok(())
    }
    fn command(&mut self, command: Command) -> client::Result<()> {
        match command {
            Command::Open(path) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the owned run before changing workspace".into());
                }
                let workspace = Workspace::open(&path)?;
                self.edit(|s| {
                    s.workspace = Some(json!(workspace));
                    s.entrypoint = None;
                    s.selected_entry_point = None;
                    s.launch_arguments.clear();
                    s.historical = None;
                    // No simulation is open here, so Graph is the front view (#159).
                    s.view = View::Graph;
                });
                self.workspace = Some(workspace);
                // A refused preparation still shows this workspace's runs (#105).
                let prepared = self.prepare();
                self.follow_selection("Workspace changed; connect graph explicitly")?;
                self.load_history()?;
                prepared?;
            }
            Command::SelectRuntime(path) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the owned operation before changing runtime".into());
                }
                let selected: Selection =
                    serde_json::from_value(client::read_json(&path)?).map_err(|e| e.to_string())?;
                self.selection = Some(selected.anchored(&path).map_err(|e| e.to_string())?);
                // The manifest and the console's selection follow the
                // current selection file, not the one the window opened with.
                self.startup.selection = Some(path.clone());
                let manifest = self.manifest().map(|p| p.display().to_string());
                self.edit(|s| {
                    s.selection_path = Some(path.display().to_string());
                    s.manifest_path = manifest;
                });
                let prepared = self.prepare();
                self.follow_selection(RUNTIME_CHANGED)?;
                prepared?;
            }
            Command::SelectProgram(path) => {
                let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
                let workspace = self.workspace.as_ref().ok_or("Open a workspace first")?;
                if !path.starts_with(&workspace.root) || !path.is_file() {
                    return Err("Choose a program inside this workspace".into());
                }
                self.edit(|s| {
                    s.select_program(path.display().to_string());
                    s.selected_entry_point = None;
                    s.launch_arguments.clear();
                    s.diagnostic = None;
                });
                self.refresh_previews()?;
            }
            Command::SelectEntryPoint { package, name } => {
                if self.active.is_some() {
                    return Err("Stop the owned run before changing program".into());
                }
                let selected = SelectedEntryPoint { package, name };
                let (path, arguments) = self.resolve_entry_point(&selected)?;
                self.edit(|s| {
                    s.select_program(path.display().to_string());
                    s.selected_entry_point = Some(selected);
                    s.launch_arguments = arguments;
                    s.diagnostic = None;
                });
                self.refresh_previews()?;
            }
            Command::Build => {
                self.ensure_owned_available(OwnedInput::BuildRequested)?;
                let path = self
                    .pending_build
                    .clone()
                    .ok_or("Prepare the exact build command first")?;
                let operation = self
                    .prepared
                    .as_ref()
                    .ok_or("Select a valid runtime before building")?
                    .start_build(&self.supervisor(), &path);
                let operation = match operation {
                    Ok(operation) => operation,
                    Err(error) => {
                        if path.exists() {
                            self.pending_build = None;
                            self.refresh_previews()?;
                        }
                        return Err(error);
                    }
                };
                self.pending_build = None;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                self.edit(|s| {
                    s.build_ready = false;
                    s.build_loaded = false;
                    s.diagnostic = None;
                    s.historical = None;
                    s.append_workbench(
                        "build",
                        Severity::Info,
                        format!("Build evidence: {}", path.display()),
                    );
                });
                self.owned(OwnedInput::BuildRequested)?;
                // Install-space executables are listed only while a build is
                // ready, so the list returns to the source until this one ends.
                if self.built.take().is_some() {
                    self.refresh_entry_points()?;
                }
                self.active = Some(Active {
                    operation,
                    kind: "build",
                    id,
                    manifest: None,
                    phase: None,
                    warm_up: None,
                    cancel: Arc::default(),
                    warmed: false,
                });
                self.record_active("building")?;
            }
            Command::Install => {
                // The install needs no prepared workspace and no prefix: it
                // runs with no ROS context (#140).
                self.ensure_owned_available(OwnedInput::InstallRequested)?;
                let manifest = self.manifest().ok_or(NO_MANIFEST_BESIDE_SELECTION)?;
                let pixi = self.pixi()?;
                // pixi gets the window's own identity and locale, never the
                // selected context, with its own folder first on PATH.
                let mut environment: std::collections::BTreeMap<String, String> = std::env::vars()
                    .filter(|(name, _)| console::INHERITED_NAMES.contains(&name.as_str()))
                    .collect();
                let path = std::env::var("PATH").unwrap_or_default();
                environment.insert(
                    "PATH".into(),
                    match pixi.parent() {
                        Some(folder) if !path.is_empty() => {
                            format!("{}:{path}", folder.to_string_lossy())
                        }
                        Some(folder) => folder.to_string_lossy().into_owned(),
                        None => path,
                    },
                );
                let path = self.directory(INSTALL_KIND)?;
                let operation = rosm_workspace::start_install(
                    &self.supervisor(),
                    &path,
                    &manifest,
                    &pixi,
                    environment,
                )?;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                self.edit(|s| {
                    s.diagnostic = None;
                    s.historical = None;
                    s.append_workbench(
                        "install",
                        Severity::Info,
                        format!("Install evidence: {}", path.display()),
                    );
                });
                self.owned(OwnedInput::InstallRequested)?;
                self.active = Some(Active {
                    operation,
                    kind: INSTALL_KIND,
                    id,
                    manifest: Some(manifest),
                    phase: None,
                    warm_up: None,
                    cancel: Arc::default(),
                    warmed: false,
                });
                self.record_active("installing")?;
            }
            Command::SetArguments(text) => {
                // The vector applies to the next Start only: a live run is
                // never touched, and the preview follows when no run holds
                // the controls (#89).
                let arguments = ProgramArguments::from_text(text);
                self.edit(|s| {
                    s.arguments = arguments;
                    s.field_errors.remove(&InputField::Arguments);
                });
                self.previews_stale = true;
            }
            Command::Start => {
                self.ensure_owned_available(OwnedInput::StartRequested)?;
                let state = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if let Some(error) = state.arguments.error {
                    self.field_error(InputField::Arguments, error);
                    return Ok(());
                }
                let program = state
                    .entrypoint
                    .clone()
                    .ok_or("Select a Python program first")?;
                let path = self
                    .pending_run
                    .clone()
                    .ok_or("Prepare the selected program command first")?;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                let run = RunIdentity {
                    id: id.clone(),
                    generation: 1,
                };
                let live_run = run.clone();
                let built = self
                    .built
                    .as_ref()
                    .ok_or("Build the selected workspace successfully first")?;
                let kind = if is_launch_file(Path::new(&program)) {
                    LAUNCH_KIND
                } else {
                    "run"
                };
                // Beside an open simulation the program runs under the
                // coordinator's observed ROS context, and the coordinator's
                // start follows the program's (#192).
                let beside;
                let built = if self.simulation.is_some() {
                    if kind == LAUNCH_KIND {
                        return Err(LAUNCH_FILE_BESIDE_SIMULATION.into());
                    }
                    if let Some(reason) = state.start_beside_refusal() {
                        return Err(format!("Start program refused: {reason}"));
                    }
                    if !state.can_start_beside_simulation() {
                        return Err(OWNED_OPERATION_ACTIVE.into());
                    }
                    let selection = self
                        .simulation_selection
                        .as_ref()
                        .ok_or(SIMULATION_CONTEXT_NOT_OBSERVED)?;
                    // The context check below reads the runtime's package
                    // records; the banner says Start was taken (#259).
                    self.edit(|s| s.diagnostic = Some(STARTING_PROGRAM.into()));
                    beside = built.beside(selection.domain, selection.discovery.clone())?;
                    &beside
                } else {
                    built
                };
                let operation = if kind == LAUNCH_KIND {
                    // Checked against the declared arguments before anything runs.
                    let pairs = match launch_argument_pairs(
                        &state.arguments.vector,
                        &state.launch_arguments,
                    ) {
                        Ok(pairs) => pairs,
                        Err(error) => {
                            self.field_error(InputField::Arguments, error);
                            return Ok(());
                        }
                    };
                    built.launch_file(Path::new(&program), &pairs, run, &self.supervisor(), &path)
                } else {
                    built.launch_python(
                        Path::new(&program),
                        &state.arguments.vector,
                        run,
                        &self.supervisor(),
                        &path,
                    )
                };
                let operation = match operation {
                    Ok(operation) => operation,
                    Err(error) => {
                        if path.exists() {
                            self.pending_run = None;
                            self.refresh_previews()?;
                        }
                        return Err(error);
                    }
                };
                self.pending_run = None;
                // The program imports the retained overlay, so its build
                // record is in use until the program ends (#80).
                let build_record = self
                    .built
                    .as_ref()
                    .and_then(|built| built.build_evidence.file_name())
                    .map(|name| name.to_string_lossy().into_owned());
                let launch_nodes = operation.launch_nodes().to_vec();
                self.edit(|s| {
                    s.diagnostic = None;
                    s.historical = None;
                    s.live_build_record = build_record;
                    s.live_run = Some(live_run);
                    s.launch_nodes = launch_nodes;
                    s.append_workbench(
                        "run",
                        Severity::Info,
                        format!("Run evidence: {}", path.display()),
                    );
                });
                self.owned(OwnedInput::StartRequested)?;
                self.active = Some(Active {
                    operation,
                    kind,
                    id,
                    manifest: None,
                    phase: None,
                    warm_up: None,
                    cancel: Arc::default(),
                    warmed: false,
                });
                self.record_active("starting")?;
                // The observer is not bound to the run, so a live one stays (#110).
                self.observe_unless_current()?;
                // Start keeps the current view (#251).
                if self.simulation.is_some()
                    && let Err(error) = self.command(Command::StartSimulation)
                {
                    // The program must not run against a world that never
                    // started: the owned stop path ends it, and the one
                    // error names both.
                    let stopped = self.command(Command::Stop);
                    let mut error =
                        format!("Simulation start failed, the program is stopped: {error}");
                    if let Err(stop) = stopped {
                        error.push_str(&format!("; the stop failed too: {stop}"));
                    }
                    return Err(error);
                }
            }
            Command::Stop => {
                if let Some(active) = &mut self.active {
                    // Stop owned run stops the started run alone; a simulation
                    // beside it keeps running (#178, #193).
                    active.cancel.store(true, Ordering::Relaxed);
                    let stopped = active.operation.stop();
                    return stopped.and(self.owned(OwnedInput::StopRequested));
                }
                // Continue stopping other owned leases even when one cleanup fails.
                self.pending_reset = false;
                self.bridge_permitted = false;
                let mut cleanup = self.stop_bridge();
                if self.simulation.is_some() || self.simulation_selection.is_some() {
                    self.scene = None;
                    self.observer = None;
                    self.preview_ring = None;
                    self.requested_sample = None;
                    self.sample_inflight = None;
                    self.parameter_inflight = None;
                    self.lifecycle_inflight = None;
                    self.simulation_selection = None;
                    self.edit(|s| {
                        s.invalidate_scene();
                        s.scene = None;
                        s.disconnect("Owned simulation stopping");
                    });
                }
                if let Some(simulation) = &mut self.simulation {
                    cleanup = cleanup.and(simulation.stop());
                }
                cleanup?;
            }
            Command::Observe => {
                self.start_observer()?;
                self.edit(|s| s.view = View::Graph);
            }
            Command::SceneOverlays(on) => {
                let arguments = {
                    let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    state.set_scene_overlays(on);
                    graph_arguments(&state)
                };
                if let Some(observer) = self.observer.as_mut().filter(|o| o.live) {
                    observer.request("graph", arguments)?;
                }
            }
            Command::Graph => {
                let arguments =
                    graph_arguments(&self.state.lock().unwrap_or_else(|e| e.into_inner()));
                self.observer
                    .as_mut()
                    .ok_or("Connect the native graph first")?
                    .request("graph", arguments)?
            }
            Command::Sample { name, kind } => {
                if self.observer.as_ref().is_none_or(|observer| !observer.live) {
                    return Err("Connect the native graph before requesting a sample".into());
                }
                // A topic and a node are never both selected (#79).
                self.parameter_inflight = None;
                self.lifecycle_inflight = None;
                {
                    let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    s.sample = None;
                    s.diagnostic = None;
                    let _ = s.apply_parameters(ParameterInput::Cleared);
                    let _ = s.apply_lifecycle(LifecycleInput::Cleared);
                    s.selection = GraphSelection::Topic(name.clone());
                }
                self.requested_sample = Some((name, kind));
                self.request_latest_sample()?;
            }
            Command::SelectNode { name, namespace } => {
                if self.observer.as_ref().is_none_or(|observer| !observer.live) {
                    return Err("Connect the native graph before selecting a node".into());
                }
                let node = SelectedNode { name, namespace };
                let known = self
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .graph
                    .as_ref()
                    .and_then(|graph| graph["nodes"].as_array())
                    .is_some_and(|nodes| {
                        nodes.iter().any(|candidate| {
                            candidate["name"] == node.name.as_str()
                                && candidate["namespace"] == node.namespace.as_str()
                        })
                    });
                if !known {
                    return Err(format!(
                        "No node {} in the current graph",
                        node.fully_qualified()
                    ));
                }
                // Check both tables on a copy, send both requests, then apply.
                // A request the client cannot send changes nothing: the tables
                // keep the previous selection, the previous requests in flight
                // still land, and no section waits for a completion that never
                // comes (#79, #81).
                {
                    let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    s.parameters
                        .apply_check(ParameterInput::Selected(node.clone()))?;
                    s.lifecycle
                        .apply_check(LifecycleInput::Selected(node.clone()))?;
                }
                let parameter_inflight = self.parameter_inflight.take();
                if let Err(error) =
                    self.send_parameter_request(node.clone(), ParameterOperation::List, json!({}))
                {
                    self.parameter_inflight = parameter_inflight;
                    return Err(error);
                }
                let lifecycle_inflight = self.lifecycle_inflight.take();
                if let Err(error) =
                    self.send_lifecycle_request(&node, LifecycleOperation::GetState, json!({}))
                {
                    // The parameter request already sent names a node no table
                    // shows, so its completion is discarded on arrival.
                    self.parameter_inflight = parameter_inflight;
                    self.lifecycle_inflight = lifecycle_inflight;
                    return Err(error);
                }
                // The topic selection goes with the sample it requested.
                self.requested_sample = None;
                self.sample_inflight = None;
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.sample = None;
                s.diagnostic = None;
                // The view empties the value field on a node selection.
                s.field_errors.remove(&InputField::ParameterValue);
                s.apply_parameters(ParameterInput::Selected(node.clone()))?;
                s.apply_lifecycle(LifecycleInput::Selected(node.clone()))?;
                s.selection = GraphSelection::Node(node);
            }
            Command::ResetSelection => {
                let default = self
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .default_selection();
                // Escape without a live graph is not a refusal.
                let live = self.observer.as_ref().is_some_and(|observer| observer.live);
                match default {
                    GraphSelection::Node(node) if live => self.command(Command::SelectNode {
                        name: node.name,
                        namespace: node.namespace,
                    })?,
                    _ => self.edit(|s| s.selection = GraphSelection::None),
                }
            }
            Command::RefreshLifecycle => {
                self.request_lifecycle(LifecycleRequest::Refresh, json!({}))?;
            }
            Command::RequestTransition { id } => {
                let label = self
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .lifecycle
                    .transitions
                    .iter()
                    .find(|transition| transition.id == id)
                    .map(|transition| transition.label.clone())
                    .unwrap_or_default();
                let arguments = json!({ "transition": id, "label": label });
                self.request_lifecycle(LifecycleRequest::Transition { id }, arguments)?;
            }
            Command::ListParameters => {
                self.request_parameters(ParameterRequest::List, json!({}))?;
            }
            Command::GetParameters { names } => {
                let names = if names.is_empty() {
                    self.state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .parameters
                        .rows
                        .iter()
                        .map(|row| row.name.clone())
                        .collect()
                } else {
                    names
                };
                let arguments = json!({ "names": names });
                self.request_parameters(ParameterRequest::Get { names }, arguments)?;
            }
            Command::SetParameter { name, text } => {
                let Some(value) = self.parse_parameter(&name, &text)? else {
                    return Ok(());
                };
                let arguments = json!({ "parameters": [value] });
                self.request_parameters(ParameterRequest::Set { name }, arguments)?;
            }
            Command::SetParametersAtomically { values } => {
                let mut parameters = Vec::new();
                let mut names = Vec::new();
                for (name, text) in values {
                    let Some(value) = self.parse_parameter(&name, &text)? else {
                        return Ok(());
                    };
                    parameters.push(value);
                    names.push(name);
                }
                let arguments = json!({ "parameters": parameters });
                self.request_parameters(ParameterRequest::SetAtomically { names }, arguments)?;
            }
            Command::FieldEdited(field) => {
                self.edit(|s| {
                    s.field_errors.remove(&field);
                });
            }
            Command::View(view) => {
                self.parameter_inflight = None;
                self.lifecycle_inflight = None;
                {
                    let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    s.view = view;
                    s.historical = None;
                    let _ = s.apply_parameters(ParameterInput::Cleared);
                    let _ = s.apply_lifecycle(LifecycleInput::Cleared);
                }
                self.camera(rosm_scene::CameraCommand::Visible {
                    visible: self.scene_shown(),
                })?;
            }
            Command::Split(split) => {
                self.split = split;
                self.camera(rosm_scene::CameraCommand::Visible {
                    visible: self.scene_shown(),
                })?;
            }
            Command::Camera(command) => self.camera(command)?,
            Command::History(id) => {
                // The original output comes through the run record reader, so
                // a compressed log shows its plain text (#80).
                let output = self
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .runs
                    .iter()
                    .find(|run| run["id"] == id.as_str())
                    .and_then(|run| Some((run, run_record::record_folder(run)?)))
                    .map(|(run, folder)| historical_output(run, &folder));
                self.edit(|s| {
                    s.show_history(id.clone());
                    s.historical_output = output.map(|text| (id, text));
                });
                if let Some(scene) = &self.scene {
                    scene.command(rosm_scene::CameraCommand::Visible { visible: false });
                }
            }
            Command::JournalRun(id) => {
                // The record's own logs, through the run record reader, so a
                // compressed log reads as its plain text.
                let folder = id.as_ref().and_then(|id| {
                    self.state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .runs
                        .iter()
                        .find(|run| run["id"] == id.as_str())
                        .and_then(run_record::record_folder)
                });
                let read = |name: &str| {
                    folder
                        .as_ref()
                        .and_then(|folder| {
                            run_record::read_tail(&folder.join(name), JOURNAL_RECORD_BYTES).ok()
                        })
                        .unwrap_or_default()
                };
                let (stdout, stderr) = (read("stdout.log"), read("stderr.log"));
                self.edit(|s| s.show_journal(id, &stdout, &stderr));
            }
            Command::DeleteRecord(id) => {
                let live = self.live_record_ids().contains(&id);
                // The live program imports the retained overlay from its
                // build record, so that record is in use until it ends (#80).
                let in_use = self
                    .active
                    .as_ref()
                    .is_some_and(|active| active.kind == "run" || active.kind == LAUNCH_KIND)
                    && self.built.as_ref().is_some_and(|built| {
                        built
                            .build_evidence
                            .file_name()
                            .is_some_and(|name| name == id.as_str())
                    });
                let root = self.runs_root().ok_or("Open a workspace first")?;
                let compressing = self
                    .compressing
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|folder| folder.file_name().is_some_and(|name| name == id.as_str()));
                let result = if live {
                    Err(LIVE_RUN_CANNOT_BE_DELETED.to_string())
                } else if in_use {
                    Err(BUILD_RECORD_IN_USE.to_string())
                } else if compressing {
                    Err(RECORD_BEING_COMPRESSED.to_string())
                } else {
                    run_record::delete_record(&root, &id)
                };
                if let Err(error) = result {
                    // Shown beside the record only, not again in the strip.
                    self.edit(|s| s.delete_failure = Some((id.clone(), error)));
                    return Ok(());
                }
                // The deleted folder may hold the retained overlay. Start then
                // needs a new build instead of a missing install space.
                if self.built.as_ref().is_some_and(|built| {
                    built
                        .build_evidence
                        .file_name()
                        .is_some_and(|n| n == id.as_str())
                }) {
                    self.built = None;
                    self.refresh_entry_points()?;
                    self.refresh_previews()?;
                }
                self.edit(|s| {
                    s.delete_failure = None;
                    s.diagnostic = None;
                    if s.historical.as_deref() == Some(id.as_str()) {
                        s.historical = None;
                        s.historical_output = None;
                    }
                    if s.journal_run.as_deref() == Some(id.as_str()) {
                        s.show_journal(None, "", "");
                    }
                });
                self.load_history()?;
            }
            command @ (Command::Editor | Command::EditAt { .. }) => {
                let configured = self.startup.editor.clone();
                let path = match command {
                    // A configured editor gets `path:line`, which most accept;
                    // shortcut: `open -t` takes no line, so it gets the path alone.
                    Command::EditAt { path, line } if configured.is_some() => {
                        format!("{path}:{line}")
                    }
                    Command::EditAt { path, .. } => path,
                    _ => self
                        .state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .editor_target()
                        .ok_or("Open a workspace or select a program to edit")?,
                };
                let editor =
                    configured.unwrap_or_else(|| vec!["/usr/bin/open".into(), "-t".into()]);
                let (program, args) = editor.split_first().ok_or("Editor executable is empty")?;
                let mut child = std::process::Command::new(program)
                    .args(args)
                    .arg(path)
                    .spawn()
                    .map_err(|e| e.to_string())?;
                let shared = self.state.clone();
                thread::spawn(move || {
                    if let Ok(status) = child.wait()
                        && !status.success()
                    {
                        shared.lock().unwrap_or_else(|e| e.into_inner()).diagnostic =
                            Some(format!("External editor exited {status}"));
                    }
                });
            }
            Command::Simulation(path) => self.simulation(path, None)?,
            Command::LaunchForm(file) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the current run before opening a simulation".into());
                }
                let prepared = self.prepared.as_ref().ok_or(SELECT_RUNTIME_FIRST)?;
                // The text reader resolves `get_package_share_directory` with
                // the last Build first, as the conversion does.
                let prefixes = std::iter::once(prepared.workspace.root.join(".rosm/install"))
                    .chain(
                        prepared
                            .environment()
                            .get("AMENT_PREFIX_PATH")
                            .into_iter()
                            .flat_map(|paths| paths.split(':'))
                            .filter(|p| !p.is_empty())
                            .map(PathBuf::from),
                    )
                    .collect();
                let no_xacro =
                    |_: &Path, _: &[String]| -> Result<String, String> { Ok(String::new()) };
                let environment = from_launch::Environment {
                    prefixes,
                    runtime_prefix: prepared.selection().runtime_prefix.clone(),
                    environment: prepared.environment().clone(),
                    xacro: &no_xacro,
                };
                // A file the text reader cannot parse has no rows; the
                // conversion names why.
                let declared =
                    from_launch::declared_arguments(&file, &environment).unwrap_or_default();
                self.sequence += 1;
                let id = self.sequence;
                self.edit(|s| s.launch_form = Some(LaunchForm { id, file, declared }));
            }
            Command::SimulationFromLaunch {
                file,
                arguments,
                evaluate,
            } => {
                let selection = self
                    .prepared
                    .as_ref()
                    .ok_or(SELECT_RUNTIME_FIRST)?
                    .selection()
                    .clone();
                if evaluate {
                    self.evaluation_memory.approve(&file);
                }
                let evaluate = self.evaluation_memory.approved(&file);
                let assets = if evaluate {
                    Some(
                        rosm_runtime::assets::RuntimeAssets::resolve(
                            self.startup.repository.as_deref(),
                        )
                        .map_err(|e| e.to_string())?,
                    )
                } else {
                    None
                };
                let located = file.clone();
                match from_launch::convert_selection(
                    selection,
                    &|_| Ok(located.clone()),
                    &arguments,
                    &[],
                    assets.as_ref(),
                ) {
                    Ok(conversion) => self.simulation(file, Some(conversion))?,
                    // The window asks once; the choice holds for the file (Q10).
                    Err(sentence) if !evaluate && sentence.ends_with(from_launch::EVALUATE) => {
                        self.sequence += 1;
                        let id = self.sequence;
                        self.edit(|s| {
                            s.evaluation_request = Some(EvaluationRequest {
                                id,
                                file,
                                arguments,
                                sentence,
                            })
                        });
                    }
                    Err(sentence) => return Err(sentence),
                }
            }
            Command::OpenConsole { replica, output } => {
                {
                    let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    state.console.clone().apply(ConsoleInput::OpenRequested)?;
                }
                if self.prepared.is_none() {
                    return Err(CONSOLE_NEEDS_RUNTIME.into());
                }
                let path = self.directory("console")?;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                let runs_root = path.parent().ok_or("runs directory absent")?.to_owned();
                let prepared = self.prepared.as_ref().ok_or(CONSOLE_NEEDS_RUNTIME)?;
                let workspace_root = prepared.workspace.root.clone();
                let shell = console::shell_command(
                    prepared.environment(),
                    std::env::vars(),
                    command_line_directory().as_deref(),
                    self.startup.selection.as_deref(),
                    &workspace_root,
                    &path,
                    &runs_root,
                );
                // The zsh startup shim keeps the context first on PATH after
                // the profile (#94); it is constant and lives beside the
                // records, written fresh before every session.
                if let Some(zdotdir) = shell.environment.get("ZDOTDIR") {
                    console::write_zsh_shim(Path::new(zdotdir))
                        .map_err(|e| console::console_message(console::ZSH_SHIM_WRITE_FAILED, e))?;
                }
                // The muted context notice is the session's first line (#156).
                let selection = prepared.selection();
                let notice = console::context_notice(
                    &selection.runtime_prefix,
                    selection.domain,
                    &selection.overlays,
                );
                console::print_notice(&replica, &notice).map_err(|e| e.to_string())?;
                let operation =
                    prepared.start_console(&self.supervisor(), &path, &id, shell, &replica)?;
                let recorder = console::Recorder::create(operation.evidence_dir())
                    .map_err(|e| console::console_message(console::RECORD_CREATE_FAILED, e))?;
                self.console = Some(ConsoleActive {
                    operation,
                    id: id.clone(),
                    phase: None,
                    output,
                    recorder: Some(recorder),
                });
                self.edit(|s| {
                    s.diagnostic = None;
                    s.console = ConsoleSession::Starting;
                    s.console_id = Some(id);
                    s.append_workbench(
                        "console",
                        Severity::Info,
                        console::console_message(console::CONSOLE_EVIDENCE_LINE, path.display()),
                    );
                });
                self.record_console("starting")?;
            }
            Command::CloseConsole => {
                {
                    let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    state.console = state.console.clone().apply(ConsoleInput::CloseRequested)?;
                }
                if let Some(console) = &mut self.console {
                    console.operation.stop()?;
                }
            }
            Command::Pause | Command::Resume | Command::Reset | Command::StartSimulation => {
                let operation = match command {
                    Command::Pause => WorldOperation::Pause,
                    Command::Resume => WorldOperation::Resume,
                    Command::StartSimulation => WorldOperation::Start,
                    _ => WorldOperation::Reset,
                };
                let op = operation.name();
                if operation == WorldOperation::Reset {
                    self.bridge_permitted = false;
                    self.stop_bridge()?;
                    // Reset stops the program beside the simulation first;
                    // the coordinator's reset follows its end (#193).
                    if self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.kind == "run")
                        && self.simulation.is_some()
                    {
                        self.command(Command::Stop)?;
                        self.pending_reset = true;
                        self.world(WorldInput::Requested(operation));
                        return Ok(());
                    }
                } else if operation == WorldOperation::Start
                    && self
                        .bridge
                        .as_ref()
                        .is_some_and(|b| b.status().state == "faulted")
                {
                    self.stop_bridge()?;
                }
                self.simulation
                    .as_mut()
                    .ok_or("No owned simulation")?
                    .request(
                        op,
                        if operation == WorldOperation::Reset {
                            json!({"confirm_external":true})
                        } else {
                            json!({})
                        },
                    )?;
                self.world(WorldInput::Requested(operation));
            }
        }
        Ok(())
    }
    /// The node the window shows is selected as a click would select it
    /// whenever its parameters are not loaded: the default node at startup
    /// (#173), the selected node after a view switch cleared its sections,
    /// and the default node when the selected one leaves discovery (#166).
    /// A refusal is reported once: the selection is set anyway, and that
    /// node is not asked again.
    fn select_default_node(&mut self) {
        if self.observer.as_ref().is_none_or(|observer| !observer.live) {
            return;
        }
        let node = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match s.selected() {
                GraphSelection::Node(node) if s.parameters.node.as_ref() != Some(&node) => node,
                _ => return,
            }
        };
        if self.refused_node.as_ref() == Some(&node) {
            return;
        }
        match self.command(Command::SelectNode {
            name: node.name.clone(),
            namespace: node.namespace.clone(),
        }) {
            Ok(()) => self.refused_node = None,
            Err(error) => {
                self.refused_node = Some(node.clone());
                self.edit(|s| {
                    s.append_workbench("workbench", Severity::Error, format!("Error: {error}"));
                    s.selection = GraphSelection::Node(node);
                });
            }
        }
    }
    fn poll(&mut self) -> client::Result<()> {
        if let Some(active) = &mut self.active {
            let update = active.operation.poll()?;
            let finished = update.finished;
            let exit = update.exit_code;
            let stop_requested = update.stop_requested;
            {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                // Mutable state access publishes a revision. Quiet owned polls
                // must leave the presentation unchanged until output or status changes.
                // Program output goes to Program; a build's or an install's
                // to Workbench under its kind (#153).
                for (source, text) in [
                    (OutputSource::Stdout, &update.stdout),
                    (OutputSource::Stderr, &update.stderr),
                ] {
                    if text.is_empty() {
                        continue;
                    }
                    if active.kind == "run" || active.kind == LAUNCH_KIND {
                        s.append_program(source, text);
                    } else {
                        let severity = match source {
                            OutputSource::Stdout => Severity::Info,
                            _ => Severity::Warn,
                        };
                        s.append_workbench(active.kind, severity, text.as_str());
                    }
                }
                // The phase is applied before Finished, so an unresolved run
                // settles on Failed and the table keeps it there.
                if let Some(phase) = update.stop_phase
                    && active.phase != Some(phase)
                {
                    active.phase = Some(phase);
                    let _ = s.apply_owned(match phase {
                        protocol::StopPhase::Terminate => {
                            OwnedInput::Escalated(StopPhase::Terminate)
                        }
                        protocol::StopPhase::Kill => OwnedInput::Escalated(StopPhase::Kill),
                        protocol::StopPhase::Unresolved => OwnedInput::Unresolved,
                    });
                    if phase == protocol::StopPhase::Unresolved {
                        s.append_workbench("run", Severity::Error, UNRESOLVED_AFTER_KILL);
                        s.diagnostic = Some(UNRESOLVED_AFTER_KILL.into());
                    }
                }
                // The program's own process reports each node it creates (#162).
                if active.kind == "run" {
                    let reported: Vec<String> = fs::read_to_string(
                        active
                            .operation
                            .evidence_dir()
                            .join(rosm_workspace::PROGRAM_NODES_FILE),
                    )
                    .unwrap_or_default()
                    .lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                    .collect();
                    if reported != s.program_nodes {
                        s.program_nodes = reported;
                    }
                }
                if !finished {
                    // Observed keeps every state but Starting unchanged, so a
                    // quiet poll writes nothing.
                    let _ = s.apply_owned(OwnedInput::Observed);
                }
            }
            // An install ends with the native library step (#60): the run
            // stays Installing until the step ends, and its result is logged.
            let warming = finished
                && active.kind == INSTALL_KIND
                && exit == Some(0)
                && !stop_requested
                && !active.warmed;
            if warming {
                let logs = active.operation.evidence_dir().join("warm-up");
                let cancel = active.cancel.clone();
                let startup = &self.startup;
                let handle = active.warm_up.get_or_insert_with(|| {
                    self.state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .append_workbench(INSTALL_KIND, Severity::Info, warmup::LABEL);
                    install_warm_up(startup, logs, cancel)
                });
                if handle.is_finished() {
                    let result = active
                        .warm_up
                        .take()
                        .map(|handle| handle.join())
                        .and_then(Result::ok)
                        .unwrap_or_else(|| {
                            Err(
                                "Loading native libraries failed: the step ended without a result"
                                    .into(),
                            )
                        });
                    active.warmed = true;
                    let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    match result {
                        Ok(summary) => {
                            s.append_workbench(INSTALL_KIND, Severity::Info, summary.as_str())
                        }
                        Err(error) => {
                            s.append_workbench(INSTALL_KIND, Severity::Error, error.as_str())
                        }
                    }
                }
            }
            if finished && (!warming || active.warmed) {
                let mut active = self.active.take().unwrap();
                let mut result = Ok(());
                if active.kind == "build" && exit == Some(0) {
                    match self
                        .prepared
                        .as_ref()
                        .ok_or("Prepared workspace lost")?
                        .finish_build(&mut active.operation)
                    {
                        Ok(built) => {
                            if let Some(workspace) = &self.workspace {
                                link_install(
                                    &workspace.root,
                                    &built.build_evidence.join("install"),
                                )
                                .map_err(|e| format!("Linking .rosm/install failed: {e}"))?;
                            }
                            self.built = Some(built);
                        }
                        Err(error) => result = Err(error),
                    }
                }
                let mut record = json!({"id":active.id,"started_at_unix_ns":history_started_at(&client::read_json(&active.operation.evidence_dir().join("workbench-run.json")).unwrap_or(json!({}))).or_else(|| history_started_at(&json!({"id":active.id}))),"finished_at_unix_ns":SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64),"kind":active.kind,"status":run_record::finished_status(stop_requested, exit),"evidence":active.operation.evidence_dir(),"identity":active.operation.identity(),"command":client::read_json(&active.operation.evidence_dir().join("command.json")).ok(),"context_record":active.operation.evidence_dir().join("operation.json"),"stdout":active.operation.evidence_dir().join("stdout.log"),"stderr":active.operation.evidence_dir().join("stderr.log"),"historical":true});
                if let Some(manifest) = &active.manifest {
                    record["manifest"] = json!(manifest);
                }
                fs::write(
                    active.operation.evidence_dir().join("workbench-run.json"),
                    serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                let folder = active.operation.evidence_dir().to_owned();
                run_record::annotate(&mut record, &folder);
                self.edit(|s| {
                    // Publish availability only once the resolved next command is ready.
                    s.build_ready = false;
                    s.build_loaded = self.built.is_some();
                    s.live_build_record = None;
                    s.live_run = None;
                    let launch = s.launch_nodes.drain(..).filter_map(|(_, node)| node);
                    let mut ended: Vec<String> = launch.collect();
                    ended.append(&mut s.program_nodes);
                    s.ended_run_nodes = ended;
                    s.runs.insert(0, record);
                    s.runs.truncate(LISTED_RECORDS);
                });
                // The record is historical from here, so it is compressed once,
                // off this thread (#80).
                self.compress_later(vec![folder]);
                // The coordinator learns that the program beside its world
                // ended, then runs a reset that waited for that end (#193);
                // without one, an observe brings back the programs-stopped
                // fact that enables Start program again (spec #181 story 21).
                if active.kind == "run"
                    && let Some(simulation) = &mut self.simulation
                {
                    let _ = simulation.program_stopped();
                    if std::mem::take(&mut self.pending_reset) {
                        // A reset the coordinator cannot take fails the
                        // world; Finished must still follow, so the owned
                        // run never stays stopping.
                        if let Err(error) =
                            simulation.request("reset", json!({"confirm_external":true}))
                        {
                            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                            world_failure(&mut s, Some("reset"), &error);
                        }
                    } else {
                        // Best effort, as the notice: the fact also returns
                        // on the next completion, and Finished must follow.
                        let _ = simulation.request("observe", json!({}));
                    }
                }
                self.owned(OwnedInput::Finished {
                    kind: active.kind.into(),
                    exit,
                    stop_requested,
                })?;
                result?;
                if active.kind == "build" && self.built.is_some() {
                    self.refresh_entry_points()?;
                }
                self.refresh_previews()?;
                // After a successful install the workspace is prepared by
                // itself when nothing was prepared yet, as after a first
                // install (#141). An install that rewrote the lock changed
                // the context ID: the workspace is prepared on the new lock
                // and the graph is connected again on purpose (#121). The
                // banner goes last, since a refreshed preview clears the
                // diagnostic.
                if active.kind == INSTALL_KIND && exit == Some(0) {
                    match &self.prepared {
                        None => self.prepare()?,
                        Some(prepared) if prepared.lock_changed() => {
                            self.prepare()?;
                            self.disconnect(RUNTIME_CHANGED);
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        self.poll_console()?;
        if let Some(observer) = &mut self.observer {
            for (envelope, operation) in observer.poll()? {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                // Every observer envelope carries its latest /clock stamp;
                // it ticks the launch bar while the world runs (#222).
                if let Some(simulation_ns) = envelope.stamp.simulation_ns
                    && state.context.as_ref() == Some(&envelope.stamp.identity)
                {
                    state.observe_clock(simulation_ns, envelope.stamp.observed_ns);
                }
                if let Some(lifecycle_operation) = operation
                    .as_deref()
                    .and_then(LifecycleOperation::from_request)
                {
                    let request_id = match &envelope.event {
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => request_id,
                        _ => continue,
                    };
                    // Only the request in flight for the selected node lands.
                    // An older request or a deselected node is discarded (#81).
                    let Some(inflight) = self
                        .lifecycle_inflight
                        .take_if(|inflight| inflight.id == *request_id)
                    else {
                        continue;
                    };
                    let current = observer.live
                        && state.context.as_ref() == Some(&envelope.stamp.identity)
                        && inflight.operation == lifecycle_operation
                        && state.lifecycle.is_selected(&inflight.node);
                    if !current {
                        continue;
                    }
                    let observed_ns = envelope.stamp.observed_ns;
                    let Some(completion) =
                        lifecycle_completion(&inflight, envelope.event, observed_ns)
                    else {
                        continue;
                    };
                    match state.apply_lifecycle(LifecycleInput::Completed(completion)) {
                        Ok(Some(follow_up)) => {
                            // The table asked for the read-back or the
                            // transitions of the same node.
                            match send_lifecycle(observer, &inflight.node, follow_up, json!({})) {
                                Ok(next) => self.lifecycle_inflight = Some(next),
                                Err(reason) => {
                                    let _ = state.apply_lifecycle(LifecycleInput::Completed(
                                        LifecycleCompletion::Failed { reason },
                                    ));
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(error) => state.append_workbench(
                            "workbench",
                            Severity::Error,
                            format!("Error: {error}"),
                        ),
                    }
                    continue;
                }
                if let Some(parameter_operation) = operation
                    .as_deref()
                    .and_then(ParameterOperation::from_request)
                {
                    let request_id = match &envelope.event {
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => request_id,
                        _ => continue,
                    };
                    // Only the request in flight for the selected node lands.
                    // An older request or a deselected node is discarded (#79).
                    let Some(inflight) = self
                        .parameter_inflight
                        .take_if(|inflight| inflight.id == *request_id)
                    else {
                        continue;
                    };
                    let current = observer.live
                        && state.context.as_ref() == Some(&envelope.stamp.identity)
                        && inflight.operation == parameter_operation
                        && state.parameters.is_selected(&inflight.node);
                    if !current {
                        continue;
                    }
                    let observed_ns = envelope.stamp.observed_ns;
                    if let Some(completion) =
                        parameter_completion(&inflight, envelope.event, observed_ns)
                        && let Err(error) =
                            state.apply_parameters(ParameterInput::Completed(completion))
                    {
                        state.append_workbench(
                            "workbench",
                            Severity::Error,
                            format!("Error: {error}"),
                        );
                    }
                    continue;
                }
                if operation.as_deref() == Some("release") {
                    if let Event::Completed {
                        outcome: Outcome::Failure,
                        detail,
                        ..
                    } = envelope.event
                    {
                        state.diagnostic = Some(format!("Image preview release failed: {detail}"));
                    }
                    continue;
                }
                if operation.as_deref() == Some("sample") {
                    let request_id = match &envelope.event {
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => request_id,
                        _ => continue,
                    };
                    // Every frame's lease goes back once the window holds its
                    // copy, whether or not the frame is still wanted (#227).
                    let mut picture = None;
                    if let Event::Completed { detail, .. } = &envelope.event
                        && detail["image"].is_object()
                    {
                        let ring = self.preview_ring.as_ref().ok_or("no preview ring")?;
                        picture = Some(preview_image(ring, detail));
                        // Both peers have mapped it now; unlinking again is harmless.
                        ring.unlink();
                        let lease = &detail["image"];
                        observer.request(
                            "release",
                            json!({"index":lease["index"],"lease":lease["lease"]}),
                        )?;
                    }
                    let Some((id, name, kind)) = &self.sample_inflight else {
                        continue;
                    };
                    if id != request_id {
                        continue;
                    }
                    let current = observer.live
                        && state.context.as_ref() == Some(&envelope.stamp.identity)
                        && self.requested_sample.as_ref() == Some(&(name.clone(), kind.clone()));
                    if current {
                        match envelope.event {
                            Event::Completed {
                                outcome: Outcome::Success,
                                detail,
                                ..
                            } if detail["topic"] == *name && detail["type"] == *kind => {
                                // A live preview is sampled again, so the
                                // selected topic's rate keeps updating; a
                                // retained snapshot is taken once (#157).
                                let live = detail["preview_qos"]["durability"] != "transient_local";
                                match picture {
                                    Some(Ok(image)) => state.preview_image = image.map(Arc::new),
                                    Some(Err(error)) => {
                                        state.preview_image = None;
                                        state.diagnostic = Some(format!("Image preview: {error}"))
                                    }
                                    None => {}
                                }
                                state.sample = Some(detail);
                                if live {
                                    self.sample_inflight = None;
                                    continue;
                                }
                            }
                            // No message before the observer's deadline is a
                            // wait: keep the selection so the next poll asks
                            // again and the waiting line stays true (#138).
                            Event::Completed {
                                outcome: Outcome::Failure,
                                detail,
                                ..
                            } if detail["diagnostic"]
                                .as_str()
                                .is_some_and(|d| d.starts_with("missing_producer_or_sample")) =>
                            {
                                self.sample_inflight = None;
                                continue;
                            }
                            Event::Completed {
                                outcome, detail, ..
                            } => {
                                state.diagnostic = Some(format!(
                                    "Sample {name} ({kind}): {}: {detail}",
                                    outcome_word(&outcome)
                                ))
                            }
                            Event::Rejected { reason, .. } => {
                                state.diagnostic = Some(format!("Sample {name} ({kind}): {reason}"))
                            }
                            _ => {}
                        }
                        self.requested_sample = None;
                    }
                    self.sample_inflight = None;
                    continue;
                }
                match envelope.event {
                    Event::Ready { hello } if observer.live => {
                        state.connect(hello.identity);
                        observer.request("graph", graph_arguments(&state))?;
                    }
                    Event::Completed {
                        outcome: Outcome::Success,
                        detail,
                        ..
                    } if observer.live && operation.as_deref() == Some("graph") => {
                        // The 2 s refresh repeats an unchanged graph; reading it
                        // through Deref publishes no revision (#162).
                        if state.graph.as_ref() != Some(&detail) {
                            state.observe(&envelope.stamp.identity, detail);
                        }
                    }
                    Event::Completed {
                        outcome, detail, ..
                    } => {
                        state.diagnostic =
                            Some(format!("Observation {}: {detail}", outcome_word(&outcome)))
                    }
                    Event::Log(log) if observer.live => state.append_rosout(&log),
                    Event::SceneFeed { feed } if observer.live => state.apply_scene_feed(feed),
                    Event::Invalidated { reason, .. } | Event::Stopped { reason, .. } => {
                        state.disconnect(reason);
                        self.requested_sample = None;
                        self.sample_inflight = None;
                        self.parameter_inflight = None;
                        self.lifecycle_inflight = None;
                    }
                    _ => {}
                }
            }
            if observer.exited()? {
                self.observer = None;
                self.preview_ring = None;
                self.requested_sample = None;
                self.sample_inflight = None;
                self.parameter_inflight = None;
                self.lifecycle_inflight = None;
                self.edit(|s| s.disconnect("Observer exited; reconnect to obtain live data"));
            }
        }
        self.request_latest_sample()?;
        self.select_default_node();
        let mut connection = None;
        let mut recorded = None;
        let mut invalidated = false;
        let mut finished_simulation = false;
        if let Some(simulation) = &mut self.simulation {
            for (envelope, operation) in simulation.poll()? {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                match envelope.event {
                    Event::Ready { .. } if simulation.live => {
                        simulation.request("observe", json!({}))?;
                        s.append_workbench("simulation", Severity::Info, "Simulation connected");
                    }
                    // The coordinator's native library step (#60): its start and
                    // end move the world, each load and the summary go to the log.
                    Event::Diagnostic { reason } => {
                        use rosm_runtime::warmup::{DONE, STAGE};
                        if reason == STAGE {
                            s.apply_world(WorldInput::Loading);
                        } else if reason == DONE {
                            s.apply_world(WorldInput::Loaded);
                        } else if let Some(label) = reason.strip_prefix(&format!("{STAGE}: ")) {
                            s.append_workbench(
                                "simulation",
                                Severity::Info,
                                format!("Loading native libraries: {label}"),
                            );
                        } else if reason.starts_with("Native libraries loaded") {
                            s.append_workbench("simulation", Severity::Info, reason.as_str());
                        }
                    }
                    Event::Completed {
                        outcome: Outcome::Success,
                        detail,
                        ..
                    } if !simulation.is_stopping() && operation.is_some() => {
                        let identity: rosm_runtime::protocol::Identity =
                            serde_json::from_value(detail["identity"].clone())
                                .map_err(|e| e.to_string())?;
                        if envelope.stamp.identity != identity {
                            continue;
                        }
                        let world_operation =
                            operation.as_deref().and_then(WorldOperation::from_name);
                        let paused = detail["world"]["state"] == "paused";
                        if world_operation == Some(WorldOperation::Reset) {
                            // Identity stays a backend comparison: the same context and
                            // run must answer. The table judges the observed world.
                            let (same_run, generation_advanced) = simulation
                                .identity
                                .as_ref()
                                .zip(identity.run.as_ref())
                                .and_then(|(previous, new)| {
                                    let old = previous.run.as_ref()?;
                                    let same_run = previous.context_id == identity.context_id
                                        && previous.context_generation
                                            == identity.context_generation
                                        && old.id == new.id;
                                    Some((
                                        same_run,
                                        old.generation.checked_add(1) == Some(new.generation),
                                    ))
                                })
                                .unwrap_or((false, false));
                            if !same_run {
                                continue;
                            }
                            let next = s.apply_world(WorldInput::Completed {
                                operation: WorldOperation::Reset,
                                paused,
                                time_zero: detail["world"]["simulation_ns"] == 0,
                                generation_advanced,
                            });
                            if let World::Failed { reason, .. } = &next {
                                s.diagnostic = Some(reason.clone());
                                s.append_workbench("simulation", Severity::Error, next.display());
                                continue;
                            }
                            simulation.identity = Some(identity);
                            simulation.live = true;
                        } else {
                            if !simulation.live || simulation.identity.as_ref() != Some(&identity) {
                                continue;
                            }
                            s.apply_world(match world_operation {
                                Some(operation) => WorldInput::Completed {
                                    operation,
                                    paused,
                                    time_zero: false,
                                    generation_advanced: false,
                                },
                                None => WorldInput::Observed { paused },
                            });
                        }
                        // Resume world after Reset brings the bridge back as Start does (#220);
                        // after a failed start, a Resume completion retries the bridge too.
                        if matches!(
                            world_operation,
                            Some(WorldOperation::Start | WorldOperation::Resume)
                        ) {
                            self.bridge_permitted = true;
                        }
                        s.diagnostic = None;
                        if let Some(next) = detail.get("scene_connection") {
                            connection = Some(next.clone());
                        }
                        recorded = Some(detail.clone());
                        s.scene = Some(detail);
                    }
                    Event::Completed {
                        outcome: Outcome::Success,
                        ..
                    } => {}
                    Event::Completed {
                        outcome, detail, ..
                    } => {
                        // A coordinator failure is `{"cause", "identity"}`:
                        // the banner reads the cause, not the JSON.
                        let detail = detail["cause"]
                            .as_str()
                            .map_or_else(|| detail.to_string(), str::to_owned);
                        let reason = format!("{}: {detail}", outcome_word(&outcome));
                        if !world_failure(&mut s, operation.as_deref(), &reason) {
                            s.diagnostic = Some(format!("Simulation {reason}"));
                        }
                    }
                    Event::Rejected { reason, .. } => {
                        if !world_failure(&mut s, operation.as_deref(), &reason) {
                            s.diagnostic = Some(reason);
                        }
                    }
                    Event::Invalidated { reason, .. } => {
                        invalidated = true;
                        connection = None;
                        recorded = None;
                        self.observer = None;
                        self.preview_ring = None;
                        self.requested_sample = None;
                        self.sample_inflight = None;
                        self.parameter_inflight = None;
                        self.lifecycle_inflight = None;
                        self.simulation_selection = None;
                        self.scene = None;
                        if let Some(run) = backend_run(&self.simulation_evidence) {
                            s.note_backend_exit(&run, None, unix_now());
                        }
                        s.disconnect("Simulation generation invalidated");
                        s.invalidate_scene();
                        s.scene = None;
                        s.apply_world(WorldInput::Invalidated);
                        s.diagnostic = Some(reason);
                    }
                    Event::Stopped { reason, successful } => {
                        invalidated = true;
                        connection = None;
                        recorded = None;
                        self.observer = None;
                        self.preview_ring = None;
                        self.requested_sample = None;
                        self.sample_inflight = None;
                        self.parameter_inflight = None;
                        self.lifecycle_inflight = None;
                        self.simulation_selection = None;
                        self.scene = None;
                        s.scene = None;
                        if let Some(run) = backend_run(&self.simulation_evidence) {
                            s.note_backend_exit(&run, None, unix_now());
                        }
                        s.disconnect("Simulation stopped");
                        s.invalidate_scene();
                        s.apply_world(WorldInput::Stopped);
                        // A requested stop is not an error (#269).
                        if successful {
                            s.append_workbench("simulation", Severity::Info, reason.as_str());
                        } else {
                            s.append_workbench("simulation", Severity::Error, reason.as_str());
                            s.diagnostic = Some(reason);
                        }
                    }
                    _ => {}
                }
            }
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.control_timings != simulation.timings {
                state.control_timings = simulation.timings.clone();
            }
            drop(state);
            if simulation.exited()? {
                let code = simulation.exit_code();
                // A coordinator that ends before Ready says why only on its
                // stderr, such as a domain another simulation holds (#303).
                let refusal = simulation
                    .identity
                    .is_none()
                    .then(|| {
                        let dir = self.simulation_evidence.as_ref()?;
                        let text = fs::read_to_string(dir.join("coordinator.stderr.log")).ok()?;
                        text.lines()
                            .rev()
                            .find(|line| !line.trim().is_empty())
                            .map(str::to_owned)
                    })
                    .flatten();
                invalidated = true;
                connection = None;
                recorded = None;
                self.simulation = None;
                self.simulation_selection = None;
                self.pending_reset = false;
                self.observer = None;
                self.preview_ring = None;
                self.requested_sample = None;
                self.sample_inflight = None;
                self.parameter_inflight = None;
                self.lifecycle_inflight = None;
                self.scene = None;
                {
                    let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(run) = backend_run(&self.simulation_evidence) {
                        s.note_backend_exit(&run, code, unix_now());
                    }
                    s.invalidate_scene();
                    s.scene = None;
                    match refusal {
                        Some(cause) => {
                            s.append_workbench("simulation", Severity::Error, cause.as_str());
                            s.disconnect(format!("Simulation context stopped: {cause}"));
                        }
                        None => s.disconnect("Simulation context stopped"),
                    }
                    s.apply_world(WorldInput::Stopped);
                }
                finished_simulation = true;
            }
        }
        self.forward_simulation_stderr();
        if invalidated {
            self.bridge_permitted = false;
            self.stop_bridge()?;
        }
        if finished_simulation {
            self.record_simulation(None, true)?;
        }
        if let Some(detail) = recorded {
            self.record_simulation(Some(detail), false)?;
        }
        if self.simulation.is_some()
            && let Some(connection) = connection
        {
            self.connect_bridge(&connection)?;
            self.connect_scene(connection)?;
        }
        self.refresh_bridge();
        self.refresh_graph();
        if self.reported.elapsed() > Duration::from_secs(5) {
            self.save_measurements()?;
            self.reported = std::time::Instant::now();
        }
        Ok(())
    }
    /// While the observer is live, the graph is requested every 2 seconds in
    /// any view, so the sidebar lists nodes that discovery reports after the
    /// first snapshot and a run's nodes appear by themselves (#110, #162).
    fn refresh_graph(&mut self) {
        if self.graph_refreshed.elapsed() < Duration::from_secs(2) {
            return;
        }
        if let Some(observer) = self.observer.as_mut().filter(|observer| observer.live) {
            let arguments = graph_arguments(&self.state.lock().unwrap_or_else(|e| e.into_inner()));
            // A refused request (a full queue) waits for the next tick.
            let _ = observer.request("graph", arguments);
            self.graph_refreshed = std::time::Instant::now();
        }
    }
    fn refresh_bridge(&self) {
        if let Some(bridge) = &self.bridge {
            let status = bridge.status();
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            // Not the published diagnostic: each later operation clears that (#258).
            state.apply_bridge(status);
        }
    }
    /// Forward the simulator backend's new stderr lines, and each helper's
    /// new log lines under its label (#201), to the Simulation tab (#155).
    /// The capture files are only read; the last line waits for its newline
    /// while the coordinator lives.
    fn forward_simulation_stderr(&mut self) {
        let Some(dir) = self.simulation_evidence.clone() else {
            return;
        };
        let coordinator = dir.join("coordinator");
        let mut files = vec![(
            coordinator.join("harmonic/worker.stderr"),
            "backend".to_owned(),
        )];
        for entry in fs::read_dir(coordinator.join("processes"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let label = entry.file_name().to_string_lossy().into_owned();
            for name in ["stdout.log", "stderr.log"] {
                files.push((entry.path().join(name), label.clone()));
            }
        }
        let run = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let generation = self
            .simulation
            .as_ref()
            .and_then(|simulation| simulation.identity.as_ref()?.run.as_ref())
            .map(|run| run.generation);
        for (path, node) in files {
            if let Some(text) = self.new_simulation_text(&path) {
                self.edit(|s| s.append_simulation_from(&run, generation, &node, &text));
            }
        }
    }
    fn new_simulation_text(&mut self, path: &Path) -> Option<String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = fs::File::open(path).ok()?;
        let (offset, pending) = self.simulation_stderr.entry(path.to_owned()).or_default();
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(*offset)).is_err() || file.read_to_end(&mut bytes).is_err() {
            return None;
        }
        *offset += bytes.len() as u64;
        pending.extend(bytes);
        let end = if self.simulation.is_none() {
            pending.len()
        } else {
            pending
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |i| i + 1)
        };
        if end == 0 {
            return None;
        }
        let text = String::from_utf8_lossy(&pending[..end]).into_owned();
        pending.drain(..end);
        Some(text)
    }
    fn stop_bridge(&mut self) -> client::Result<()> {
        let Some(bridge) = &mut self.bridge else {
            return Ok(());
        };
        let result = bridge.stop().map_err(|e| e.to_string());
        let mut status = bridge.status();
        if let Err(error) = &result {
            status.error = Some(format!("Cleanup unconfirmed: {error}"));
            status.state = "faulted".into();
        }
        self.edit(|s| s.bridge = Some(status));
        // A failed stop is not retried: its done channel is spent and the
        // cleanup authority keeps ownership, so the next open starts a new
        // bridge instead of failing on this one (#269).
        self.bridge = None;
        result
    }
    fn connect_bridge(&mut self, connection: &serde_json::Value) -> client::Result<()> {
        if !self.bridge_permitted || self.bridge.is_some() {
            return Ok(());
        }
        let (Some(native), Some(mappings)) = (
            self.startup.bridge_native.clone(),
            self.bridge_mappings.clone(),
        ) else {
            return Ok(());
        };
        // A failed attempt remains visible until the next Start or Resume completion re-permits (#220).
        self.bridge_permitted = false;
        let identity: rosm_runtime::protocol::Identity =
            serde_json::from_value(connection["identity"].clone()).map_err(|e| e.to_string())?;
        let evidence = self.directory("bridge")?;
        self.edit(|s| s.bridge_evidence = Some(evidence.display().to_string()));
        let start = || -> client::Result<rosm_bridge::BridgeSession> {
            let mut selection: Selection =
                serde_json::from_value(connection["ros_selection"].clone())
                    .map_err(|e| e.to_string())?;
            selection.run = identity.run.clone();
            let config = rosm_bridge::BridgeConfig {
                supervisor: self.supervisor(),
                repository: rosm_runtime::assets::RuntimeAssets::resolve(
                    self.startup.repository.as_deref(),
                )
                .map_err(|e| e.to_string())?
                .root()
                .to_owned(),
                ros_selection: selection,
                harmonic_prefix: PathBuf::from(
                    connection["harmonic_prefix"]
                        .as_str()
                        .ok_or("Missing harmonic_prefix")?,
                ),
                native,
                evidence,
                identity: identity.clone(),
                partition: connection["partition"]
                    .as_str()
                    .ok_or("Missing partition")?
                    .into(),
                world: connection["world"].as_str().ok_or("Missing world")?.into(),
                mappings,
            };
            rosm_bridge::BridgeSession::start(config).map_err(|e| e.to_string())
        };
        match start() {
            Ok(bridge) => self.bridge = Some(bridge),
            Err(error) => {
                // The bridge banner and the Workbench log line come from this status (#258).
                self.edit(|s| {
                    s.apply_bridge(rosm_bridge::BridgeStatus {
                        state: "faulted".into(),
                        error: Some(error),
                        fault_mapping: None,
                        identity,
                        ros: serde_json::Value::Null,
                        harmonic: serde_json::Value::Null,
                    })
                });
            }
        }
        self.refresh_bridge();
        Ok(())
    }
    fn save_measurements(&self) -> client::Result<()> {
        if let Some(path) = &self.simulation_evidence
            && path.is_dir()
        {
            let (presentation, control, input_feedback) = {
                let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                (
                    s.presentation.clone(),
                    s.control_timings.clone(),
                    s.input_feedback.clone(),
                )
            };
            let value = json!({"presentation":presentation,"control":control,"input_feedback":input_feedback,"qualification":"bounded engineering hooks; no GPU completion, quiet-host or release performance claim"});
            fs::write(
                path.join("presentation.json"),
                serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    /// The runtime selection the observer observes: the simulation's, else the workspace's.
    fn observation_selection(&self) -> Option<Selection> {
        self.simulation_selection.clone().or_else(|| {
            self.built
                .as_ref()
                .map(|b| b.selection().clone())
                .or_else(|| self.prepared.as_ref().map(|p| p.selection().clone()))
        })
    }
    /// Start an observer on the current observation selection, replacing
    /// the running one, without changing the view.
    fn start_observer(&mut self) -> client::Result<()> {
        let selection = self
            .observation_selection()
            .ok_or("Select and prepare the native runtime first")?;
        // The old observer goes first, so a failed spawn leaves none.
        self.disconnect("Connecting native observer…");
        let dir = self.directory("observer")?;
        let path = dir.with_extension("selection.json");
        fs::write(
            &path,
            serde_json::to_vec_pretty(&selection).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        self.observer = Some(Client::spawn_with_repository(
            &self.supervisor(),
            "ros-context",
            &path,
            &[],
            &dir,
            self.startup.repository.as_deref(),
        )?);
        self.edit(|s| s.observation_selection = Some(json!(selection)));
        Ok(())
    }
    /// Keep the observer when the observation selection is unchanged, start
    /// one when it changed, and disconnect with `diagnostic` when nothing is
    /// prepared to observe (#137, #148).
    fn follow_selection(&mut self, diagnostic: &str) -> client::Result<()> {
        if self.observation_selection().is_none() {
            self.disconnect(diagnostic);
            return Ok(());
        }
        self.observe_unless_current().map(drop)
    }
    /// Starts an observer only when none exists or the selection changed,
    /// and says whether it started one (#110).
    fn observe_unless_current(&mut self) -> client::Result<bool> {
        let observed = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .observation_selection
            .clone();
        let selection = self.observation_selection().map(|s| json!(s));
        if self.observer.is_some() && selection.is_some() && observed == selection {
            return Ok(false);
        }
        self.start_observer()?;
        Ok(true)
    }
    /// A camera command to the live scene. Without a scene it is dropped.
    /// When the scene thread has invalidated its identity (its worker is
    /// gone), the handle is dropped with one Workbench line, so a click into
    /// the empty Scene view never logs a closed channel per click (#182).
    /// Whether a pane shows Scene: the first pane or the split (#351).
    fn scene_shown(&self) -> bool {
        self.split == Some(View::Scene)
            || self.state.lock().unwrap_or_else(|e| e.into_inner()).view == View::Scene
    }
    fn camera(&mut self, command: rosm_scene::CameraCommand) -> client::Result<()> {
        let Some(scene) = &self.scene else {
            return Ok(());
        };
        let live = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scene_identity
            .is_some();
        if live {
            // Input faster than the worker reads it is merged (#259).
            scene.command(command);
            return Ok(());
        }
        self.scene = None;
        self.edit(|s| s.append_workbench("scene", Severity::Warn, SCENE_COMMANDS_DROPPED));
        Ok(())
    }
    fn connect_scene(&mut self, connection: serde_json::Value) -> client::Result<()> {
        let identity: rosm_runtime::protocol::Identity =
            serde_json::from_value(connection["identity"].clone()).map_err(|e| e.to_string())?;
        if self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scene_identity
            .as_ref()
            == Some(&identity)
        {
            return Ok(());
        }
        if let Some(selected) = connection.get("ros_selection") {
            let selection: Selection =
                serde_json::from_value(selected.clone()).map_err(|e| e.to_string())?;
            self.simulation_selection = Some(selection);
            let view = self.state.lock().unwrap_or_else(|e| e.into_inner()).view;
            if self.observe_unless_current()? {
                self.edit(|s| s.view = view);
            }
        }
        let Some(native) = self.startup.scene_native.clone() else {
            self.edit(|s| {
                s.diagnostic = Some(
                    "Select scene_native in startup configuration to display this world".into(),
                )
            });
            return Ok(());
        };
        let path = |field: &str| {
            connection[field]
                .as_str()
                .map(PathBuf::from)
                .ok_or_else(|| format!("Missing scene {field}"))
        };
        let evidence = self.directory("scene")?;
        let config = rosm_scene::SceneConfig {
            supervisor: self.supervisor(),
            harmonic_prefix: path("harmonic_prefix")?,
            native,
            repository: rosm_runtime::assets::RuntimeAssets::resolve(
                self.startup.repository.as_deref(),
            )
            .map_err(|e| e.to_string())?
            .root()
            .to_owned(),
            evidence,
            identity: identity.clone(),
            partition: connection["partition"]
                .as_str()
                .ok_or("Missing partition")?
                .into(),
            world: connection["world"].as_str().ok_or("Missing world")?.into(),
            width: 800,
            height: 450,
            resource_paths: serde_json::from_value(connection["resource_paths"].clone())
                .map_err(|e| format!("Missing or malformed scene resource_paths: {e}"))?,
        };
        self.scene = None;
        self.edit(|s| s.begin_scene(identity));
        self.scene = Some(crate::scene::SceneHandle::start(config, self.state.clone()));
        if !self.scene_shown() {
            self.scene
                .as_ref()
                .unwrap()
                .command(rosm_scene::CameraCommand::Visible { visible: false });
        }
        Ok(())
    }
    fn record_simulation(
        &self,
        detail: Option<serde_json::Value>,
        finished: bool,
    ) -> client::Result<()> {
        self.save_measurements()?;
        let Some(path) = &self.simulation_evidence else {
            return Ok(());
        };
        if !path.is_dir() {
            return Ok(());
        }
        let record_path = path.join("workbench-run.json");
        let previous = client::read_json(&record_path).unwrap_or(json!({}));
        if !finished && previous["historical"] == true {
            return Ok(());
        }
        let detail = detail.unwrap_or_else(|| previous["observations"].clone());
        let (bridge, bridge_evidence, scene_diagnostics) = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                s.bridge.clone(),
                s.bridge_evidence.clone(),
                // What the Scene view showed approximately or not at all
                // (#183), kept past the scene's invalidation.
                s.scene_diagnostics.clone(),
            )
        };
        let mut record = json!({"bridge":bridge,"bridge_evidence":bridge_evidence,"scene_diagnostics":scene_diagnostics,"id":path.file_name().unwrap().to_string_lossy(),"started_at_unix_ns":history_started_at(&previous),"kind":"simulation","configuration":previous["configuration"],"status":if finished{"stopped"}else{"active"},"evidence":path,"identity":detail["identity"],"bags":{"current":if finished {serde_json::Value::Null}else{detail["recording"].clone()},"last_observed":detail["recording"],"previous":detail["history"],"observation_context":if finished{"historical; final recording state unconfirmed"}else{"live run; last observed recording state"}},"observations":detail,"historical":finished});
        fs::write(
            record_path,
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        run_record::annotate(&mut record, path);
        self.edit(|s| {
            s.runs.retain(|r| r["id"] != record["id"]);
            s.runs.insert(0, record);
            s.runs.truncate(LISTED_RECORDS);
        });
        if finished {
            self.compress_later(vec![path.clone()]);
        }
        Ok(())
    }
    /// Compress historical records on a background thread, one folder after
    /// another. A folder another thread is already working on is skipped. The
    /// thread writes the mark and the new size back to the record in the
    /// published state when it finishes a folder. A folder that disappears
    /// under the thread, because the user deleted it, reports nothing.
    fn compress_later(&self, folders: Vec<PathBuf>) {
        let folders: Vec<PathBuf> = {
            let mut busy = self.compressing.lock().unwrap_or_else(|e| e.into_inner());
            folders
                .into_iter()
                .filter(|folder| busy.insert(folder.clone()))
                .collect()
        };
        if folders.is_empty() {
            return;
        }
        let state = self.state.clone();
        let busy = self.compressing.clone();
        thread::spawn(move || {
            for folder in folders {
                let result = run_record::compress_record(&folder);
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                match result {
                    Ok(mark) => {
                        if let Some(run) = s
                            .runs
                            .iter_mut()
                            .find(|run| run_record::record_folder(run).as_deref() == Some(&folder))
                        {
                            run["compression"] = json!(mark);
                            run["size_bytes"] = match run_record::stored_size(&folder) {
                                Some(bytes) => json!(bytes),
                                None => serde_json::Value::Null,
                            };
                        }
                    }
                    Err(error) if folder.is_dir() => {
                        s.diagnostic = Some(format!(
                            "Compression of {}: {error}",
                            folder.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                    Err(_) => {}
                }
                busy.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&folder);
            }
        });
    }
    /// The live record of the console session, written to its folder as
    /// the owned run's is (#100).
    fn record_console(&self, status: &str) -> client::Result<()> {
        let console = self.console.as_ref().ok_or("No console session")?;
        let folder = console.operation.evidence_dir();
        let record = json!({"id":console.id,"started_at_unix_ns":history_started_at(&json!({"id":console.id})),"kind":CONSOLE_KIND,"status":status,"evidence":folder,"identity":console.operation.identity(),"output":folder.join(CONSOLE_LOG_FILE),"index":folder.join(CONSOLE_INDEX_FILE),"historical":false});
        fs::write(
            console.operation.evidence_dir().join("workbench-run.json"),
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    /// Drive the console session table from the launcher's evidence: the
    /// escalation phases while closing, the exit status when the shell or
    /// the chain ends. The finished record joins the history as a console
    /// record and is compressed once (#100).
    fn poll_console(&mut self) -> client::Result<()> {
        let Some(console) = &mut self.console else {
            return Ok(());
        };
        if let Some(failure) = console.record_output() {
            self.edit(|s| s.append_workbench("console", Severity::Error, failure));
        }
        let Some(console) = &mut self.console else {
            return Ok(());
        };
        let update = match console.operation.poll() {
            Ok(update) => update,
            Err(error) => {
                self.console = None;
                let _ = self
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .apply_console(ConsoleInput::ConnectionFailed);
                return Err(error);
            }
        };
        {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !update.stderr.is_empty() {
                s.append_workbench("console", Severity::Error, update.stderr);
            }
            if let Some(phase) = update.stop_phase
                && console.phase != Some(phase)
            {
                console.phase = Some(phase);
                let _ = s.apply_console(match phase {
                    protocol::StopPhase::Terminate => ConsoleInput::Escalated(StopPhase::Terminate),
                    protocol::StopPhase::Kill => ConsoleInput::Escalated(StopPhase::Kill),
                    protocol::StopPhase::Unresolved => ConsoleInput::Unresolved,
                });
                if phase == protocol::StopPhase::Unresolved {
                    s.append_workbench("run", Severity::Error, UNRESOLVED_AFTER_KILL);
                    s.diagnostic = Some(UNRESOLVED_AFTER_KILL.into());
                }
            }
            if !update.finished {
                let _ = s.apply_console(ConsoleInput::Observed);
            }
        }
        if !update.finished {
            return Ok(());
        }
        let mut console = self.console.take().unwrap();
        // The chain ended: what the reader sent so far closes the record.
        // The record holds the context and the exit, never the command.
        if let Some(failure) = console.record_output() {
            self.edit(|s| s.append_workbench("console", Severity::Error, failure));
        }
        if let Some(recorder) = console.recorder.take()
            && let Err(error) = recorder.finish()
        {
            self.edit(|s| {
                s.append_workbench(
                    "console",
                    Severity::Error,
                    console::console_message(console::RECORD_SYNC_FAILED, error),
                )
            });
        }
        let folder = console.operation.evidence_dir().to_owned();
        let mut record = json!({"id":console.id,"started_at_unix_ns":history_started_at(&client::read_json(&folder.join("workbench-run.json")).unwrap_or(json!({}))).or_else(|| history_started_at(&json!({"id":console.id}))),"kind":CONSOLE_KIND,"status":run_record::finished_status(update.stop_requested, update.exit_code),"evidence":folder,"identity":console.operation.identity(),"context_record":folder.join("operation.json"),"output":folder.join(CONSOLE_LOG_FILE),"index":folder.join(CONSOLE_INDEX_FILE),"historical":true});
        fs::write(
            folder.join("workbench-run.json"),
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        run_record::annotate(&mut record, &folder);
        {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.runs.insert(0, record);
            s.runs.truncate(LISTED_RECORDS);
            let _ = s.apply_console(ConsoleInput::Exited {
                exit: update.exit_code,
            });
        }
        self.compress_later(vec![folder]);
        Ok(())
    }
    fn record_active(&self, status: &str) -> client::Result<()> {
        let active = self.active.as_ref().ok_or("No active operation")?;
        // The start, not the id's time: the folder is named when the command is prepared (#249).
        let record = json!({"id":active.id,"started_at_unix_ns":unix_now(),"kind":active.kind,"status":status,"evidence":active.operation.evidence_dir(),"identity":active.operation.identity(),"historical":false});
        let path = active.operation.evidence_dir().join("workbench-run.json");
        fs::write(
            path,
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    /// The ids of the live records: the active owned operation and the
    /// active simulation. A live record is never deleted, never read back as
    /// historical and never compressed (#80, ADR 0003).
    fn live_record_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        if let Some(active) = &self.active {
            ids.push(active.id.clone());
        }
        if let Some(console) = &self.console {
            ids.push(console.id.clone());
        }
        if self.simulation.is_some()
            && let Some(name) = self
                .simulation_evidence
                .as_ref()
                .and_then(|path| path.file_name())
        {
            ids.push(name.to_string_lossy().into_owned());
        }
        ids
    }
    /// Reload the history from the runs directory. A live record is skipped:
    /// its row, when it has one, is kept as published. The run still writes
    /// to that folder, so it is never marked historical and never compressed
    /// here. A delete while a run is live reloads through this path (#80).
    fn load_history(&self) -> client::Result<()> {
        let root = self.runs_root().ok_or("workspace absent")?;
        let live = self.live_record_ids();
        let is_live = |id: &str| live.iter().any(|known| known == id);
        let mut runs: Vec<serde_json::Value> = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .runs
            .iter()
            .filter(|run| run["id"].as_str().is_some_and(is_live))
            .cloned()
            .collect();
        let mut pending = Vec::new();
        if root.exists() {
            for entry in fs::read_dir(root).map_err(|e| e.to_string())?.take(1000) {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_name().to_str().is_some_and(is_live) {
                    continue;
                }
                let record = entry.path().join("workbench-run.json");
                if record.is_file()
                    && fs::metadata(&record).map_err(|e| e.to_string())?.len() <= 16384
                {
                    match client::read_json(&record) {
                        Ok(mut value) => {
                            value["historical"] = json!(true);
                            if let Some(bags) = value.get_mut("bags") {
                                if bags.get("last_observed").is_none() {
                                    bags["last_observed"] = bags["current"].clone();
                                }
                                bags["current"] = serde_json::Value::Null;
                                bags["observation_context"] =
                                    json!("historical; last observed, not current recording state");
                            }
                            if value["status"] == "starting"
                                || value["status"] == "building"
                                || value["status"] == "installing"
                                || value["status"] == "active"
                            {
                                value["status"] = json!("interrupted or outcome unknown");
                            }
                            // A record first seen historical without a complete
                            // mark is compressed once. A folder with nothing to
                            // rewrite takes its complete mark here, so no thread
                            // runs for it (#80).
                            let folder = entry.path();
                            if run_record::needs_compression(&folder) {
                                match run_record::candidates(&folder) {
                                    Ok(found) if found.is_empty() => {
                                        if let Err(error) = run_record::compress_record(&folder) {
                                            self.error(format!(
                                                "History {}: {error}",
                                                folder.display()
                                            ));
                                        }
                                    }
                                    Ok(_) => pending.push(folder.clone()),
                                    Err(error) => {
                                        self.error(format!("History {}: {error}", folder.display()))
                                    }
                                }
                            }
                            run_record::annotate(&mut value, &folder);
                            runs.push(value)
                        }
                        Err(error) => self.error(format!("History {}: {error}", record.display())),
                    }
                }
            }
        }
        runs.sort_by(|a, b| {
            history_started_at(b)
                .cmp(&history_started_at(a))
                .then_with(|| {
                    a["id"]
                        .as_str()
                        .unwrap_or_default()
                        .cmp(b["id"].as_str().unwrap_or_default())
                })
        });
        let older = runs.len().saturating_sub(LISTED_RECORDS);
        runs.truncate(LISTED_RECORDS);
        self.edit(|s| {
            s.runs = runs;
            s.older_records = older;
            s.delete_failure = None;
        });
        self.compress_later(pending);
        Ok(())
    }
}

/// The last 4 MiB of each log an earlier run's journal reads back (#153).
const JOURNAL_RECORD_BYTES: usize = 4 * 1024 * 1024;
/// The last 64 KiB of each log a preview may show.
const HISTORICAL_OUTPUT_BYTES: usize = 64 * 1024;
/// The note after the console log name in the historical preview.
pub const CONSOLE_PREVIEW_NOTE: &str = "escape sequences stripped";
/// The Workbench line at startup that names the worker scripts' repository (#274).
pub const WORKER_SCRIPTS_FROM: &str = "Worker scripts from";
/// The one Workbench line when a camera command meets a scene whose worker
/// is gone (#182); later commands are dropped without a line.
pub const SCENE_COMMANDS_DROPPED: &str = "Scene disconnected; camera commands are dropped";

/// A graph request's arguments: the topics drawn around the selection,
/// so the observer measures the rate of each (#170).
fn graph_arguments(state: &WorkbenchState) -> serde_json::Value {
    json!({"rates": state.drawn_topics(), "scene_feed": state.scene_feed_topics()})
}

/// The original output of a historical record: the tail of the standard
/// output and the standard error log, each read through the run record
/// reader. A missing log is reported in place, never shown as empty output.
/// A console record shows the tail of its raw output as text, with the
/// escape sequences stripped (#101).
fn historical_output(record: &serde_json::Value, folder: &Path) -> String {
    if record["kind"] == CONSOLE_KIND {
        return match run_record::read_tail(&folder.join(CONSOLE_LOG_FILE), HISTORICAL_OUTPUT_BYTES)
        {
            Ok(text) if text.is_empty() => format!("{CONSOLE_LOG_FILE}: empty"),
            Ok(text) => format!(
                "{CONSOLE_LOG_FILE} ({CONSOLE_PREVIEW_NOTE}):\n{}",
                console::strip_escapes(text.as_bytes())
            ),
            Err(error) => format!("{CONSOLE_LOG_FILE}: {error}"),
        };
    }
    // A launch record lists each process with its exit code first (#131);
    // a simulation record lists its helpers the same way (#201). A program
    // or launch record has the stdout and stderr log pair; a simulation
    // record has the world's worker log and each helper's pair under the
    // coordinator folder, and only the logs it has are read (#182).
    let pair = |folder: &Path| vec![folder.join("stdout.log"), folder.join("stderr.log")];
    let (processes, logs) = if record["kind"] == LAUNCH_KIND {
        (Some(folder.to_owned()), pair(folder))
    } else if record["kind"] == "simulation" {
        let coordinator = folder.join("coordinator");
        let mut logs = vec![coordinator.join("harmonic/worker.stderr")];
        for row in run_record::process_exits(&coordinator) {
            let name = row.split(", ").next().unwrap_or_default();
            logs.extend(pair(&coordinator.join("processes").join(name)));
        }
        logs.retain(|log| run_record::log_exists(log));
        (Some(coordinator), logs)
    } else {
        (None, pair(folder))
    };
    let exits: String = processes
        .map(|folder| {
            run_record::process_exits(&folder)
                .into_iter()
                .map(|row| row + "\n")
                .collect()
        })
        .unwrap_or_default();
    exits
        + &logs
            .iter()
            .map(|log| {
                let name = log.strip_prefix(folder).unwrap_or(log).display();
                match run_record::read_tail(log, HISTORICAL_OUTPUT_BYTES) {
                    Ok(text) if text.is_empty() => format!("{name}: empty"),
                    Ok(text) => format!("{name}:\n{text}"),
                    Err(error) => format!("{name}: {error}"),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.bridge_permitted = false;
        if let Err(error) = self.stop_bridge() {
            self.error(format!("Bridge owner cleanup unconfirmed: {error}"));
        }
        self.scene = None;
        self.observer = None;
        self.preview_ring = None;
        self.requested_sample = None;
        self.sample_inflight = None;
        self.parameter_inflight = None;
        self.lifecycle_inflight = None;
        self.simulation = None;
        self.active = None;
        self.console = None;
    }
}

/// The directory of the `rosm2` command line: the sibling of the window
/// binary when it is there, so the console shell has `rosm2` on its path.
fn command_line_directory() -> Option<PathBuf> {
    let directory = std::env::current_exe().ok()?.parent()?.to_owned();
    directory.join("rosm2").is_file().then_some(directory)
}

/// The table input for a parameter answer. A success names the node and the
/// service that answered; a success for another node is discarded.
fn parameter_completion(
    inflight: &ParameterInflight,
    event: Event,
    observed_ns: u64,
) -> Option<ParameterCompletion> {
    let fully_qualified = inflight.node.fully_qualified();
    let endpoint = |detail: &serde_json::Value| Endpoint {
        node: fully_qualified.clone(),
        service: detail["service"]
            .as_str()
            .unwrap_or("unknown service")
            .to_owned(),
        observed_ns,
    };
    let strings = |detail: &serde_json::Value, key: &str| -> String {
        detail[key].as_str().unwrap_or_default().to_owned()
    };
    Some(match event {
        Event::Completed {
            outcome: Outcome::Success,
            detail,
            ..
        } => {
            if detail["node"] != fully_qualified.as_str() {
                return None;
            }
            match inflight.operation {
                ParameterOperation::List => ParameterCompletion::Listed {
                    parameters: detail["parameters"]
                        .as_array()
                        .map(|rows| {
                            rows.iter()
                                .map(|row| (strings(row, "name"), strings(row, "type")))
                                .collect()
                        })
                        .unwrap_or_default(),
                    endpoint: endpoint(&detail),
                },
                ParameterOperation::Get => ParameterCompletion::Got {
                    values: detail["values"]
                        .as_array()
                        .map(|rows| {
                            rows.iter()
                                .map(|row| {
                                    (
                                        strings(row, "name"),
                                        value_text(
                                            &row["value"],
                                            row["omitted"].as_u64().unwrap_or(0),
                                        ),
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    read_at: strings(&detail, "read_at"),
                    endpoint: endpoint(&detail),
                },
                ParameterOperation::Set => {
                    let result = &detail["results"][0];
                    ParameterCompletion::Set {
                        name: strings(result, "name"),
                        accepted: result["successful"] == true,
                        reason: strings(result, "reason"),
                        endpoint: endpoint(&detail),
                    }
                }
                ParameterOperation::SetAtomically => ParameterCompletion::SetAll {
                    accepted: detail["result"]["successful"] == true,
                    reason: strings(&detail["result"], "reason"),
                    endpoint: endpoint(&detail),
                },
            }
        }
        Event::Completed {
            outcome: Outcome::TimedOut,
            ..
        } => ParameterCompletion::TimedOut,
        Event::Completed {
            outcome, detail, ..
        } => ParameterCompletion::Failed {
            reason: match detail.get("diagnostic").and_then(|d| d.as_str()) {
                Some(diagnostic) => diagnostic.to_owned(),
                None => format!("{}: {detail}", outcome_word(&outcome)),
            },
        },
        Event::Rejected { reason, .. } => ParameterCompletion::Failed { reason },
        _ => return None,
    })
}

/// Send one lifecycle operation for the node through the live observer. The
/// node and its namespace are added to the arguments.
fn send_lifecycle(
    observer: &mut Client,
    node: &SelectedNode,
    operation: LifecycleOperation,
    mut arguments: serde_json::Value,
) -> client::Result<LifecycleInflight> {
    if !observer.live {
        return Err("Connect the native graph before a lifecycle operation".into());
    }
    arguments["node"] = json!(node.name);
    arguments["namespace"] = json!(node.namespace);
    let id = observer
        .request_tracked(operation.request(), arguments)
        .map_err(|e| e.to_string())?;
    Ok(LifecycleInflight {
        id,
        node: node.clone(),
        operation,
    })
}

/// The table input for a lifecycle answer. A success names the node and the
/// service that answered; a success for another node is discarded. The worker
/// reports a node absent from the graph as unreachable and a node without
/// lifecycle services as not managed, both as successes (#81).
fn lifecycle_completion(
    inflight: &LifecycleInflight,
    event: Event,
    observed_ns: u64,
) -> Option<LifecycleCompletion> {
    let fully_qualified = inflight.node.fully_qualified();
    let endpoint = |detail: &serde_json::Value| Endpoint {
        node: fully_qualified.clone(),
        service: detail["service"]
            .as_str()
            .unwrap_or("unknown service")
            .to_owned(),
        observed_ns,
    };
    let label = |value: &serde_json::Value| -> Option<LifecycleLabel> {
        Some(LifecycleLabel {
            id: u8::try_from(value["id"].as_u64()?).ok()?,
            label: value["label"].as_str()?.to_owned(),
        })
    };
    Some(match event {
        Event::Completed {
            outcome: Outcome::Success,
            detail,
            ..
        } => {
            if detail["node"] != fully_qualified.as_str() {
                return None;
            }
            if detail["reachable"] == false {
                return Some(LifecycleCompletion::Unreachable {
                    reason: detail["reason"]
                        .as_str()
                        .unwrap_or("node not in graph")
                        .to_owned(),
                });
            }
            if detail["managed"] == false {
                return Some(match inflight.operation {
                    LifecycleOperation::GetState => LifecycleCompletion::State {
                        managed: false,
                        state: None,
                        endpoint: endpoint(&detail),
                    },
                    _ => LifecycleCompletion::Failed {
                        reason: "node offers no lifecycle services".into(),
                    },
                });
            }
            match inflight.operation {
                LifecycleOperation::GetState => LifecycleCompletion::State {
                    managed: true,
                    state: label(&detail["state"]),
                    endpoint: endpoint(&detail),
                },
                LifecycleOperation::GetAvailableTransitions => LifecycleCompletion::Transitions {
                    transitions: detail["transitions"]
                        .as_array()
                        .map(|rows| {
                            rows.iter()
                                .filter_map(|row| {
                                    let transition = label(row)?;
                                    Some(LifecycleTransition {
                                        id: transition.id,
                                        label: transition.label,
                                        goal: label(&row["goal"])?,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    endpoint: endpoint(&detail),
                },
                LifecycleOperation::ChangeState => LifecycleCompletion::Changed {
                    accepted: detail["successful"] == true,
                    endpoint: endpoint(&detail),
                },
            }
        }
        Event::Completed {
            outcome: Outcome::TimedOut,
            detail,
            ..
        } => LifecycleCompletion::TimedOut {
            reason: match detail.get("diagnostic").and_then(|d| d.as_str()) {
                Some(diagnostic) => diagnostic.to_owned(),
                None => detail
                    .as_str()
                    .unwrap_or("timed out; state unknown")
                    .to_owned(),
            },
        },
        Event::Completed {
            outcome, detail, ..
        } => LifecycleCompletion::Failed {
            reason: match detail.get("diagnostic").and_then(|d| d.as_str()) {
                Some(diagnostic) => diagnostic.to_owned(),
                None => format!("{}: {detail}", outcome_word(&outcome)),
            },
        },
        Event::Rejected { reason, .. } => LifecycleCompletion::Failed { reason },
        _ => return None,
    })
}

/// The simulation run id: its evidence folder's name (#158).
fn backend_run(evidence: &Option<PathBuf>) -> Option<String> {
    Some(
        evidence
            .as_ref()?
            .file_name()?
            .to_string_lossy()
            .into_owned(),
    )
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// A failed or rejected world request shows the failure. The original reason
/// stays in the diagnostic and the log next to the failed state. Returns false
/// when the request was not a world operation, so the caller keeps its own text.
fn world_failure(state: &mut PublishedState, operation: Option<&str>, reason: &str) -> bool {
    let Some(operation) = operation.and_then(WorldOperation::from_name) else {
        return false;
    };
    let next = state.apply_world(WorldInput::Failed {
        operation,
        reason: reason.into(),
    });
    state.append_workbench("simulation", Severity::Error, next.display());
    state.diagnostic = Some(reason.into());
    true
}

// New records persist this immutable timestamp. Older source-build records encoded
// Unix nanoseconds between the kind and local sequence; never infer time from a
// kind prefix, filesystem enumeration order, or a mutable file modification time.
fn history_started_at(record: &serde_json::Value) -> Option<u64> {
    record["started_at_unix_ns"].as_u64().or_else(|| {
        let id = record["id"].as_str()?;
        let (prefix, sequence) = id.rsplit_once('-')?;
        sequence.parse::<u64>().ok()?;
        let (_, timestamp) = prefix.rsplit_once('-')?;
        timestamp.parse().ok()
    })
}

/// The native library step after an install (#60), on its own thread: the
/// installed prefix holds the ROS and the Harmonic workers' libraries (a
/// configuration without `harmonic_prefix` uses it for both), and the server's
/// first world is always loaded. A Stop ends it; a failure is named, never
/// silent. Without a selection there is nothing installed to load.
fn install_warm_up(
    startup: &Startup,
    logs: PathBuf,
    cancel: Arc<AtomicBool>,
) -> thread::JoinHandle<Result<String, String>> {
    let selection = startup.selection.clone();
    let natives = startup
        .harmonic_native
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    let repository = startup.repository.clone();
    thread::spawn(move || {
        let selection = selection.ok_or(SELECT_RUNTIME_FIRST)?;
        let failed = |e: &dyn std::fmt::Display| format!("Loading native libraries failed: {e}");
        let prefix = Selection::read(&selection)
            .map_err(|e| failed(&e))?
            .runtime_prefix;
        let assets = rosm_runtime::assets::RuntimeAssets::resolve(repository.as_deref())
            .map_err(|e| failed(&e))?;
        let plan = warmup::plan(&assets, &prefix, &prefix, natives.as_deref(), None, &logs)
            .map_err(|e| failed(&e))?;
        warmup::run(&plan, true, warmup::LIMIT, &logs, &mut |_| {
            if cancel.load(Ordering::Relaxed) {
                return Err("Loading native libraries stopped".into());
            }
            Ok(())
        })
        .map(|report| report.summary())
        .map_err(|e| e.to_string())
    })
}

/// Point `<workspace>/.rosm/install` at the install space of the newest
/// successful build (#231), so a simulation configuration reaches the
/// workspace's built assets by a relative path. The link is replaced by a
/// rename, so a reader never sees it missing.
fn link_install(workspace: &Path, install: &Path) -> std::io::Result<()> {
    let folder = workspace.join(".rosm");
    fs::create_dir_all(&folder)?;
    let staged = folder.join(format!("install.{}", std::process::id()));
    let _ = fs::remove_file(&staged);
    std::os::unix::fs::symlink(install, &staged)?;
    fs::rename(staged, folder.join("install"))
}

const IMAGE: &str = "sensor_msgs/msg/Image";

/// The window's copy of an Image preview frame (#227), checked against the
/// ring before the copy as the scene checks its frames. `rgb8`, `bgr8` and
/// `mono8` are drawn as BGRA (#230); another encoding has no picture.
fn preview_image(
    ring: &rosm_scene::SharedRing,
    detail: &serde_json::Value,
) -> client::Result<Option<crate::state::PreviewImage>> {
    let image = &detail["image"];
    let count = |value: &serde_json::Value| {
        value
            .as_u64()
            .map(|v| v as usize)
            .ok_or("malformed image preview descriptor")
    };
    let (index, stride, length) = (
        count(&image["index"])?,
        count(&image["stride"])?,
        count(&image["length"])?,
    );
    let (height, width) = (count(&image["shape"][0])?, count(&image["shape"][1])?);
    if index >= rosm_scene::SLOT_COUNT
        || height == 0
        || width == 0
        || length != height * stride
        || length > rosm_scene::MAX_SLOT_BYTES
    {
        return Err("invalid image preview descriptor".into());
    }
    let encoding = image["encoding"].as_str().unwrap_or("");
    if !crate::state::DRAWN_ENCODINGS.contains(&encoding) {
        return Ok(None);
    }
    let start = index * rosm_scene::MAX_SLOT_BYTES;
    let Some(pixels) =
        crate::state::bgra(encoding, width, stride, &ring.copy(start..start + length))?
    else {
        return Ok(None);
    };
    Ok(Some(crate::state::PreviewImage {
        topic: detail["topic"].as_str().unwrap_or("").to_owned(),
        sequence: image["sequence"].as_u64().unwrap_or(0),
        width: width as u32,
        height: height as u32,
        pixels,
        received_at: std::time::Instant::now(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_install_link_follows_the_newest_build() {
        let root = std::env::temp_dir().join(format!("rosm-install-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for build in ["build-1", "build-2"] {
            let install = root.join("runs").join(build).join("install");
            fs::create_dir_all(&install).unwrap();
            link_install(&root, &install).unwrap();
            assert_eq!(fs::read_link(root.join(".rosm/install")).unwrap(), install);
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn terminal_simulation_events_clear_abandoned_sample_correlation() {
        for event in [
            json!({"type":"invalidated","identity":{"context_id":"fixture","context_generation":1,"run":null},"reason":"fixture invalidated"}),
            json!({"type":"stopped","successful":true,"reason":"fixture stopped"}),
        ] {
            let root = std::env::temp_dir().join(format!(
                "rosm-sample-terminal-{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&root).unwrap();
            let peer = root.join("peer.py");
            fs::write(
                &peer,
                format!(
                    r#"import sys,json
identity={{'context_id':'fixture','context_generation':1,'run':None}}
stamp={{'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}}
print(json.dumps({{'stamp':stamp,'event':json.loads(r'''{event}''')}}),flush=True)
for line in sys.stdin: pass
"#,
                    event = event
                ),
            )
            .unwrap();
            let idle = root.join("observer.py");
            fs::write(&idle, "import sys\nfor line in sys.stdin: pass\n").unwrap();
            let shared = Arc::new(Mutex::new(PublishedState::default()));
            let mut backend = Backend::new(Startup::default(), shared);
            let mut observer = Client::spawn(
                Path::new("/usr/bin/python3"),
                idle.to_str().unwrap(),
                &root.join("selection"),
                &root.join("observer"),
            )
            .unwrap();
            observer.live = true;
            backend.observer = Some(observer);
            backend.simulation = Some(
                Client::spawn(
                    Path::new("/usr/bin/python3"),
                    peer.to_str().unwrap(),
                    &root.join("selection"),
                    &root.join("simulation"),
                )
                .unwrap(),
            );
            backend.requested_sample = Some(("/latest".into(), "fixture/msg/Value".into()));
            backend.sample_inflight =
                Some(("1".into(), "/previous".into(), "fixture/msg/Value".into()));
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while backend.observer.is_some() {
                backend.poll().unwrap();
                assert!(std::time::Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(
                backend.state.lock().unwrap().world.display(),
                if event["type"] == "invalidated" {
                    "Invalidated"
                } else {
                    "Simulation stopped"
                },
                "fixture must deliver the requested terminal event"
            );
            assert!(
                backend.requested_sample.is_none(),
                "abandoned selection survived {event}"
            );
            assert!(
                backend.sample_inflight.is_none(),
                "abandoned request correlation survived {event}"
            );
            // A successful stop is logged as information, not an error (#269).
            if event["type"] == "stopped" {
                let state = backend.state.lock().unwrap();
                let line = state.log.iter().find(|l| l.text == "fixture stopped");
                assert_eq!(line.map(|l| l.severity), Some(Severity::Info));
            }
            // Stop is asynchronous; preserve the peer fixtures until all leases close.
        }
    }

    /// A sample request that reaches the observer's deadline is a wait, not a
    /// refusal: the waiting line stays and the next request fills the preview
    /// when a message arrives (#138).
    #[test]
    fn a_sample_deadline_keeps_waiting_and_the_next_message_fills_the_preview() {
        let root = std::env::temp_dir().join(format!(
            "rosm-sample-wait-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let observer = root.join("observer.py");
        fs::write(
            &observer,
            r#"import sys,json
identity={'context_id':'fixture','context_generation':1,'run':None}
stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
answers=[('failure',{'diagnostic':'missing_producer_or_sample: bounded observation deadline exceeded'}),
         ('success',{'topic':'/rosout','type':'rcl_interfaces/msg/Log','value':{'msg':'next'}})]
for line in sys.stdin:
    request=json.loads(line)
    outcome,detail=answers.pop(0)
    print(json.dumps({'stamp':stamp,'event':{'type':'completed','request_id':request['request_id'],'outcome':outcome,'detail':detail}}),flush=True)
"#,
        )
        .unwrap();
        let shared = Arc::new(Mutex::new(PublishedState::default()));
        let mut backend = Backend::new(Startup::default(), shared);
        let mut client = Client::spawn(
            Path::new("/usr/bin/python3"),
            observer.to_str().unwrap(),
            &root.join("selection"),
            &root.join("observer"),
        )
        .unwrap();
        client.live = true;
        backend.observer = Some(client);
        backend.state.lock().unwrap().connect(protocol::Identity {
            context_id: "fixture".into(),
            context_generation: 1,
            run: None,
        });
        backend
            .command(Command::Sample {
                name: "/rosout".into(),
                kind: "rcl_interfaces/msg/Log".into(),
            })
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut waited = false;
        while backend.state.lock().unwrap().sample.is_none() {
            backend.poll().unwrap();
            let state = backend.state.lock().unwrap();
            assert_eq!(state.diagnostic, None, "a deadline is not a refusal");
            waited |= state.preview_waiting("/rosout").is_some();
            drop(state);
            assert!(std::time::Instant::now() < deadline, "no second request");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(waited);
        let state = backend.state.lock().unwrap();
        assert_eq!(state.sample.as_ref().unwrap()["value"]["msg"], "next");
        assert_eq!(state.preview_waiting("/rosout"), None);
    }

    /// A backend on a live idle observer whose graph has the external
    /// `ros_gz_bridge` and the owned `fsm_demo_node`, with `topics`.
    fn selection_fixture(label: &str, topics: serde_json::Value) -> Backend {
        let root = std::env::temp_dir().join(format!(
            "rosm-{label}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let idle = root.join("observer.py");
        fs::write(&idle, "import sys\nfor line in sys.stdin: pass\n").unwrap();
        let shared = Arc::new(Mutex::new(PublishedState::default()));
        let mut backend = Backend::new(Startup::default(), shared);
        let mut client = Client::spawn(
            Path::new("/usr/bin/python3"),
            idle.to_str().unwrap(),
            &root.join("selection"),
            &root.join("observer"),
        )
        .unwrap();
        client.live = true;
        backend.observer = Some(client);
        {
            let mut s = backend.state.lock().unwrap();
            s.connect(protocol::Identity {
                context_id: "fixture".into(),
                context_generation: 1,
                run: None,
            });
            s.program_nodes = vec!["/fsm_demo_node".into()];
            s.graph = Some(json!({
                "nodes": [
                    {"name": "ros_gz_bridge", "namespace": "/"},
                    {"name": "fsm_demo_node", "namespace": "/"},
                ],
                "topics": topics,
            }));
        }
        backend
    }

    /// One selection (#166): a topic selection clears the node and a node
    /// selection clears the topic, and Escape returns to the default.
    #[test]
    fn selecting_a_node_clears_the_topic_and_escape_returns_to_the_default() {
        let mut backend = selection_fixture(
            "one-selection",
            json!([{"name": "/scan", "types": ["sensor_msgs/msg/LaserScan"]}]),
        );
        let bridge = SelectedNode {
            name: "ros_gz_bridge".into(),
            namespace: "/".into(),
        };
        let selection = |backend: &Backend| backend.state.lock().unwrap().selection.clone();

        backend
            .command(Command::SelectNode {
                name: bridge.name.clone(),
                namespace: bridge.namespace.clone(),
            })
            .unwrap();
        assert_eq!(selection(&backend), GraphSelection::Node(bridge.clone()));

        backend
            .command(Command::Sample {
                name: "/scan".into(),
                kind: "sensor_msgs/msg/LaserScan".into(),
            })
            .unwrap();
        assert_eq!(selection(&backend), GraphSelection::Topic("/scan".into()));
        assert_eq!(backend.state.lock().unwrap().parameters.node, None);

        backend
            .command(Command::SelectNode {
                name: bridge.name.clone(),
                namespace: bridge.namespace.clone(),
            })
            .unwrap();
        assert_eq!(selection(&backend), GraphSelection::Node(bridge));
        assert!(backend.requested_sample.is_none(), "the topic is cleared");

        backend.command(Command::ResetSelection).unwrap();
        let owned = SelectedNode {
            name: "fsm_demo_node".into(),
            namespace: "/".into(),
        };
        let state = backend.state.lock().unwrap();
        assert_eq!(state.selection, GraphSelection::Node(owned.clone()));
        assert_eq!(state.parameters.node, Some(owned), "its parameters load");
    }

    /// #173: the default selection's parameters and lifecycle load once the
    /// first live graph shows it, without a click or Escape.
    #[test]
    fn the_default_node_loads_its_parameters_without_a_click() {
        let mut backend = selection_fixture("default-load", json!([]));
        backend.poll().unwrap();
        let owned = SelectedNode {
            name: "fsm_demo_node".into(),
            namespace: "/".into(),
        };
        let state = backend.state.lock().unwrap();
        assert_eq!(state.selection, GraphSelection::Node(owned.clone()));
        assert_eq!(
            state.parameters.node,
            Some(owned.clone()),
            "parameters load"
        );
        assert!(state.lifecycle.is_selected(&owned), "lifecycle loads");
    }

    /// A view switch clears Parameters and Lifecycle; the next poll loads
    /// them again for the node still selected.
    #[test]
    fn a_view_switch_keeps_the_selected_node_s_parameters() {
        let mut backend = selection_fixture("view-switch", json!([]));
        let bridge = SelectedNode {
            name: "ros_gz_bridge".into(),
            namespace: "/".into(),
        };
        backend
            .command(Command::SelectNode {
                name: bridge.name.clone(),
                namespace: bridge.namespace.clone(),
            })
            .unwrap();
        backend.command(Command::View(View::Runs)).unwrap();
        backend.command(Command::View(View::Graph)).unwrap();
        backend.poll().unwrap();
        let state = backend.state.lock().unwrap();
        assert_eq!(state.selection, GraphSelection::Node(bridge.clone()));
        assert_eq!(state.parameters.node, Some(bridge.clone()), "parameters");
        assert!(state.lifecycle.is_selected(&bridge), "lifecycle");
    }

    /// A selected node that leaves discovery gives way to the default node,
    /// and the Parameters and Lifecycle sections follow it.
    #[test]
    fn a_node_that_leaves_gives_its_sections_to_the_default_node() {
        let mut backend = selection_fixture("node-leaves", json!([]));
        backend
            .command(Command::SelectNode {
                name: "ros_gz_bridge".into(),
                namespace: "/".into(),
            })
            .unwrap();
        backend.state.lock().unwrap().graph = Some(json!({
            "nodes": [{"name": "fsm_demo_node", "namespace": "/"}],
            "topics": [],
        }));
        backend.poll().unwrap();
        let owned = SelectedNode {
            name: "fsm_demo_node".into(),
            namespace: "/".into(),
        };
        let state = backend.state.lock().unwrap();
        assert_eq!(state.selection, GraphSelection::Node(owned.clone()));
        assert_eq!(state.parameters.node, Some(owned.clone()), "parameters");
        assert!(state.lifecycle.is_selected(&owned), "lifecycle");
    }
}
