//! Bounded real-worker reset. Each role has an independent supervisor lease;
//! coordinator loss closes all leases without overlapping process ownership.
use crate::protocol::{
    Control, Event, EventEnvelope, Hello, Identity, Outcome, Request, RunIdentity, Stamp,
    read_frame,
};
use crate::supervision::{LaunchSpec, NativeClosure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A simulation configuration v2 as written (#189, spec #181). A `world` or
/// `harmonic_prefix` that is not absolute resolves against the file's folder.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    #[allow(dead_code)]
    version: u64,
    world: PathBuf,
    #[serde(default)]
    world_name: Option<String>,
    #[serde(default)]
    initial_state: Option<Vec<crate::world::InitialPose>>,
    scope_topics: Vec<String>,
    record_topics: Vec<String>,
    #[serde(default)]
    harmonic_prefix: Option<PathBuf>,
    /// The typed bridge's mapping set (#191), carried as written: the window
    /// validates it with the bridge crate, which builds on this crate.
    #[serde(default)]
    bridge: Option<Value>,
}
/// The fields of a v2 configuration, in the order of the field table in
/// `docs/development/reset.md`.
pub const FIELDS: [&str; 8] = [
    "version",
    "world",
    "world_name",
    "initial_state",
    "scope_topics",
    "record_topics",
    "harmonic_prefix",
    "bridge",
];
/// Fields a later ticket defines; a configuration that names one is refused
/// until that ticket lands.
pub const RESERVED: [(&str, &str); 3] = [
    ("models", "#182"),
    ("helpers", "#182"),
    ("resource_paths", "#182"),
];
/// v1 fields now read from the runtime selection, and v1 fields with no
/// successor; a file that names one is a v1 file.
const MOVED: [&str; 3] = ["ros_prefix", "domain", "context_generation"];
const REMOVED: [&str; 3] = ["run_id", "program", "harmonic_native"];

/// The resolved selection the coordinator runs and writes to its evidence
/// folder: every path absolute, the ROS side from the runtime selection.
#[derive(Serialize)]
struct Selection {
    world: PathBuf,
    world_name: Option<String>,
    initial_state: Option<Vec<crate::world::InitialPose>>,
    scope_topics: Vec<String>,
    record_topics: Vec<String>,
    harmonic_prefix: PathBuf,
    harmonic_native: PathBuf,
    runtime: crate::context::Selection,
    bridge: Option<Value>,
}

fn read_configuration(file: &Path, runtime: &Path, harmonic_native: &Path) -> Result<Selection> {
    let value: Value = serde_json::from_reader(File::open(file)?)?;
    let object = value
        .as_object()
        .ok_or("simulation configuration is not a JSON object")?;
    if let Some(field) = MOVED.iter().find(|field| object.contains_key(**field)) {
        return Err(format!(
            "simulation configuration version 2 is required; the field {field} moved to the runtime selection"
        )
        .into());
    }
    if let Some(field) = REMOVED.iter().find(|field| object.contains_key(**field)) {
        return Err(format!(
            "simulation configuration version 2 is required; the field {field} was removed"
        )
        .into());
    }
    match object.get("version") {
        Some(version) if *version == json!(2) => {}
        Some(version) => {
            return Err(format!(
                "simulation configuration version 2 is required; the field version is {version}"
            )
            .into());
        }
        None => {
            return Err(
                "simulation configuration version 2 is required; the field version is missing"
                    .into(),
            );
        }
    }
    if let Some((field, ticket)) = RESERVED
        .iter()
        .find(|(field, _)| object.contains_key(*field))
    {
        return Err(format!("the field {field} arrives with ticket {ticket}").into());
    }
    if let Some(field) = object.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!("simulation configuration has an unknown field {field}").into());
    }
    let configuration: Configuration =
        serde_json::from_value(value).map_err(|e| format!("simulation configuration: {e}"))?;
    if configuration.scope_topics.is_empty() {
        return Err("simulation configuration lists no scope_topics".into());
    }
    let folder = std::path::absolute(file)?
        .parent()
        .ok_or("simulation configuration file has no folder")?
        .to_owned();
    let anchor = |path: PathBuf| {
        if path.is_absolute() {
            path
        } else {
            folder.join(path)
        }
    };
    let runtime = crate::context::Selection::read(runtime)?;
    Ok(Selection {
        world: anchor(configuration.world),
        world_name: configuration.world_name,
        initial_state: configuration.initial_state,
        scope_topics: configuration.scope_topics,
        record_topics: configuration.record_topics,
        harmonic_prefix: configuration
            .harmonic_prefix
            .map(anchor)
            .unwrap_or_else(|| runtime.runtime_prefix.clone()),
        harmonic_native: std::path::absolute(harmonic_native)?,
        runtime,
        bridge: configuration.bridge,
    })
}

fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}
fn digest(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
struct Controls {
    receiver: Receiver<Option<Control>>,
    deferred: VecDeque<Control>,
    deadline: Option<Instant>,
}
fn owner(controls: &mut Controls) -> Result<()> {
    if controls
        .deadline
        .is_some_and(|deadline| Instant::now() >= deadline)
    {
        return Err("reset coordinator request deadline exceeded; state unknown".into());
    }
    loop {
        match controls.receiver.try_recv() {
            Ok(Some(Control::Stop)) => return Err("owner requested stop during operation".into()),
            Ok(Some(value)) if controls.deferred.len() < 64 => controls.deferred.push_back(value),
            Ok(Some(_)) => return Err("owner control capacity exceeded".into()),
            Ok(None) | Err(TryRecvError::Disconnected) => {
                return Err("application owner disconnected".into());
            }
            Err(TryRecvError::Empty) => return Ok(()),
        }
    }
}

struct Worker {
    process: Child,
    input: Option<ChildStdin>,
    events: Receiver<EventEnvelope>,
    identity: Option<Identity>,
    sequence: u64,
    exit_record: Option<PathBuf>,
    hello: Option<Hello>,
}
impl Worker {
    fn spawn(mode: &str, source: &Path, directory: &Path, repository: &Path) -> Result<Self> {
        Self::spawn_command(
            Command::new(std::env::current_exe()?)
                .arg(mode)
                .arg(source)
                .arg(directory)
                .env("ROSM_REPOSITORY", repository),
            directory,
        )
    }
    fn private(spec: &LaunchSpec, directory: &Path) -> Result<Self> {
        let frame = serde_json::to_vec(spec)?;
        if frame.len() >= crate::protocol::MAX_FRAME_BYTES {
            return Err("private role launch exceeds protocol bound".into());
        }
        let mut worker = Self::spawn_command(
            Command::new(std::env::current_exe()?)
                .arg("run-private")
                .arg(directory),
            directory,
        )?;
        let input = worker
            .input
            .as_mut()
            .ok_or("missing private launch input")?;
        input.write_all(&frame)?;
        input.write_all(b"\n")?;
        input.flush()?;
        Ok(worker)
    }
    fn spawn_command(command: &mut Command, directory: &Path) -> Result<Self> {
        let parent = directory.parent().ok_or("missing worker directory")?;
        let label = directory
            .file_name()
            .ok_or("missing worker label")?
            .to_string_lossy();
        let stderr = File::create(parent.join(format!("{label}.driver.stderr")))?;
        let mut log = File::create(parent.join(format!("{label}.events.jsonl")))?;
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()?;
        let input = process.stdin.take();
        let stdout = process.stdout.take().ok_or("missing worker events")?;
        let (tx, events) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(line)) = read_frame(&mut reader) {
                if log.write_all(&line).and_then(|()| log.flush()).is_err() {
                    break;
                }
                let Ok(event) = serde_json::from_slice(&line) else {
                    break;
                };
                if tx.send(event).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            process,
            input,
            events,
            identity: None,
            sequence: 0,
            exit_record: None,
            hello: None,
        })
    }
    fn send(&mut self, control: &Control) -> Result<()> {
        let input = self.input.as_mut().ok_or("worker lease already closed")?;
        serde_json::to_writer(&mut *input, control)?;
        input.write_all(b"\n")?;
        input.flush()?;
        Ok(())
    }
    fn wait(
        &mut self,
        predicate: impl Fn(&Event) -> bool,
        timeout: Duration,
        controls: &mut Controls,
    ) -> Result<Event> {
        let deadline = Instant::now() + timeout;
        loop {
            owner(controls)?;
            match self.events.try_recv() {
                Ok(envelope) if predicate(&envelope.event) => return Ok(envelope.event),
                Ok(envelope) => match envelope.event {
                    Event::Stopped {
                        reason,
                        successful: false,
                    } => return Err(reason.into()),
                    Event::Rejected { reason, .. } => return Err(reason.into()),
                    _ => {}
                },
                Err(TryRecvError::Disconnected) => {
                    return Err("worker supervisor disconnected".into());
                }
                Err(TryRecvError::Empty) => {}
            }
            if Instant::now() >= deadline {
                return Err("worker operation deadline exceeded; state unknown".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn ready(&mut self, controls: &mut Controls) -> Result<Hello> {
        let Event::Ready { hello } = self.wait(
            |e| matches!(e, Event::Ready { .. }),
            Duration::from_secs(15),
            controls,
        )?
        else {
            unreachable!()
        };
        self.identity = Some(hello.identity.clone());
        self.hello = Some(hello.clone());
        Ok(hello)
    }
    fn call(
        &mut self,
        operation: &str,
        arguments: Value,
        next: Option<Identity>,
        controls: &mut Controls,
    ) -> Result<Value> {
        self.sequence += 1;
        let id = self.sequence.to_string();
        let request = Request {
            request_id: id.clone(),
            identity: next
                .clone()
                .or(self.identity.clone())
                .ok_or("worker not ready")?,
            operation: operation.into(),
            arguments,
            timeout_ms: if operation == "observe" { 30000 } else { 10000 },
        };
        if let Some(identity) = next {
            self.send(&Control::ResetGeneration(request))?;
            self.identity = Some(identity);
        } else {
            self.send(&Control::Request(request))?;
        }
        let event = self.wait(
            |e| matches!(e,Event::Completed{request_id,..} if request_id==&id),
            Duration::from_secs(if operation == "observe" { 32 } else { 12 }),
            controls,
        )?;
        let Event::Completed {
            outcome, detail, ..
        } = event
        else {
            unreachable!()
        };
        if outcome != Outcome::Success {
            return Err(format!("{operation}: {outcome:?}: {detail}").into());
        }
        Ok(detail)
    }
    fn stop(&mut self, controls: &mut Controls) -> Result<Value> {
        self.send(&Control::Stop)?;
        self.input.take();
        let event = self.wait(
            |e| matches!(e, Event::Stopped { .. }),
            // The kill lands at grace plus terminate; keep the old 3 s margin.
            Duration::from_nanos(crate::supervision::GRACE_NS + crate::supervision::TERM_NS)
                + Duration::from_secs(3),
            controls,
        )?;
        let Event::Stopped { successful, reason } = event else {
            unreachable!()
        };
        if !successful {
            return Err(format!("owned stop failed: {reason}").into());
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(status) = self.process.try_wait()? {
                if !status.success() {
                    return Err("supervisor stop exited unsuccessfully".into());
                }
                break;
            }
            owner(controls)?;
            if Instant::now() > deadline {
                return Err("supervisor stop not reaped".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        let record: Value = serde_json::from_reader(File::open(
            self.exit_record
                .as_ref()
                .ok_or("missing native exit record path")?,
        )?)?;
        Ok(record)
    }
}

fn program_exit(record: Value) -> Result<Value> {
    let code = record["exit_code"]
        .as_i64()
        .ok_or("missing selected program exit code")?;
    let requested = record["graceful_requested"]
        .as_bool()
        .ok_or("missing selected program stop disposition")?;
    // A selected command can finish independently, successfully or otherwise.
    // Requested interruption has two ordinary Unix/Python representations.
    if requested && ![0, -(libc::SIGINT as i64), 128 + libc::SIGINT as i64].contains(&code) {
        return Err(
            format!("selected program did not stop on requested interrupt: {record}").into(),
        );
    }
    Ok(record)
}

fn recorder_exit(record: Value) -> Result<Value> {
    if record["exit_code"] != 0
        || record["graceful_requested"] != true
        || record["inspection_exit_code"] != 0
    {
        return Err(format!("recording not cleanly finalized and inspectable: {record}").into());
    }
    Ok(record)
}

#[derive(Clone, Copy)]
struct WorkerHandle(usize);

struct Core {
    root: PathBuf,
    directory: PathBuf,
    selected: Selection,
    identity: Identity,
    workers: Vec<Worker>,
    observer: Option<WorkerHandle>,
    harmonic: Option<WorkerHandle>,
    program: Option<WorkerHandle>,
    program_exit: Value,
    recorder: Option<WorkerHandle>,
    bag: PathBuf,
    bag_generation: Option<u64>,
    controls: Controls,
    journal: File,
    state: String,
    last_request: u64,
    current_request: Option<String>,
    ros_lock: String,
    world: crate::world::WorldDescription,
    partition: String,
    history: Vec<Value>,
    ros_selection: Value,
}
impl Core {
    fn event(&mut self, event: Event) -> Result<()> {
        let envelope = EventEnvelope {
            stamp: Stamp {
                identity: self.identity.clone(),
                origin: "reset_coordinator".into(),
                observed_ns: crate::diagnostics::monotonic_ns()?,
                simulation_ns: None,
            },
            event,
        };
        let mut frame = serde_json::to_vec(&envelope)?;
        frame.push(b'\n');
        if frame.len() > crate::protocol::MAX_FRAME_BYTES {
            return Err("coordinator observation exceeds bounded control channel; inspect retained native evidence".into());
        }
        self.journal.write_all(&frame)?;
        self.journal.flush()?;
        let mut stdout = io::stdout().lock();
        stdout.write_all(&frame)?;
        stdout.flush()?;
        Ok(())
    }
    fn stage(&mut self, name: &str) -> Result<()> {
        self.state = name.into();
        self.event(Event::Diagnostic {
            reason: name.into(),
        })
    }
    fn ros_environment(&self) -> BTreeMap<String, String> {
        let runtime = &self.selected.runtime;
        let p = &runtime.runtime_prefix;
        let mut environment = BTreeMap::from([
            (
                "PATH".into(),
                format!("{}:/usr/bin:/bin", p.join("bin").display()),
            ),
            ("AMENT_PREFIX_PATH".into(), p.to_string_lossy().into()),
            (
                "DYLD_LIBRARY_PATH".into(),
                p.join("lib").to_string_lossy().into(),
            ),
            ("ROS_DOMAIN_ID".into(), runtime.domain.to_string()),
            ("ROS_DISTRO".into(), "jazzy".into()),
            (
                "ROS_AUTOMATIC_DISCOVERY_RANGE".into(),
                runtime.discovery.range.clone(),
            ),
            ("RMW_IMPLEMENTATION".into(), "rmw_fastrtps_cpp".into()),
            ("SKIP_DEFAULT_XML".into(), "1".into()),
            ("PYTHONUNBUFFERED".into(), "1".into()),
            (
                "ROS_LOG_DIR".into(),
                self.directory.join("ros-logs").to_string_lossy().into(),
            ),
        ]);
        if !runtime.discovery.static_peers.is_empty() {
            environment.insert(
                "ROS_STATIC_PEERS".into(),
                runtime.discovery.static_peers.join(";"),
            );
        }
        environment
    }
    fn add(
        &mut self,
        spec: LaunchSpec,
        label: &str,
        exit: Option<PathBuf>,
    ) -> Result<WorkerHandle> {
        let path = self.directory.join(format!("{label}.launch.json"));
        save(&path, &crate::diagnostics::public_launch(&spec))?;
        let mut worker = Worker::private(&spec, &self.directory.join(label))?;
        worker.exit_record = exit;
        self.workers.push(worker);
        let index = self.workers.len() - 1;
        self.workers[index].ready(&mut self.controls)?;
        Ok(WorkerHandle(index))
    }
    fn ros_process(
        &mut self,
        role: &str,
        command: Vec<String>,
        bag: Option<&Path>,
    ) -> Result<WorkerHandle> {
        let generation = self.identity.run.as_ref().unwrap().generation;
        let label = format!("{role}-g{generation}");
        let exit = self.directory.join(format!("{label}.exit.json"));
        // Execution data crosses only private launch pipes. The complete JSON
        // argv payload is explicitly redacted from durable supervisor metadata.
        let config = json!({"identity":self.identity,"role":role,"command":command,"bag":bag,
            "exit_record":exit,"runtime_lock_sha256":self.ros_lock});
        self.add(
            LaunchSpec {
                identity: self.identity.clone(),
                role: role.into(),
                required_operations: ["status".into()].into(),
                executable: self.selected.runtime.runtime_prefix.join("bin/python"),
                args: vec![
                    "-I".into(),
                    "-B".into(),
                    crate::assets::RuntimeAssets::resolve(Some(&self.root))?
                        .file("workers/reset/process.py")?
                        .to_string_lossy()
                        .into(),
                    config.to_string(),
                ],
                secret_argument_indices: [3].into(),
                cwd: self.root.clone(),
                environment: self.ros_environment(),
                runtime_lock_sha256: self.ros_lock.clone(),
                closure: NativeClosure::Ros,
                launch: None,
            },
            &label,
            Some(exit),
        )
    }
    fn start(&mut self) -> Result<Value> {
        if self.program.is_some() || self.recorder.is_some() || !self.program_exit.is_null() {
            return Err("reset before starting another selected program or recorder".into());
        }
        let generation = self.identity.run.as_ref().unwrap().generation;
        self.bag = self.directory.join(format!("bag-g{generation}"));
        self.bag_generation = (!self.selected.record_topics.is_empty()).then_some(generation);
        let mut command = vec![
            self.selected
                .runtime
                .runtime_prefix
                .join("bin/python")
                .to_string_lossy()
                .into(),
            "-I".into(),
            "-B".into(),
            "-c".into(),
            "from ros2cli.cli import main; main()".into(),
            "bag".into(),
            "record".into(),
            "--storage".into(),
            "sqlite3".into(),
            "--disable-keyboard-controls".into(),
            "--max-cache-size".into(),
            "0".into(),
            "--output".into(),
            self.bag.to_string_lossy().into(),
            "--topics".into(),
        ];
        command.extend(self.selected.record_topics.clone());
        let bag = self.bag.clone();
        if !self.selected.record_topics.is_empty() {
            self.recorder = Some(self.ros_process("recorder", command, Some(&bag))?);
        }
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let world = self.workers[harmonic.0].call("resume", json!({}), None, &mut self.controls)?;
        self.stage("running")?;
        Ok(
            json!({"bag":self.bag_generation.map(|_|&self.bag),"world":world,"identity":self.identity,"programs_stopped":self.programs_stopped(),"program_exit":self.program_exit,"scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    fn poll_program(&mut self) -> Result<()> {
        let Some(handle) = self.program else {
            return Ok(());
        };
        let worker = &mut self.workers[handle.0];
        if self.program_exit.is_null()
            && let Some(path) = worker.exit_record.as_ref().filter(|path| path.exists())
        {
            // The adapter retains its original ownership lease until reset/stop.
            // Merely observing a terminal child cannot consume owner controls or
            // synchronously block the coordinator in a new shutdown operation.
            self.program_exit = program_exit(serde_json::from_reader(File::open(path)?)?)?;
            self.event(Event::Diagnostic {
                reason: format!("selected program finished: {}", self.program_exit),
            })?;
        }
        Ok(())
    }
    fn programs_stopped(&self) -> bool {
        self.program.is_none() || !self.program_exit.is_null()
    }
    fn scope(&mut self) -> Result<Value> {
        let observer = self.observer.ok_or("ROS observer unavailable")?;
        let graph = self.workers[observer.0].call("graph", json!({}), None, &mut self.controls)?;
        let shared: Vec<_> = graph["topics"]
            .as_array()
            .ok_or("invalid graph")?
            .iter()
            .filter(|topic| {
                self.selected
                    .scope_topics
                    .iter()
                    .any(|s| topic["name"] == *s)
                    && topic["publishers"]
                        .as_array()
                        .is_some_and(|p| !p.is_empty())
            })
            .cloned()
            .collect();
        Ok(
            json!({"publishers":shared,"ownership":"external_or_unknown; discovery never grants process ownership",
            "continuing_influence":"external DDS packets remain possible across reset; run generation does not filter them",
            "isolation":"select a separate ROS domain or scoped namespace to isolate traffic"}),
        )
    }
    fn scene_connection(&self) -> Value {
        json!({"partition":self.partition,"world":self.world.world,"harmonic_prefix":self.selected.harmonic_prefix,
            "harmonic_native":self.selected.harmonic_native,"world_path":self.world.world_path,
            "world_sha256":self.world.world_sha256,"identity":self.identity,"initial_state":self.world.initial_state,
            "ros_selection":self.ros_selection})
    }
    fn recording(&self) -> Value {
        json!({"active":self.recorder.is_some(),"bag":if self.recorder.is_some(){Some(&self.bag)}else{None},
            "historical_bag":if self.recorder.is_none(){self.bag_generation.map(|generation|json!({"path":self.bag,"generation":generation,"historical":true}))}else{None},
            "generation":self.identity.run.as_ref().map(|r|r.generation),"format":"sqlite3","topics":self.selected.record_topics})
    }
    fn set_paused(&mut self, paused: bool) -> Result<Value> {
        self.poll_program()?;
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let operation = if paused { "pause" } else { "resume" };
        let world =
            self.workers[harmonic.0].call(operation, json!({}), None, &mut self.controls)?;
        let expected = if paused { "paused" } else { "running" };
        if world["state"] != expected {
            return Err("simulation control not observed in requested state".into());
        }
        self.stage(expected)?;
        Ok(
            json!({"identity":self.identity,"world":world,"programs_stopped":self.programs_stopped(),"program_exit":self.program_exit,
            "recorder_stopped":self.recorder.is_none(),"scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    fn observe(&mut self) -> Result<Value> {
        self.poll_program()?;
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let world =
            self.workers[harmonic.0].call("observe", json!({}), None, &mut self.controls)?;
        let scope = self.scope()?;
        Ok(
            json!({"identity":self.identity,"state":self.state,"world":world,"scope":scope,"bag":self.bag_generation.map(|_|&self.bag),"bag_generation":self.bag_generation,
            "programs_stopped":self.programs_stopped(),"program_exit":self.program_exit,"recorder_stopped":self.recorder.is_none(),
            "scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    fn reset(&mut self, arguments: &Value) -> Result<Value> {
        let scope = self.scope()?;
        if !scope["publishers"].as_array().unwrap().is_empty()
            && arguments["confirm_external"] != true
        {
            return Ok(
                json!({"confirmation_required":true,"scope":scope,"identity":self.identity}),
            );
        }
        self.stage("stopping_programs")?;
        let program = if let Some(index) = self.program {
            let record = program_exit(self.workers[index.0].stop(&mut self.controls)?)?;
            self.program = None;
            record
        } else {
            self.program_exit.take()
        };
        self.stage("stopping_recorder")?;
        let recorder = if let Some(index) = self.recorder {
            let record = recorder_exit(self.workers[index.0].stop(&mut self.controls)?)?;
            self.recorder = None;
            record
        } else {
            Value::Null
        };
        self.retain_history(&program, &recorder)?;
        self.program_exit = Value::Null;
        self.stage("prerequisites_verified")?;
        owner(&mut self.controls)?;
        let previous = self.identity.clone();
        let run = self.identity.run.as_mut().unwrap();
        run.generation = run
            .generation
            .checked_add(1)
            .ok_or("run generation exhausted")?;
        self.event(Event::Invalidated {
            identity: previous,
            reason: "program and recorder stops verified; prior run data is historical".into(),
        })?;
        while let Some(control) = self.controls.deferred.pop_front() {
            if let Control::Request(request) = control {
                self.event(Event::Completed {
                    request_id: request.request_id,
                    outcome: Outcome::Cancelled,
                    detail: json!("reset invalidated pending old-generation command"),
                })?;
            }
        }
        self.stage("resetting_world")?;
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let world = self.workers[harmonic.0].call(
            "reset_world",
            json!({}),
            Some(self.identity.clone()),
            &mut self.controls,
        )?;
        if world["state"] != "paused" || world["simulation_ns"] != 0 {
            return Err("world reset not observed paused at zero".into());
        }
        self.stage("paused")?;
        let scope = self.scope()?;
        Ok(
            json!({"identity":self.identity,"world":world,"programs_stopped":true,"program_exit":program,
            "recorder":recorder["bag"],"scope":scope,"external_confirmation":arguments["confirm_external"],
            "scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    fn run(&mut self) -> Result<()> {
        self.start()?;
        self.event(Event::Ready {
            hello: Hello {
                major: 1,
                minor: 0,
                role: "reset_coordinator".into(),
                identity: self.identity.clone(),
                operations: [
                    "observe".into(),
                    "reset".into(),
                    "start".into(),
                    "pause".into(),
                    "resume".into(),
                ]
                .into(),
                dependencies: BTreeMap::from([
                    ("runtime_lock_sha256".into(), self.ros_lock.clone()),
                    ("world".into(), self.world.world.clone()),
                    ("partition".into(), self.partition.clone()),
                    (
                        "harmonic_prefix".into(),
                        self.selected.harmonic_prefix.to_string_lossy().into(),
                    ),
                    (
                        "harmonic_native".into(),
                        self.selected.harmonic_native.to_string_lossy().into(),
                    ),
                    (
                        "world_path".into(),
                        self.world.world_path.to_string_lossy().into(),
                    ),
                    ("world_sha256".into(), self.world.world_sha256.clone()),
                ]),
            },
        })?;
        loop {
            self.poll_program()?;
            for handle in [self.observer, self.harmonic, self.program, self.recorder]
                .into_iter()
                .flatten()
            {
                if self.workers[handle.0].process.try_wait()?.is_some() {
                    return Err("active native role exited; dependent run data invalidated".into());
                }
            }
            let control = if let Some(value) = self.controls.deferred.pop_front() {
                Some(value)
            } else {
                match self
                    .controls
                    .receiver
                    .recv_timeout(Duration::from_millis(100))
                {
                    Ok(value) => value,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => return Err("application owner disconnected".into()),
                }
            };
            let Some(control) = control else {
                return Err("application owner disconnected".into());
            };
            if matches!(control, Control::Stop) {
                return self.shutdown();
            }
            let Control::Request(request) = control else {
                return Err("coordinator accepts requests and stop only".into());
            };
            let number = request.request_id.parse::<u64>().unwrap_or(0);
            if request.identity != self.identity || number <= self.last_request {
                self.event(Event::Rejected {
                    request_id: request.request_id,
                    reason: "stale identity or reused request ID".into(),
                })?;
                continue;
            }
            if !(1..=60_000).contains(&request.timeout_ms) || !request.arguments.is_object() {
                self.event(Event::Rejected {
                    request_id: request.request_id,
                    reason: "invalid bounded request".into(),
                })?;
                continue;
            }
            if ["pause", "resume"].contains(&request.operation.as_str())
                && request
                    .arguments
                    .as_object()
                    .is_some_and(|args| !args.is_empty())
            {
                self.event(Event::Rejected {
                    request_id: request.request_id,
                    reason: "pause/resume accept empty arguments only".into(),
                })?;
                continue;
            }
            self.controls.deadline =
                Some(Instant::now() + Duration::from_millis(request.timeout_ms));
            self.last_request = number;
            self.current_request = Some(request.request_id.clone());
            self.event(Event::Acknowledged {
                request_id: request.request_id.clone(),
            })?;
            if request.operation == "start"
                && (self.program.is_some()
                    || self.recorder.is_some()
                    || !self.program_exit.is_null())
            {
                self.event(Event::Completed {
                    request_id: request.request_id,
                    outcome: Outcome::Failure,
                    detail: json!({"cause":"reset before starting another selected program or recorder","state":self.state,"program_exit":self.program_exit}),
                })?;
                self.current_request = None;
                self.controls.deadline = None;
                continue;
            }
            let detail = match request.operation.as_str() {
                "observe" => self.observe()?,
                "reset" => self.reset(&request.arguments)?,
                "start" => self.start()?,
                "pause" => self.set_paused(true)?,
                "resume" => self.set_paused(false)?,
                _ => return Err("unsupported reset coordinator operation".into()),
            };
            let outcome = if detail["confirmation_required"] == true {
                Outcome::Failure
            } else {
                Outcome::Success
            };
            self.event(Event::Completed {
                request_id: request.request_id,
                outcome,
                detail,
            })?;
            self.current_request = None;
            self.controls.deadline = None;
        }
    }
    fn retain_history(&mut self, program: &Value, recorder: &Value) -> Result<()> {
        let path = self.directory.join(format!(
            "history-g{}.json",
            self.identity.run.as_ref().unwrap().generation
        ));
        save(
            &path,
            &json!({"identity":self.identity,"program_exit":program,"recording":recorder,"historical":true}),
        )?;
        self.history.push(
            json!({"identity":self.identity,"evidence":path,"bag":recorder["bag"]["path"],
            "messages":recorder["bag"]["messages"],"program_exit":program,"historical":true}),
        );
        if self.history.len() > 32 {
            self.history.remove(0);
        }
        Ok(())
    }
    fn shutdown(&mut self) -> Result<()> {
        let program = if let Some(index) = self.program.take() {
            program_exit(self.workers[index.0].stop(&mut self.controls)?)?
        } else {
            self.program_exit.take()
        };
        let recorder = if let Some(index) = self.recorder.take() {
            recorder_exit(self.workers[index.0].stop(&mut self.controls)?)?
        } else {
            Value::Null
        };
        self.retain_history(&program, &recorder)?;
        for handle in [self.observer, self.harmonic].into_iter().flatten() {
            self.workers[handle.0].send(&Control::Stop)?;
        }
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        // Close every independent ownership lease before waiting. No direct signals:
        // the shared authorities issue the one graceful attempt for each tree.
        for worker in &mut self.workers {
            worker.input.take();
        }
        // The kill, its 2 s post-kill observation and a 2 s margin.
        let deadline = Instant::now()
            + Duration::from_nanos(crate::supervision::GRACE_NS + crate::supervision::TERM_NS)
            + Duration::from_secs(4);
        loop {
            let mut alive = false;
            for worker in &mut self.workers {
                if worker.process.try_wait()?.is_none() {
                    alive = true;
                }
            }
            if !alive {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err("owned supervisors did not finish cleanup within bound".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// `reset-run <configuration.json> <runtime.json> <harmonic-native>
/// <new-evidence-directory>`: the simulation configuration, the runtime
/// selection the window has selected, and the Harmonic native binary named
/// by the window's startup (#189).
pub fn run(
    configuration: &Path,
    runtime: &Path,
    harmonic_native: &Path,
    directory: &Path,
) -> Result<()> {
    run_with_repository(configuration, runtime, harmonic_native, directory, None)
}
pub fn run_with_repository(
    configuration: &Path,
    runtime: &Path,
    harmonic_native: &Path,
    directory: &Path,
    repository: Option<&Path>,
) -> Result<()> {
    let assets = crate::assets::RuntimeAssets::resolve(repository)?;
    let root = assets.root().to_owned();
    let selected = read_configuration(configuration, runtime, harmonic_native)?;
    let prefix = &selected.runtime.runtime_prefix;
    // `ros2 bag record` imports rosbag2_py; a prefix without it would fail
    // with a traceback inside the recorder worker instead of here.
    let has_rosbag2 = fs::read_dir(prefix.join("conda-meta")).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().contains("rosbag2-py-"))
    });
    if !selected.record_topics.is_empty() && !has_rosbag2 {
        return Err(format!(
            "simulation configuration {} records topics, and the runtime {} lacks the package ros-jazzy-rosbag2",
            configuration.display(),
            prefix.display()
        )
        .into());
    }
    let world = crate::world::describe(
        &selected.world,
        selected.world_name.as_deref(),
        selected.initial_state.clone(),
    )
    .map_err(io::Error::other)?;
    fs::DirBuilder::new().mode(0o700).create(directory)?;
    let directory = fs::canonicalize(directory)?;
    save(&directory.join("world.json"), &world)?;
    save(&directory.join("selection.json"), &selected)?;
    let validation = Command::new(prefix.join("bin/python"))
        .args(["-I", "-B"])
        .arg(assets.file("scripts/check-recorder-inputs.py")?)
        .arg("--prefix")
        .arg(prefix)
        .arg("--lock")
        .arg(&selected.runtime.runtime_lock)
        .output()?;
    save(
        &directory.join("recorder-input-verification.json"),
        &json!({"status":validation.status.code(),"stdout":String::from_utf8_lossy(&validation.stdout),"stderr":String::from_utf8_lossy(&validation.stderr)}),
    )?;
    if !validation.status.success() {
        return Err("recorder extension provenance validation failed".into());
    }
    let (tx, owner) = mpsc::sync_channel(64);
    thread::spawn(move || {
        let mut reader = BufReader::new(io::stdin());
        while let Ok(Some(line)) = read_frame(&mut reader) {
            let Ok(value) = serde_json::from_slice(&line) else {
                break;
            };
            if tx.send(Some(value)).is_err() {
                return;
            }
        }
        let _ = tx.send(None);
    });
    // The observer runs in the selected runtime: its lock and the workspace
    // overlays, not the repository's recorder lock.
    let observer_selection = directory.join("context-selection.json");
    let mut observer = selected.runtime.clone();
    observer.run = None;
    save(&observer_selection, &observer)?;
    let mut core = Core {
        identity: Identity {
            context_id: "initializing".into(),
            context_generation: selected.runtime.context_generation,
            run: Some(RunIdentity {
                id: configuration
                    .file_stem()
                    .ok_or("simulation configuration file has no name")?
                    .to_string_lossy()
                    .into(),
                generation: 1,
            }),
        },
        ros_lock: digest(&selected.runtime.runtime_lock)?,
        world,
        partition: format!(
            "rosm-reset-{}-{}",
            std::process::id(),
            crate::diagnostics::monotonic_ns()?
        ),
        history: vec![],
        ros_selection: Value::Null,
        root: root.clone(),
        directory: directory.clone(),
        selected,
        workers: vec![],
        observer: None,
        harmonic: None,
        program: None,
        program_exit: Value::Null,
        recorder: None,
        bag: PathBuf::new(),
        bag_generation: None,
        controls: Controls {
            receiver: owner,
            deferred: VecDeque::new(),
            deadline: None,
        },
        journal: File::create(directory.join("reset.jsonl"))?,
        state: "initializing".into(),
        last_request: 0,
        current_request: None,
    };
    let result = (|| -> Result<()> {
        let observer = WorkerHandle(core.workers.len());
        core.observer = Some(observer);
        core.workers.push(Worker::spawn(
            "ros-context",
            &observer_selection,
            &directory.join("context"),
            &root,
        )?);
        let hello = core.workers[observer.0].ready(&mut core.controls)?;
        core.identity.context_id = hello.identity.context_id;
        let context_record: Value =
            serde_json::from_reader(File::open(directory.join("context/context.json"))?)?;
        core.ros_selection = context_record["selection"].clone();
        let prefix = &core.selected.harmonic_prefix;
        let path = directory.join("harmonic.launch.json");
        let spec = LaunchSpec {
            identity: core.identity.clone(),
            role: "harmonic".into(),
            required_operations: [
                "observe".into(),
                "pause".into(),
                "resume".into(),
                "reset_world".into(),
            ]
            .into(),
            executable: prefix.join("bin/python3.12"),
            args: vec![
                assets
                    .file("workers/harmonic/worker.py")?
                    .to_string_lossy()
                    .into(),
                path.to_string_lossy().into(),
                core.selected.harmonic_native.to_string_lossy().into(),
                core.world.world_path.to_string_lossy().into(),
                directory.join("world.json").to_string_lossy().into(),
            ],
            secret_argument_indices: Default::default(),
            cwd: root.clone(),
            runtime_lock_sha256: digest(&root.join("runtime-inputs/harmonic/pixi.lock"))?,
            closure: NativeClosure::Harmonic,
            launch: None,
            environment: BTreeMap::from([
                (
                    "PATH".into(),
                    format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
                ),
                ("CONDA_PREFIX".into(), prefix.to_string_lossy().into()),
                ("GZ_PARTITION".into(), core.partition.clone()),
                ("GZ_IP".into(), "127.0.0.1".into()),
                ("PYTHONUNBUFFERED".into(), "1".into()),
                ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
            ]),
        };
        let harmonic = core.add(spec, "harmonic", None)?;
        core.harmonic = Some(harmonic);
        let hello = core.workers[harmonic.0]
            .hello
            .as_ref()
            .ok_or("missing harmonic handshake")?;
        if hello.dependencies.get("world") != Some(&core.world.world)
            || hello.dependencies.get("world_sha256") != Some(&core.world.world_sha256)
            || hello.dependencies.get("partition") != Some(&core.partition)
        {
            return Err("native world handshake does not match selected connection".into());
        }
        core.workers[harmonic.0].call("observe", json!({}), None, &mut core.controls)?;
        core.run()
    })();
    if let Err(error) = &result {
        let _ = core.stage("failed_unknown");
        let _ = core.event(Event::Invalidated {
            identity: core.identity.clone(),
            reason: error.to_string(),
        });
        if let Some(request_id) = core.current_request.take() {
            let _ = core.event(Event::Completed {
                request_id,
                outcome: Outcome::Failure,
                detail: json!({"state":"unknown","cause":error.to_string()}),
            });
        }
    }
    let cleanup = core.close();
    let result = result.and(cleanup);
    let _ = core.event(Event::Stopped {
        reason: result
            .as_ref()
            .err()
            .map_or("requested stop".into(), |e| e.to_string()),
        successful: result.is_ok(),
    });
    result
}
