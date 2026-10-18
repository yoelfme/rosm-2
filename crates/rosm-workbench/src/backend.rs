use crate::{
    client::{self, Client},
    state::{View, WorkbenchState},
};
use rosm_runtime::{
    context::Selection,
    protocol::{Event, Outcome, RunIdentity},
};
use rosm_workspace::{BuiltWorkspace, OwnedOperation, PreparedWorkspace, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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
    pub bridge_native: Option<PathBuf>,
    pub bridge_mappings: Option<PathBuf>,
    pub start_simulation: Option<PathBuf>,
    pub repository: Option<PathBuf>,
}
#[derive(Clone, Debug)]
pub enum Command {
    Open(PathBuf),
    SelectRuntime(PathBuf),
    SelectProgram(PathBuf),
    Build,
    Start,
    Stop,
    Observe,
    Graph,
    Sample { name: String, kind: String },
    View(View),
    History(String),
    Editor,
    Simulation(PathBuf),
    Camera(rosm_scene::CameraCommand),
    StartSimulation,
    Pause,
    Resume,
    Reset,
}
pub struct Controller {
    state: Arc<Mutex<WorkbenchState>>,
    commands: SyncSender<Command>,
}
#[derive(Clone)]
pub struct PresentationProbe {
    state: Arc<Mutex<WorkbenchState>>,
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
        let state = Arc::new(Mutex::new(WorkbenchState::default()));
        let (commands, receiver) = mpsc::sync_channel(32);
        let shared = state.clone();
        thread::spawn(move || {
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
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return,
                    }
                }
            }
        });
        Self { state, commands }
    }
    pub fn snapshot(&self) -> WorkbenchState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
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
}
struct Backend {
    startup: Startup,
    state: Arc<Mutex<WorkbenchState>>,
    workspace: Option<Workspace>,
    prepared: Option<PreparedWorkspace>,
    built: Option<BuiltWorkspace>,
    selection: Option<Selection>,
    active: Option<Active>,
    observer: Option<Client>,
    simulation: Option<Client>,
    scene: Option<crate::scene::SceneHandle>,
    bridge: Option<rosm_bridge::BridgeSession>,
    bridge_permitted: bool,
    simulation_evidence: Option<PathBuf>,
    simulation_selection: Option<Selection>,
    sequence: u64,
    reported: std::time::Instant,
}
impl Backend {
    fn new(startup: Startup, state: Arc<Mutex<WorkbenchState>>) -> Self {
        Self {
            startup,
            state,
            workspace: None,
            prepared: None,
            built: None,
            selection: None,
            active: None,
            observer: None,
            simulation: None,
            scene: None,
            bridge: None,
            bridge_permitted: false,
            simulation_evidence: None,
            simulation_selection: None,
            sequence: 0,
            reported: std::time::Instant::now(),
        }
    }
    fn edit(&self, f: impl FnOnce(&mut WorkbenchState)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }
    fn error(&self, error: String) {
        self.edit(|s| {
            s.append_log(format!("Error: {error}"));
            s.diagnostic = Some(error);
        });
    }
    fn fail(&mut self, error: String) {
        if let Err(cleanup) = self.stop_bridge() {
            self.error(format!("Bridge cleanup unconfirmed: {cleanup}"));
        }
        self.active = None;
        self.observer = None;
        self.simulation = None;
        self.scene = None;
        self.edit(|s| {
            s.owned_active = false;
            s.scene = None;
            s.invalidate_scene();
            s.disconnect("Worker connection failed; live data invalidated");
            s.operation = "Failed; owned cleanup requested".into();
        });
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
        if self.startup.bridge_native.is_some() != self.startup.bridge_mappings.is_some() {
            return Err("Typed bridge requires both bridge_native and bridge_mappings".into());
        }
        self.edit(|s| s.arguments = self.startup.arguments.clone());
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
    fn directory(&mut self, kind: &str) -> client::Result<PathBuf> {
        let root = self
            .startup
            .evidence_root
            .clone()
            .or_else(|| self.workspace.as_ref().map(|w| w.root.join(".rosm/runs")))
            .ok_or("open a workspace before running")?;
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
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
        self.built = None;
        self.prepared = None;
        self.edit(|s| {
            s.build_ready = false;
            s.preview = None;
        });
        if let (Some(workspace), Some(selection)) = (&self.workspace, &self.selection) {
            let prepared = workspace.prepare(selection.clone())?;
            let preview_path = workspace.root.join(".rosm/runs/next-explicit-build");
            let preview = prepared.build_preview(&preview_path)?;
            self.edit(|s| {
                s.preview = Some(json!(preview));
                s.diagnostic = None;
            });
            self.prepared = Some(prepared);
        }
        Ok(())
    }
    fn command(&mut self, command: Command) -> client::Result<()> {
        match command {
            Command::Open(path) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the owned run before changing workspace".into());
                }
                self.observer = None;
                let workspace = Workspace::open(&path)?;
                self.edit(|s| {
                    s.workspace = Some(json!(workspace));
                    s.disconnect("Workspace changed; connect graph explicitly");
                    s.entrypoint = None;
                    s.historical = None;
                });
                self.workspace = Some(workspace);
                self.prepare()?;
                self.load_history()?;
            }
            Command::SelectRuntime(path) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the owned operation before changing runtime".into());
                }
                let selected: Selection =
                    serde_json::from_value(client::read_json(&path)?).map_err(|e| e.to_string())?;
                self.selection = Some(selected);
                self.observer = None;
                self.edit(|s| {
                    s.selection_path = Some(path.display().to_string());
                    s.disconnect("Runtime changed; connect graph explicitly");
                });
                self.prepare()?;
            }
            Command::SelectProgram(path) => {
                let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
                let workspace = self.workspace.as_ref().ok_or("Open a workspace first")?;
                if !path.starts_with(&workspace.root) || !path.is_file() {
                    return Err("Choose a program inside this workspace".into());
                }
                self.edit(|s| {
                    s.entrypoint = Some(path.display().to_string());
                    s.diagnostic = None;
                });
            }
            Command::Build => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("An owned operation is already active".into());
                }
                let path = self.directory("build")?;
                let operation = self
                    .prepared
                    .as_ref()
                    .ok_or("Select a valid runtime before building")?
                    .start_build(&self.supervisor(), &path)?;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                self.edit(|s| {
                    s.owned_active = true;
                    s.build_ready = false;
                    s.operation = "Building workspace…".into();
                    s.diagnostic = None;
                    s.historical = None;
                    s.append_log(format!("Build evidence: {}", path.display()));
                });
                self.built = None;
                self.active = Some(Active {
                    operation,
                    kind: "build",
                    id,
                });
                self.record_active("building")?;
            }
            Command::Start => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("An owned operation is already active".into());
                }
                let state = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let program = state.entrypoint.ok_or("Select a Python program first")?;
                let path = self.directory("run")?;
                let id = path.file_name().unwrap().to_string_lossy().into_owned();
                let run = RunIdentity {
                    id: id.clone(),
                    generation: 1,
                };
                let operation = self
                    .built
                    .as_ref()
                    .ok_or("Build the selected workspace successfully first")?
                    .launch_python(
                        Path::new(&program),
                        &state.arguments,
                        run,
                        &self.supervisor(),
                        &path,
                    )?;
                self.edit(|s| {
                    s.owned_active = true;
                    s.operation = "Starting program…".into();
                    s.diagnostic = None;
                    s.historical = None;
                    s.append_log(format!("Run evidence: {}", path.display()));
                });
                self.active = Some(Active {
                    operation,
                    kind: "run",
                    id,
                });
                self.record_active("starting")?;
                self.command(Command::Observe)?;
            }
            Command::Stop => {
                // Continue stopping other owned leases even when one cleanup fails.
                self.bridge_permitted = false;
                let mut cleanup = self.stop_bridge();
                if let Some(active) = &mut self.active {
                    cleanup = cleanup.and(active.operation.stop());
                }
                self.scene = None;
                self.observer = None;
                self.simulation_selection = None;
                self.edit(|s| {
                    s.invalidate_scene();
                    s.scene = None;
                    s.disconnect("Owned execution stopping");
                    s.operation = "Stopping owned execution…".into();
                });
                if let Some(simulation) = &mut self.simulation {
                    cleanup = cleanup.and(simulation.stop());
                }
                cleanup?;
            }
            Command::Observe => {
                let selection = self
                    .simulation_selection
                    .clone()
                    .or_else(|| {
                        self.built
                            .as_ref()
                            .map(|b| b.selection().clone())
                            .or_else(|| self.prepared.as_ref().map(|p| p.selection().clone()))
                    })
                    .ok_or("Select and prepare the native runtime first")?;
                let dir = self.directory("observer")?;
                let path = dir.with_extension("selection.json");
                fs::write(
                    &path,
                    serde_json::to_vec_pretty(&selection).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                self.observer = Some(Client::spawn(
                    &self.supervisor(),
                    "ros-context",
                    &path,
                    &dir,
                )?);
                self.edit(|s| {
                    s.disconnect("Connecting native observer…");
                    s.observation_selection = Some(json!(selection));
                    s.view = View::Graph;
                });
            }
            Command::Graph => self
                .observer
                .as_mut()
                .ok_or("Connect the native graph first")?
                .request("graph", json!({}))?,
            Command::Sample { name, kind } => {
                self.edit(|s| {
                    s.sample = None;
                    s.diagnostic = None;
                });
                self.observer
                    .as_mut()
                    .ok_or("Connect graph first")?
                    .request("sample", json!({"topic":name,"type":kind}))?;
            }
            Command::View(view) => {
                self.edit(|s| {
                    s.view = view;
                    s.historical = None;
                });
                if let Some(scene) = &self.scene {
                    scene.command(rosm_scene::CameraCommand::Visible {
                        visible: view == View::Scene,
                    })?;
                }
            }
            Command::Camera(command) => self
                .scene
                .as_ref()
                .ok_or("No live scene")?
                .command(command)?,
            Command::History(id) => {
                self.edit(|s| s.show_history(id));
                if let Some(scene) = &self.scene {
                    scene.command(rosm_scene::CameraCommand::Visible { visible: false })?;
                }
            }
            Command::Editor => {
                let state = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let path = state
                    .entrypoint
                    .ok_or("Select the original program to edit")?;
                let editor = self
                    .startup
                    .editor
                    .clone()
                    .unwrap_or_else(|| vec!["/usr/bin/open".into(), "-t".into()]);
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
            Command::Simulation(path) => {
                if self.active.is_some() || self.simulation.is_some() {
                    return Err("Stop the current run before opening a simulation".into());
                }
                let _selection = client::read_json(&path)?;
                self.observer = None;
                self.edit(|s| s.disconnect("Connecting simulation context…"));
                let dir = self.directory("simulation")?;
                self.simulation =
                    Some(Client::spawn(&self.supervisor(), "reset-run", &path, &dir)?);
                self.simulation_evidence = Some(dir);
                self.bridge_permitted = true;
                self.edit(|s| {
                    s.historical = None;
                    s.diagnostic = None;
                    s.view = View::Scene;
                    s.owned_active = true;
                    s.bridge = None;
                    s.bridge_evidence = None;
                    s.operation = "Starting simulation…".into();
                    s.world_state = "Waiting for native world observations".into();
                });
            }
            Command::Pause | Command::Resume | Command::Reset | Command::StartSimulation => {
                let op = match command {
                    Command::Pause => "pause",
                    Command::Resume => "resume",
                    Command::StartSimulation => "start",
                    _ => "reset",
                };
                if op == "reset" {
                    self.bridge_permitted = false;
                    self.stop_bridge()?;
                } else if op == "start"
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
                        if op == "reset" {
                            json!({"confirm_external":true})
                        } else {
                            json!({})
                        },
                    )?;
                self.edit(|s| {
                    s.world_state = format!("{op} requested; awaiting observed completion");
                });
            }
        }
        Ok(())
    }
    fn poll(&mut self) -> client::Result<()> {
        if let Some(active) = &mut self.active {
            let update = active.operation.poll()?;
            let kind = active.kind.to_owned();
            let finished = update.finished;
            let exit = update.exit_code;
            let stopped = update.stopped;
            {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.append_log(update.stdout);
                s.append_log(update.stderr);
                if !finished {
                    s.operation = if kind == "build" {
                        "Building workspace"
                    } else {
                        "Owned program active"
                    }
                    .into();
                }
            }
            if finished {
                let mut active = self.active.take().unwrap();
                let mut result = Ok(());
                if active.kind == "build" && exit == Some(0) {
                    match self
                        .prepared
                        .as_ref()
                        .ok_or("Prepared workspace lost")?
                        .finish_build(&mut active.operation)
                    {
                        Ok(built) => self.built = Some(built),
                        Err(error) => result = Err(error),
                    }
                }
                let record = json!({"id":active.id,"kind":active.kind,"status":if stopped{"stopped".into()}else{format!("exited {exit:?}")},"evidence":active.operation.evidence_dir(),"identity":active.operation.identity(),"command":client::read_json(&active.operation.evidence_dir().join("command.json")).ok(),"context_record":active.operation.evidence_dir().join("operation.json"),"stdout":active.operation.evidence_dir().join("stdout.log"),"stderr":active.operation.evidence_dir().join("stderr.log"),"historical":true});
                fs::write(
                    active.operation.evidence_dir().join("workbench-run.json"),
                    serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                self.edit(|s| {
                    s.owned_active = false;
                    s.operation = format!("{} finished: {exit:?}", active.kind);
                    s.build_ready = self.built.is_some();
                    s.runs.insert(0, record);
                    s.runs.truncate(100);
                });
                result?;
            }
        }
        if let Some(observer) = &mut self.observer {
            for (envelope, operation) in observer.poll()? {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                match envelope.event {
                    Event::Ready { hello } if observer.live => {
                        s.connect(hello.identity);
                        observer.request("graph", json!({}))?;
                    }
                    Event::Completed {
                        outcome: Outcome::Success,
                        detail,
                        ..
                    } if observer.live => {
                        if operation.as_deref() == Some("graph") {
                            s.observe(&envelope.stamp.identity, detail);
                        } else if operation.as_deref() == Some("sample")
                            && s.context.as_ref() == Some(&envelope.stamp.identity)
                        {
                            s.sample = Some(detail);
                        }
                    }
                    Event::Completed {
                        outcome, detail, ..
                    } => {
                        s.diagnostic = Some(format!("Observation {outcome:?}: {detail}"));
                    }
                    Event::Invalidated { reason, .. } | Event::Stopped { reason, .. } => {
                        s.disconnect(reason)
                    }
                    _ => {}
                }
            }
            if observer.exited()? {
                self.observer = None;
                self.edit(|s| s.disconnect("Observer exited; reconnect to obtain live data"));
            }
        }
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
                        s.operation = "Simulation connected".into();
                    }
                    Event::Completed {
                        outcome: Outcome::Success,
                        detail,
                        ..
                    } if !simulation.is_stopping() && operation.is_some() => {
                        let identity: rosm_runtime::protocol::Identity =
                            serde_json::from_value(detail["identity"].clone())
                                .map_err(|e| e.to_string())?;
                        let reset = operation.as_deref() == Some("reset")
                            && detail["world"]["state"] == "paused"
                            && detail["world"]["simulation_ns"] == 0
                            && simulation.identity.as_ref().is_some_and(|previous| {
                                previous.context_id == identity.context_id
                                    && previous.context_generation == identity.context_generation
                                    && previous
                                        .run
                                        .as_ref()
                                        .zip(identity.run.as_ref())
                                        .is_some_and(|(old, new)| {
                                            old.id == new.id
                                                && old.generation.checked_add(1)
                                                    == Some(new.generation)
                                        })
                            });
                        if envelope.stamp.identity != identity
                            || (!reset
                                && (!simulation.live
                                    || simulation.identity.as_ref() != Some(&identity)))
                        {
                            continue;
                        }
                        if reset {
                            simulation.identity = Some(identity);
                            simulation.live = true;
                        }
                        if operation.as_deref() == Some("start") {
                            self.bridge_permitted = true;
                        }
                        s.world_state = detail["world"]["state"]
                            .as_str()
                            .unwrap_or("Observed completion")
                            .into();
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
                    } => s.diagnostic = Some(format!("Simulation {outcome:?}: {detail}")),
                    Event::Rejected { reason, .. } => s.diagnostic = Some(reason),
                    Event::Invalidated { reason, .. } => {
                        invalidated = true;
                        connection = None;
                        recorded = None;
                        self.observer = None;
                        self.simulation_selection = None;
                        self.scene = None;
                        s.disconnect("Simulation generation invalidated");
                        s.invalidate_scene();
                        s.scene = None;
                        s.world_state = "Invalidated".into();
                        s.diagnostic = Some(reason);
                    }
                    Event::Stopped { reason, .. } => {
                        invalidated = true;
                        connection = None;
                        recorded = None;
                        self.observer = None;
                        self.simulation_selection = None;
                        self.scene = None;
                        s.scene = None;
                        s.disconnect("Simulation stopped");
                        s.invalidate_scene();
                        s.owned_active = false;
                        s.operation = reason;
                        s.world_state = "Simulation stopped".into();
                    }
                    _ => {}
                }
            }
            self.state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .control_timings = simulation.timings.clone();
            if simulation.exited()? {
                invalidated = true;
                connection = None;
                recorded = None;
                self.simulation = None;
                self.simulation_selection = None;
                self.observer = None;
                self.scene = None;
                self.edit(|s| {
                    s.invalidate_scene();
                    s.scene = None;
                    s.disconnect("Simulation context stopped");
                    s.owned_active = false;
                    s.world_state = "Simulation stopped".into();
                });
                finished_simulation = true;
            }
        }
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
        if self.reported.elapsed() > Duration::from_secs(5) {
            self.save_measurements()?;
            self.reported = std::time::Instant::now();
        }
        Ok(())
    }
    fn refresh_bridge(&self) {
        if let Some(bridge) = &self.bridge {
            let status = bridge.status();
            self.edit(|s| {
                if let Some(error) = &status.error {
                    s.diagnostic = Some(format!("Typed bridge fault: {error}"));
                }
                s.bridge = Some(status);
            });
        }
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
        if result.is_ok() {
            self.bridge = None;
        }
        result
    }
    fn connect_bridge(&mut self, connection: &serde_json::Value) -> client::Result<()> {
        if !self.bridge_permitted || self.bridge.is_some() {
            return Ok(());
        }
        let (Some(native), Some(mappings_path)) = (
            self.startup.bridge_native.clone(),
            self.startup.bridge_mappings.clone(),
        ) else {
            return Ok(());
        };
        // A failed attempt remains visible. Only an explicit Start permits retry.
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
            let mappings: rosm_bridge::MappingSet =
                serde_json::from_value(client::read_json(&mappings_path)?)
                    .map_err(|e| e.to_string())?;
            let config = rosm_bridge::BridgeConfig {
                supervisor: self.supervisor(),
                repository: self.startup.repository.clone().unwrap_or_else(|| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../..")
                        .canonicalize()
                        .unwrap()
                }),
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
                self.edit(|s| {
                    s.bridge = Some(rosm_bridge::BridgeStatus {
                        state: "faulted".into(),
                        error: Some(error.clone()),
                        identity,
                        ros: serde_json::Value::Null,
                        harmonic: serde_json::Value::Null,
                    })
                });
                self.error(format!("Typed bridge start failed: {error}"));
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
            let changed = self
                .simulation_selection
                .as_ref()
                .is_none_or(|previous| json!(previous) != json!(selection));
            self.simulation_selection = Some(selection);
            if changed || self.observer.is_none() {
                let view = self.state.lock().unwrap_or_else(|e| e.into_inner()).view;
                self.command(Command::Observe)?;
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
            repository: self.startup.repository.clone().unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .canonicalize()
                    .unwrap()
            }),
            evidence,
            identity: identity.clone(),
            partition: connection["partition"]
                .as_str()
                .ok_or("Missing partition")?
                .into(),
            world: connection["world"].as_str().ok_or("Missing world")?.into(),
            width: 800,
            height: 450,
        };
        self.scene = None;
        self.edit(|s| s.begin_scene(identity));
        self.scene = Some(crate::scene::SceneHandle::start(config, self.state.clone()));
        if self.state.lock().unwrap_or_else(|e| e.into_inner()).view != View::Scene {
            self.scene
                .as_ref()
                .unwrap()
                .command(rosm_scene::CameraCommand::Visible { visible: false })?;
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
        let (bridge, bridge_evidence) = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (s.bridge.clone(), s.bridge_evidence.clone())
        };
        let record = json!({"bridge":bridge,"bridge_evidence":bridge_evidence,"id":path.file_name().unwrap().to_string_lossy(),"kind":"simulation","status":if finished{"stopped"}else{"active"},"evidence":path,"identity":detail["identity"],"bags":{"current":detail["recording"],"previous":detail["history"]},"observations":detail,"historical":finished});
        fs::write(
            record_path,
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        self.edit(|s| {
            s.runs.retain(|r| r["id"] != record["id"]);
            s.runs.insert(0, record);
            s.runs.truncate(100);
        });
        Ok(())
    }
    fn record_active(&self, status: &str) -> client::Result<()> {
        let active = self.active.as_ref().ok_or("No active operation")?;
        let record = json!({"id":active.id,"kind":active.kind,"status":status,"evidence":active.operation.evidence_dir(),"identity":active.operation.identity(),"historical":false});
        let path = active.operation.evidence_dir().join("workbench-run.json");
        fs::write(
            path,
            serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    fn load_history(&self) -> client::Result<()> {
        let root = self
            .startup
            .evidence_root
            .clone()
            .or_else(|| self.workspace.as_ref().map(|w| w.root.join(".rosm/runs")))
            .ok_or("workspace absent")?;
        let mut runs = Vec::new();
        if root.exists() {
            for entry in fs::read_dir(root).map_err(|e| e.to_string())?.take(1000) {
                let entry = entry.map_err(|e| e.to_string())?;
                let record = entry.path().join("workbench-run.json");
                if record.is_file()
                    && fs::metadata(&record).map_err(|e| e.to_string())?.len() <= 16384
                {
                    match client::read_json(&record) {
                        Ok(mut value) => {
                            value["historical"] = json!(true);
                            if value["status"] == "starting"
                                || value["status"] == "building"
                                || value["status"] == "active"
                            {
                                value["status"] = json!("interrupted or outcome unknown");
                            }
                            runs.push(value)
                        }
                        Err(error) => self.error(format!("History {}: {error}", record.display())),
                    }
                }
            }
        }
        runs.sort_by_key(|v| std::cmp::Reverse(v["id"].as_str().unwrap_or_default().to_owned()));
        self.edit(|s| s.runs = runs);
        Ok(())
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.bridge_permitted = false;
        if let Err(error) = self.stop_bridge() {
            self.error(format!("Bridge owner cleanup unconfirmed: {error}"));
        }
        self.scene = None;
        self.observer = None;
        self.simulation = None;
        self.active = None;
    }
}
