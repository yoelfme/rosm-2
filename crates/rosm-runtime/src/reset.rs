//! Bounded real-worker reset. Each role has an independent supervisor lease;
//! coordinator loss closes all leases without overlapping process ownership.
use crate::protocol::{
    Control, Event, EventEnvelope, Hello, Identity, Outcome, Request, RunIdentity, Stamp,
    read_frame,
};
use crate::supervision::{LaunchSpec, NativeClosure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The environment of the Harmonic worker and the gz server it starts (#199,
/// spec #182), one function of the two prefixes, the workspace and the
/// partition; nothing ambient. The rule is the table in
/// docs/development/ros-contexts.md, which a drift test compares with this.
/// `GZ_SIM_RESOURCE_PATH` lists the Harmonic prefix's worlds folder (it has no
/// models folder) and every `<ros_prefix>/share/<package>/models` that exists,
/// sorted: #198 showed `share` alone does not resolve `model://turtlebot3_burger`;
/// the configuration's resolved `resource_paths` follow those defaults (#200).
pub fn server_environment(
    harmonic_prefix: &Path,
    ros_prefix: &Path,
    workspace: &Path,
    partition: &str,
    resource_paths: &[PathBuf],
) -> BTreeMap<String, String> {
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let mut resources = vec![text(harmonic_prefix.join("share/gz/gz-sim8/worlds"))];
    let mut packages: Vec<PathBuf> = fs::read_dir(ros_prefix.join("share"))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path().join("models"))
                .filter(|models| models.is_dir())
                .collect()
        })
        .unwrap_or_default();
    packages.sort();
    resources.extend(packages.into_iter().map(text));
    resources.extend(resource_paths.iter().cloned().map(text));
    BTreeMap::from([
        (
            "PATH".into(),
            format!("{}:/usr/bin:/bin", harmonic_prefix.join("bin").display()),
        ),
        ("CONDA_PREFIX".into(), text(harmonic_prefix.to_path_buf())),
        ("GZ_PARTITION".into(), partition.into()),
        ("GZ_IP".into(), "127.0.0.1".into()),
        ("PYTHONUNBUFFERED".into(), "1".into()),
        ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
        ("GZ_SIM_RESOURCE_PATH".into(), resources.join(":")),
        (
            "OGRE2_RESOURCE_PATH".into(),
            text(harmonic_prefix.join("lib/OGRE-Next")),
        ),
        (
            "GZ_RENDERING_RESOURCE_PATH".into(),
            text(harmonic_prefix.join("share/gz/gz-rendering8")),
        ),
        // The ROS prefix's lib folder holds the ROS system plugins, such as
        // gz_ros2_control (#325).
        (
            "GZ_SIM_SYSTEM_PLUGIN_PATH".into(),
            format!(
                "{}:{}",
                harmonic_prefix.join("lib/gz-sim-8/plugins").display(),
                ros_prefix.join("lib").display()
            ),
        ),
        ("HOME".into(), text(workspace.join(".rosm/home"))),
    ])
}

/// The variables of the simulation's ROS context that the server gets
/// beside every `ROS_*` variable (#325); not `PATH`, `DYLD_LIBRARY_PATH` or
/// `HOME`, which stay the server's own.
pub const ROS_SERVER_VARIABLES: [&str; 3] = [
    "AMENT_PREFIX_PATH",
    "RMW_IMPLEMENTATION",
    "SKIP_DEFAULT_XML",
];

/// A simulation configuration v2 as written (#189, spec #181). A `world` or
/// `harmonic_prefix` that is not absolute resolves against the file's folder.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    #[allow(dead_code)]
    version: serde_json::Number,
    world: PathBuf,
    #[serde(default)]
    world_name: Option<String>,
    #[serde(default)]
    initial_state: Option<Vec<crate::world::InitialPose>>,
    scope_topics: Vec<String>,
    record_topics: Vec<String>,
    #[serde(default)]
    harmonic_prefix: Option<PathBuf>,
    /// Models spawned after observe and folders appended to
    /// `GZ_SIM_RESOURCE_PATH` (#200, spec #182); relative paths resolve
    /// against the file's folder.
    #[serde(default)]
    models: Vec<crate::world::Model>,
    #[serde(default)]
    resource_paths: Vec<PathBuf>,
    /// The typed bridge's mapping set (#191), carried as written: the window
    /// validates it with the bridge crate, which builds on this crate.
    #[serde(default)]
    bridge: Option<Value>,
    #[serde(default)]
    helpers: Vec<Helper>,
}
/// A process the simulation lease owns beside the world (#201, spec #182),
/// such as robot_state_publisher: no handshake, started with the world under
/// the context a program beside the simulation gets, its exit evidence.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Helper {
    pub name: String,
    pub argv: Vec<String>,
    /// The full node name the helper is expected to take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The start order (#325): after a helper exits, or after a model is spawned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<crate::simulation_v3::After>,
}
/// The diagnostic a helper's own exit raises (#201), quoted in
/// `docs/development/reset.md`.
pub fn helper_exit(label: &str, code: i64) -> String {
    format!("helper {label} exited with code {code}")
}
/// The diagnostic of a helper that starts by its `after` (#325).
pub fn helper_started(label: &str, cause: &str) -> String {
    format!("helper {label} started after {cause}")
}
/// The diagnostic of a helper whose predecessor failed (#325): the chain stops.
pub fn helper_not_started(label: &str, cause: &str) -> String {
    format!("helper {label} did not start: {cause}")
}
/// The operations the Harmonic worker must advertise, each described in
/// `docs/development/harmonic.md`.
pub const HARMONIC_OPERATIONS: [&str; 6] = [
    "observe",
    "pause",
    "resume",
    "reset_world",
    "spawn",
    "remove",
];
/// The fields of a v2 configuration, in the order of the field table in
/// `docs/development/reset.md`.
pub const FIELDS: [&str; 11] = [
    "version",
    "world",
    "world_name",
    "initial_state",
    "scope_topics",
    "record_topics",
    "harmonic_prefix",
    "models",
    "helpers",
    "resource_paths",
    "bridge",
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
    models: Vec<crate::world::Model>,
    resource_paths: Vec<PathBuf>,
    bridge: Option<Value>,
    helpers: Vec<Helper>,
}

/// Each helper has a name and an argv, the names are distinct and a `node`
/// is a full ROS node name; the refusal names the helper.
fn check_helpers(helpers: &[Value], models: &[Value]) -> Result<()> {
    let mut names = Vec::new();
    for (index, helper) in helpers.iter().enumerate() {
        let name = match helper["name"].as_str() {
            Some(name) if !name.is_empty() => name,
            _ => return Err(format!("helpers[{index}] has no name").into()),
        };
        // The name becomes the `processes/{name}-g{N}` folder.
        if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(format!(
                "helper {name} must contain only ASCII letters, digits and underscores"
            )
            .into());
        }
        if helper["argv"].as_array().is_none_or(|argv| argv.is_empty()) {
            return Err(format!("helper {name} has no argv").into());
        }
        if names.contains(&name) {
            return Err(format!("helper {name} is declared twice").into());
        }
        names.push(name);
        if let Some(node) = helper["node"].as_str() {
            let segment = |s: &str| {
                s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            };
            if !node.starts_with('/') || !node[1..].split('/').all(segment) {
                return Err(format!("helper {name} node {node} is not a ROS node name").into());
            }
        }
        let after = &helper["after"];
        if after.is_null() {
            continue;
        }
        let on = after["on"].as_str().unwrap_or_default();
        match (after["helper"].as_str(), after["model"].as_str()) {
            // `names` holds only the helpers before this one: no self, no cycle.
            (Some(other), None) if !names[..names.len() - 1].contains(&other) => {
                return Err(format!(
                    "helper {name} after helper {other}: no helper of that name is declared before it"
                )
                .into());
            }
            (Some(other), None) if on != "exit" => {
                return Err(
                    format!("helper {name} after helper {other} must wait for on: exit").into(),
                );
            }
            (None, Some(model)) if !models.iter().any(|m| m["name"] == model) => {
                return Err(format!(
                    "helper {name} after model {model}: no model of that name is declared"
                )
                .into());
            }
            (None, Some(model)) if on != "spawned" => {
                return Err(
                    format!("helper {name} after model {model} must wait for on: spawned").into(),
                );
            }
            (Some(_), None) | (None, Some(_)) => {}
            _ => {
                return Err(
                    format!("helper {name} after must name one helper or one model").into(),
                );
            }
        }
    }
    Ok(())
}

/// Each model has a name, a source and a pose of seven finite numbers; the
/// refusal names the model by index like a helper's (#200).
fn check_models(models: &[Value]) -> Result<()> {
    for (index, model) in models.iter().enumerate() {
        if model["name"].as_str().is_none() {
            return Err(format!("models[{index}] has no name").into());
        }
        if model["source"].as_str().is_none() {
            return Err(format!("models[{index}] has no source").into());
        }
        let finite = |values: &Value, count: usize| {
            values.as_array().is_some_and(|values| {
                values.len() == count
                    && values
                        .iter()
                        .all(|v| v.as_f64().is_some_and(f64::is_finite))
            })
        };
        if !finite(&model["pose"]["position"], 3) || !finite(&model["pose"]["orientation"], 4) {
            return Err(format!("models[{index}] pose must contain seven finite values").into());
        }
    }
    Ok(())
}

/// A configuration file as a JSON value of the v2 shape (#321): a
/// `*.sim.yaml` file is read as version 3, any other file as JSON. The
/// window reads the same value. A v3 value carries `version: 3`.
pub fn read_value(file: &Path) -> Result<Value> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if name.ends_with(".sim.yaml") {
        let configuration = crate::simulation_v3::read(&fs::read_to_string(file)?)
            .map_err(|e| format!("simulation configuration: {e}"))?;
        return Ok(serde_json::to_value(configuration)?);
    }
    let value: Value = serde_json::from_reader(File::open(file)?)?;
    if value.get("version").and_then(Value::as_f64) == Some(3.0) {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        return Err(format!(
            "simulation configuration version 3 is YAML; name the file {stem}.sim.yaml"
        )
        .into());
    }
    Ok(value)
}

fn read_configuration(file: &Path, runtime: &Path, harmonic_native: &Path) -> Result<Selection> {
    let value = read_value(file)?;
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
        // Version 3 reaches here only from a `*.sim.yaml` file.
        Some(version) if [Some(2.0), Some(3.0)].contains(&version.as_f64()) => {}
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
    if let Some(field) = object.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!("simulation configuration has an unknown field {field}").into());
    }
    if let Some(models) = object.get("models").and_then(Value::as_array) {
        check_models(models)?;
    }
    if let Some(helpers) = object.get("helpers").and_then(Value::as_array) {
        let models = object.get("models").and_then(Value::as_array);
        check_helpers(helpers, models.map_or(&[], Vec::as_slice))?;
    }
    let configuration: Configuration =
        serde_json::from_value(value).map_err(|e| format!("simulation configuration: {e}"))?;
    if configuration.scope_topics.is_empty() {
        return Err("simulation configuration lists no scope_topics".into());
    }
    // The lists reach the recorder's command line after `--topics`: a name
    // without its slash could read as a flag there.
    if let Some(topic) = configuration
        .scope_topics
        .iter()
        .chain(&configuration.record_topics)
        .find(|topic| !topic.starts_with('/'))
    {
        return Err(format!("simulation configuration topic {topic} must start with /").into());
    }
    let mut models = configuration.models;
    for model in &mut models {
        let name = &model.name;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(
                "model name must contain only ASCII letters, digits and underscores".into(),
            );
        }
        if model.source.is_empty() {
            return Err(format!("model {name} lacks a source").into());
        }
        if !model.source.starts_with("model://") {
            model.source = crate::context::anchor(PathBuf::from(&model.source), file)?
                .to_string_lossy()
                .into_owned();
        }
    }
    let mut resource_paths = Vec::new();
    for path in configuration.resource_paths {
        let path = crate::context::anchor(path, file)?;
        if !path.is_dir() {
            return Err(format!("resource path {} does not exist", path.display()).into());
        }
        resource_paths.push(path);
    }
    let runtime = crate::context::Selection::read(runtime)?;
    Ok(Selection {
        world: crate::context::anchor(configuration.world, file)?,
        world_name: configuration.world_name,
        initial_state: configuration.initial_state,
        scope_topics: configuration.scope_topics,
        record_topics: configuration.record_topics,
        harmonic_prefix: match configuration.harmonic_prefix {
            Some(prefix) => crate::context::anchor(prefix, file)?,
            None => runtime.runtime_prefix.clone(),
        },
        harmonic_native: std::path::absolute(harmonic_native)?,
        runtime,
        models,
        resource_paths,
        bridge: configuration.bridge,
        helpers: configuration.helpers,
    })
}

/// How long the coordinator waits for its observer's Ready (#302). Two
/// intervals follow each other: the `ros-context` process first resolves the
/// context, which hashes every conda record of the prefix (31 MB, 13 s in a
/// debug build for the fsm-demo environment, #195), then starts the observer.
/// From that start the supervisor's `STARTUP_BUDGET` (12 s) governs the
/// observer's Hello: a silent observer is stopped there, and its named stop
/// ends this wait at once. This wait governs only the resolution before the
/// start, so it is the resolution allowance plus that budget plus the
/// supervisor's stop of the silent observer, and it never cuts the budget short.
pub const CONTEXT_RESOLUTION: Duration = Duration::from_secs(40);
pub const OBSERVER_READY: Duration = Duration::from_secs(
    CONTEXT_RESOLUTION.as_secs()
        + crate::protocol::STARTUP_BUDGET.as_secs()
        + (crate::supervision::GRACE_NS + crate::supervision::TERM_NS) / 1_000_000_000
        + 3,
);
fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}
/// `save` for a file an earlier reset may have written before it failed
/// non-fatally (#202): an existing file is kept; false says so.
fn save_once(path: &Path, value: &impl Serialize) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    save(path, value)?;
    Ok(true)
}
struct Controls {
    receiver: Receiver<Option<Control>>,
    deferred: VecDeque<Control>,
    deadline: Option<Instant>,
}
/// The first observation of a world: a cold Gazebo server start after a
/// fresh install took more than 30 s (#274). The protocol caps a request at 60 s.
pub const FIRST_OBSERVE_BUDGET: Duration = Duration::from_secs(60);
/// A worker request's budget in seconds. The supervisor times a request out
/// at `timeout_ms`; a spawn's or a remove's own scene wait is 10 s after a
/// reply of up to 2 s (#200).
fn request_budget(operation: &str, first: bool) -> u64 {
    match operation {
        "observe" if first => FIRST_OBSERVE_BUDGET.as_secs(),
        "observe" => 30,
        "spawn" | "remove" => 13,
        _ => 10,
    }
}
/// The request's outer deadline: none for `reset`, whose stages (the helper
/// and recorder stops, each worker call) carry their own bounds and together
/// outlast the largest `timeout_ms` the protocol accepts.
fn request_deadline(operation: &str, timeout_ms: u64) -> Option<Instant> {
    (operation != "reset").then(|| Instant::now() + Duration::from_millis(timeout_ms))
}
/// How long a Reset waits for the recorder to open its bag (#301). Loaded
/// environments opened it 0.5 to 2.8 s after its start, a first load 5.8 s,
/// and first-load imports took up to 11 s (#60).
const RECORDER_OPEN: Duration = Duration::from_secs(30);
/// Wait until the recorder has a bag file or `budget` ends; false at the end.
/// A stop before then interrupts its imports and leaves no bag to finalize.
fn await_bag(
    bag: &Path,
    recorder: &mut Child,
    budget: Duration,
    controls: &mut Controls,
) -> Result<bool> {
    let deadline = Instant::now() + budget;
    loop {
        let opened = fs::read_dir(bag).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.path().extension().is_some_and(|e| e == "db3"))
        });
        if opened {
            return Ok(true);
        }
        if recorder.try_wait()?.is_some() {
            return Err("active native role exited; dependent run data invalidated".into());
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        owner(controls)?;
        thread::sleep(Duration::from_millis(50));
    }
}
/// A failure a worker completed with `fatal: false` (#200), such as a model
/// that did not land: the worker keeps its state and the lease survives.
#[derive(Debug)]
struct NonFatal(String);
impl std::fmt::Display for NonFatal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for NonFatal {}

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
    fn ready(&mut self, budget: Duration, controls: &mut Controls) -> Result<Hello> {
        let Event::Ready { hello } =
            self.wait(|e| matches!(e, Event::Ready { .. }), budget, controls)?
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
        let budget = request_budget(operation, self.sequence == 0);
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
            timeout_ms: budget * 1000,
        };
        if let Some(identity) = next {
            self.send(&Control::ResetGeneration(request))?;
            self.identity = Some(identity);
        } else {
            self.send(&Control::Request(request))?;
        }
        let event = self.wait(
            |e| matches!(e,Event::Completed{request_id,..} if request_id==&id),
            Duration::from_secs(budget + 2),
            controls,
        )?;
        let Event::Completed {
            outcome,
            detail,
            fatal,
            ..
        } = event
        else {
            unreachable!()
        };
        if outcome != Outcome::Success {
            let detail = detail
                .as_str()
                .map_or_else(|| detail.to_string(), str::to_owned);
            let message = format!("{operation}: {outcome:?}: {detail}");
            return Err(if fatal {
                message.into()
            } else {
                Box::new(NonFatal(message))
            });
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

/// Run a bag inspection to its end, or kill it when the owner stops. Its
/// exit code, stderr and, on success, its JSON report (`bag`) are the fields
/// a recorder exit record carries.
fn inspect(command: &mut Command, controls: &mut Controls) -> Result<Value> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let read = |mut source: Box<dyn io::Read + Send>| {
        thread::spawn(move || {
            let mut text = String::new();
            let _ = source.read_to_string(&mut text);
            text
        })
    };
    let stdout = read(Box::new(
        child.stdout.take().ok_or("missing inspection output")?,
    ));
    let stderr = read(Box::new(
        child.stderr.take().ok_or("missing inspection stderr")?,
    ));
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if let Err(error) = owner(controls) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        thread::sleep(Duration::from_millis(5));
    };
    let stdout = stdout
        .join()
        .map_err(|_| "inspection output reader failed")?;
    let stderr = stderr
        .join()
        .map_err(|_| "inspection stderr reader failed")?;
    let code = crate::supervision::exit_code(status);
    Ok(if code == 0 {
        json!({"inspection_exit_code":code,"inspection_stderr":stderr,"bag":serde_json::from_str::<Value>(&stdout)?})
    } else {
        json!({"inspection_exit_code":code,"inspection_stderr":stderr,"inspection_stdout":stdout})
    })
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

/// The bag receipt a reset completion carries: the full one, with each
/// topic's decoded last record, stays in the exit and history files, because
/// one decoded camera frame outgrows a control frame (#250).
fn bag_summary(bag: &Value) -> Value {
    let mut bag = bag.clone();
    if let Some(fields) = bag.as_object_mut() {
        fields.remove("last");
    }
    bag
}

/// The helpers of the simulation lease (#201, spec #182): processes without
/// a handshake, owned beside the workers. Each generation starts every
/// declared helper under the label `{name}-g{generation}` with the launch
/// layout `processes/{label}/{stdout.log,stderr.log,exit.json}` the window
/// reads; an exit is evidence, recorded once, never a lease failure.
#[derive(Default)]
struct Helpers {
    declared: Vec<Helper>,
    directory: PathBuf,
    cwd: PathBuf,
    environment: BTreeMap<String, String>,
    running: Vec<(String, Child)>,
    /// The helpers that wait for a helper's exit (#325), and the generation
    /// they start under.
    pending: Vec<Helper>,
    /// The helpers after a spawned model, which wait for the generation's
    /// first Start (#339): the world opens paused, and a spawner times out.
    on_start: Vec<Helper>,
    generation: u64,
    /// The start-order diagnostics since the coordinator last read them.
    notes: Vec<String>,
}
impl Helpers {
    fn new(
        declared: Vec<Helper>,
        directory: PathBuf,
        cwd: PathBuf,
        environment: BTreeMap<String, String>,
    ) -> Self {
        Self {
            declared,
            directory,
            cwd,
            environment,
            ..Self::default()
        }
    }
    /// Start each helper that waits for nothing. The coordinator spawns
    /// every model before this; `after: {model, on: spawned}` still waits
    /// for the first Start (#339).
    fn start(&mut self, generation: u64) -> Result<()> {
        self.generation = generation;
        self.pending.clear();
        self.on_start.clear();
        for helper in self.declared.clone() {
            match helper.after.as_ref().map(|a| (&a.helper, &a.model)) {
                Some((Some(_), _)) => self.pending.push(helper),
                Some((None, Some(_))) => self.on_start.push(helper),
                _ => self.launch(&helper)?,
            }
        }
        Ok(())
    }
    /// The world runs: start the helpers that wait for the generation's
    /// first Start (#339). A later Start finds none.
    fn started(&mut self) -> Result<()> {
        for helper in std::mem::take(&mut self.on_start) {
            let model = helper.after.as_ref().and_then(|a| a.model.as_deref());
            let cause = format!(
                "model {} spawned and the first Start",
                model.unwrap_or_default()
            );
            self.launch(&helper)?;
            let label = format!("{}-g{}", helper.name, self.generation);
            self.notes.push(helper_started(&label, &cause));
        }
        Ok(())
    }
    fn launch(&mut self, helper: &Helper) -> Result<()> {
        let label = format!("{}-g{}", helper.name, self.generation);
        let folder = self.directory.join("processes").join(&label);
        fs::create_dir_all(&folder)?;
        let mut command = Command::new(&helper.argv[0]);
        command
            .args(&helper.argv[1..])
            .env_clear()
            .envs(&self.environment)
            .current_dir(&self.cwd)
            // Its own group: a wrapper such as `ros2 run` expects its
            // child to receive the signal too.
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(File::create(folder.join("stdout.log"))?)
            .stderr(File::create(folder.join("stderr.log"))?);
        // SAFETY: only async-signal-safe libc calls run after fork. An
        // interrupt ignored by this process's parent (a `&` job, #333) must
        // not make the helper deaf to the stop schedule.
        let child = unsafe {
            command.pre_exec(|| {
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                libc::signal(libc::SIGTERM, libc::SIG_DFL);
                Ok(())
            })
        }
        .spawn()
        .map_err(|e| format!("helper {}: {e}", helper.name))?;
        self.running.push((label, child));
        Ok(())
    }
    /// The helpers that wait for `name`: started after its exit with code
    /// 0; otherwise they and their own followers never start (#325).
    fn follow(&mut self, name: &str, code: i64) -> Result<()> {
        let generation = self.generation;
        let label = |name: &str| format!("{name}-g{generation}");
        let mut failed = vec![(
            name.to_owned(),
            format!("helper {} exited with code {code}", label(name)),
        )];
        if code == 0 {
            let (ready, waiting) = std::mem::take(&mut self.pending)
                .into_iter()
                .partition(|h| h.after.as_ref().and_then(|a| a.helper.as_deref()) == Some(name));
            self.pending = waiting;
            for helper in ready {
                self.launch(&helper)?;
                let cause = format!("helper {} exited", label(name));
                self.notes
                    .push(helper_started(&label(&helper.name), &cause));
            }
            failed.clear();
        }
        while let Some((name, cause)) = failed.pop() {
            let (stopped, waiting) =
                std::mem::take(&mut self.pending)
                    .into_iter()
                    .partition(|h: &Helper| {
                        h.after.as_ref().and_then(|a| a.helper.as_deref()) == Some(name.as_str())
                    });
            self.pending = waiting;
            for helper in stopped {
                self.notes
                    .push(helper_not_started(&label(&helper.name), &cause));
                failed.push((
                    helper.name.clone(),
                    format!("helper {} did not start", label(&helper.name)),
                ));
            }
        }
        Ok(())
    }
    /// The helpers that ended since the last poll, each with its exit code
    /// (the negative signal for a signalled one), recorded in its exit file.
    fn poll(&mut self) -> Result<Vec<(String, i64)>> {
        let mut exited = vec![];
        let mut index = 0;
        while index < self.running.len() {
            let Some(status) = self.running[index].1.try_wait()? else {
                index += 1;
                continue;
            };
            let (label, _) = self.running.remove(index);
            let code = crate::supervision::exit_code(status);
            crate::supervision::write_exit(&self.directory.join("processes").join(&label), code)?;
            let suffix = format!("-g{}", self.generation);
            let name = label.strip_suffix(&suffix).unwrap_or(&label).to_owned();
            exited.push((label, i64::from(code)));
            self.follow(&name, i64::from(code))?;
        }
        Ok(exited)
    }
    /// Stop every live helper on the program's schedule: the interrupt now,
    /// the terminate at the grace and the kill after the terminate wait.
    /// `wait` runs between polls, so the owner's controls stay observed. The
    /// exits seen so far come back beside a failure too: they are recorded,
    /// so the journal must name them.
    fn stop(&mut self, wait: &mut dyn FnMut() -> Result<()>) -> (Vec<(String, i64)>, Result<()>) {
        use crate::supervision::{GRACE_NS, TERM_NS};
        // A helper that ends on the stop starts none of its followers.
        self.pending.clear();
        self.on_start.clear();
        let started = Instant::now();
        let mut exited = vec![];
        let mut step = |exited: &mut Vec<(String, i64)>| -> Result<bool> {
            for (signal, at) in [
                (libc::SIGINT, 0),
                (libc::SIGTERM, GRACE_NS),
                (libc::SIGKILL, GRACE_NS + TERM_NS),
                // The 2 s post-kill observation.
                (0, GRACE_NS + TERM_NS + 2_000_000_000),
            ] {
                loop {
                    exited.extend(self.poll()?);
                    if self.running.is_empty() || started.elapsed() >= Duration::from_nanos(at) {
                        break;
                    }
                    wait()?;
                    thread::sleep(Duration::from_millis(20));
                }
                if self.running.is_empty() {
                    return Ok(true);
                }
                for (_, child) in &self.running {
                    // SAFETY: a plain signal to the group of a child this list still owns.
                    unsafe { libc::kill(-(child.id() as libc::pid_t), signal) };
                }
            }
            Ok(false)
        };
        let result = match step(&mut exited) {
            Ok(true) => Ok(()),
            Ok(false) => Err(crate::supervision::UNRESOLVED_AFTER_KILL.into()),
            Err(error) => Err(error),
        };
        (exited, result)
    }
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
    /// The window's program beside the simulation (#193): `start` follows
    /// its start, the `program_stopped` notice and `reset` its end.
    programs_stopped: bool,
    helpers: Helpers,
    /// The `GZ_SIM_RESOURCE_PATH` the server was launched with; the scene
    /// worker resolves `model://` meshes through the same list (#183).
    resource_path: String,
}
/// One coordinator event, to its journal and its owner.
fn emit(journal: &mut File, identity: &Identity, event: Event) -> Result<()> {
    let envelope = EventEnvelope {
        stamp: Stamp {
            identity: identity.clone(),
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
    journal.write_all(&frame)?;
    journal.flush()?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(&frame)?;
    stdout.flush()?;
    Ok(())
}
impl Core {
    fn event(&mut self, event: Event) -> Result<()> {
        emit(&mut self.journal, &self.identity, event)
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
    /// The context a program beside the simulation gets (#192): the ROS
    /// environment with the workspace overlays first on the ament path and
    /// the workspace's `.rosm/home` as `HOME`.
    fn helper_environment(&self) -> BTreeMap<String, String> {
        let runtime = &self.selected.runtime;
        let mut environment = self.ros_environment();
        let ament: Vec<String> = runtime
            .overlays
            .iter()
            .chain([&runtime.runtime_prefix])
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        environment.insert("AMENT_PREFIX_PATH".into(), ament.join(":"));
        environment.insert(
            "HOME".into(),
            runtime.cwd.join(".rosm/home").to_string_lossy().into(),
        );
        environment
    }
    fn note_helper_exits(&mut self, exited: Vec<(String, i64)>) -> Result<()> {
        let notes = std::mem::take(&mut self.helpers.notes);
        for reason in exited
            .into_iter()
            .map(|(label, code)| helper_exit(&label, code))
            .chain(notes)
        {
            self.event(Event::Diagnostic { reason })?;
        }
        Ok(())
    }
    fn start_helpers(&mut self) -> Result<()> {
        let generation = self.identity.run.as_ref().unwrap().generation;
        self.helpers.start(generation)?;
        self.note_helper_exits(vec![])
    }
    /// The world is observed running: Start and Resume both count (#339).
    fn world_started(&mut self) -> Result<()> {
        self.helpers.started()?;
        self.note_helper_exits(vec![])
    }
    /// Stop the helpers on the program's schedule; `reset` keeps watching
    /// the owner meanwhile, a stop or close does not (the owner may have
    /// closed its side already).
    fn stop_helpers(&mut self, watch_owner: bool) -> Result<()> {
        let controls = &mut self.controls;
        let (exited, result) = self
            .helpers
            .stop(&mut || if watch_owner { owner(controls) } else { Ok(()) });
        self.note_helper_exits(exited)?;
        result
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
        self.workers[index].ready(Duration::from_secs(15), &mut self.controls)?;
        Ok(WorkerHandle(index))
    }
    fn ros_process(&mut self, role: &str, command: Vec<String>) -> Result<WorkerHandle> {
        let generation = self.identity.run.as_ref().unwrap().generation;
        let label = format!("{role}-g{generation}");
        let exit = self.directory.join(format!("{label}.exit.json"));
        // Execution data crosses only private launch pipes. The complete JSON
        // argv payload is explicitly redacted from durable supervisor metadata.
        let config = json!({"identity":self.identity,"role":role,"command":command,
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
    /// Start the generation's recording, once, and resume the world. A second
    /// `start` after the `program_stopped` notice (spec #181 story 21) keeps
    /// the live recorder: one bag per generation, spanning every program run
    /// beside that world.
    fn start(&mut self) -> Result<Value> {
        if self.recorder.is_none() {
            self.start_recorder()?;
        }
        // The window sends start once its program runs (#192, #193).
        self.programs_stopped = false;
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let world = self.workers[harmonic.0].call("resume", json!({}), None, &mut self.controls)?;
        self.stage("running")?;
        self.world_started()?;
        Ok(
            json!({"bag":self.bag_generation.map(|_|&self.bag),"world":world,"identity":self.identity,"programs_stopped":self.programs_stopped,"scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    /// Stop the recorder, then inspect its closed bag. The inspection reads
    /// every record and hashes every file, 18 s for a 1.9 GB camera bag, so it
    /// runs after the stop, outside its grace, bounded by the owner's stop (#250).
    fn stop_recorder(&mut self, index: WorkerHandle) -> Result<Value> {
        let mut record = self.workers[index.0].stop(&mut self.controls)?;
        if record["exit_code"] == 0 {
            let mut command = Command::new(self.selected.runtime.runtime_prefix.join("bin/python"));
            command
                .args(["-I", "-B"])
                .arg(
                    crate::assets::RuntimeAssets::resolve(Some(&self.root))?
                        .file("workers/reset/inspect_bag.py")?,
                )
                .arg(&self.bag)
                .env_clear()
                .envs(self.ros_environment())
                .current_dir(&self.root);
            let Value::Object(fields) = inspect(&mut command, &mut self.controls)? else {
                unreachable!()
            };
            record
                .as_object_mut()
                .ok_or("invalid recorder exit record")?
                .extend(fields);
        }
        recorder_exit(record)
    }
    fn start_recorder(&mut self) -> Result<()> {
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
        if !self.selected.record_topics.is_empty() {
            self.recorder = Some(self.ros_process("recorder", command)?);
        }
        Ok(())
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
            "ros_selection":self.ros_selection,"resource_paths":self.resource_path.split(':').filter(|p|!p.is_empty()).collect::<Vec<_>>()})
    }
    fn recording(&self) -> Value {
        json!({"active":self.recorder.is_some(),"bag":if self.recorder.is_some(){Some(&self.bag)}else{None},
            "historical_bag":if self.recorder.is_none(){self.bag_generation.map(|generation|json!({"path":self.bag,"generation":generation,"historical":true}))}else{None},
            "generation":self.identity.run.as_ref().map(|r|r.generation),"format":"sqlite3","topics":self.selected.record_topics})
    }
    fn set_paused(&mut self, paused: bool) -> Result<Value> {
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let operation = if paused { "pause" } else { "resume" };
        let world =
            self.workers[harmonic.0].call(operation, json!({}), None, &mut self.controls)?;
        let expected = if paused { "paused" } else { "running" };
        if world["state"] != expected {
            return Err("simulation control not observed in requested state".into());
        }
        self.stage(expected)?;
        if !paused {
            self.world_started()?;
        }
        Ok(
            json!({"identity":self.identity,"world":world,"programs_stopped":self.programs_stopped,
            "recorder_stopped":self.recorder.is_none(),"scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    fn observe(&mut self) -> Result<Value> {
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let world =
            self.workers[harmonic.0].call("observe", json!({}), None, &mut self.controls)?;
        let scope = self.scope()?;
        Ok(
            json!({"identity":self.identity,"state":self.state,"world":world,"scope":scope,"bag":self.bag_generation.map(|_|&self.bag),"bag_generation":self.bag_generation,
            "programs_stopped":self.programs_stopped,"recorder_stopped":self.recorder.is_none(),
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
        // Nothing is stopped yet: a refusal keeps the run as it is (#301).
        if let Some(index) = self.recorder
            && !await_bag(
                &self.bag,
                &mut self.workers[index.0].process,
                RECORDER_OPEN,
                &mut self.controls,
            )?
        {
            return Ok(json!({"cause":format!(
                "Reset refused: the recorder did not open its bag in {} s. Nothing changed; try Reset again.",
                RECORDER_OPEN.as_secs()),"identity":self.identity}));
        }
        // The program beside the simulation is the window's owned run (#192);
        // the stage stays so the window and the native check read one order.
        let before = self.state.clone();
        self.stage("stopping_programs")?;
        self.programs_stopped = true;
        self.stop_helpers(true)?;
        self.stage("stopping_recorder")?;
        let recorder = if let Some(index) = self.recorder {
            let record = self.stop_recorder(index)?;
            self.recorder = None;
            record
        } else {
            Value::Null
        };
        self.retain_history(&recorder)?;
        self.stage("prerequisites_verified")?;
        owner(&mut self.controls)?;
        // Reset-all drops spawned entities but keeps their rendering sensors,
        // which blocks a direct respawn (#198), so the declared models leave
        // through /remove first, still under the generation that spawned them,
        // and come back after the reset (#202). A model failure keeps the
        // lease: the world keeps its state, the program, helpers and recorder
        // stay stopped until the next successful reset, which removes nothing.
        if let Err(error) = self.models("remove") {
            if !error.is::<NonFatal>() {
                return Err(error);
            }
            self.stage(&before)?;
            return Ok(json!({"cause":error.to_string(),"identity":self.identity}));
        }
        let previous = self.identity.clone();
        let run = self.identity.run.as_mut().unwrap();
        run.generation = run
            .generation
            .checked_add(1)
            .ok_or("run generation exhausted")?;
        self.event(Event::Invalidated {
            identity: previous,
            reason: "recorder stop verified; prior run data is historical".into(),
        })?;
        while let Some(control) = self.controls.deferred.pop_front() {
            if let Control::Request(request) = control {
                self.event(Event::Completed {
                    request_id: request.request_id,
                    outcome: Outcome::Cancelled,
                    detail: json!("reset invalidated pending old-generation command"),
                    fatal: true,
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
        // The respawn lands while paused, so time stays at zero; the helpers
        // start after it, as at open. A failed respawn leaves the world paused
        // at zero without the model and without helpers until the next reset.
        let models = match self.models("spawn") {
            Ok(models) => models,
            Err(error) if error.is::<NonFatal>() => {
                self.stage("paused")?;
                return Ok(json!({"cause":error.to_string(),"identity":self.identity}));
            }
            Err(error) => return Err(error),
        };
        self.start_helpers()?;
        self.stage("paused")?;
        let scope = self.scope()?;
        Ok(
            json!({"identity":self.identity,"world":world,"models":models,"programs_stopped":self.programs_stopped,
            "recorder":bag_summary(&recorder["bag"]),"scope":scope,"external_confirmation":arguments["confirm_external"],
            "scene_connection":self.scene_connection(),"recording":self.recording(),"history":self.history}),
        )
    }
    /// Spawns (#200) or removes (#202) the declared models in order; the
    /// worker confirms each in the observed poses and returns its check.
    /// `remove` takes the name only.
    fn models(&mut self, operation: &str) -> Result<Vec<Value>> {
        let harmonic = self.harmonic.ok_or("Harmonic worker unavailable")?;
        let mut checks = vec![];
        for model in self.selected.models.clone() {
            let arguments = if operation == "remove" {
                json!({"name":model.name})
            } else {
                json!({"name":model.name,"sdf_filename":model.source,"pose":model.pose})
            };
            let detail =
                self.workers[harmonic.0].call(operation, arguments, None, &mut self.controls)?;
            checks.push(detail["spawn_check"].clone());
        }
        Ok(checks)
    }
    fn run(&mut self) -> Result<()> {
        // Open leaves the world paused with nothing started (#178, #193):
        // the native server runs on load, so the first act is a pause.
        self.set_paused(true)?;
        self.models("spawn")?;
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
            for handle in [self.observer, self.harmonic, self.recorder]
                .into_iter()
                .flatten()
            {
                if self.workers[handle.0].process.try_wait()?.is_some() {
                    return Err("active native role exited; dependent run data invalidated".into());
                }
            }
            let exited = self.helpers.poll()?;
            self.note_helper_exits(exited)?;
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
            if matches!(control, Control::ProgramStopped) {
                self.programs_stopped = true;
                continue;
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
            self.controls.deadline = request_deadline(&request.operation, request.timeout_ms);
            self.last_request = number;
            self.current_request = Some(request.request_id.clone());
            self.event(Event::Acknowledged {
                request_id: request.request_id.clone(),
            })?;
            let detail = match request.operation.as_str() {
                "observe" => self.observe()?,
                "reset" => self.reset(&request.arguments)?,
                "start" => self.start()?,
                "pause" => self.set_paused(true)?,
                "resume" => self.set_paused(false)?,
                _ => return Err("unsupported reset coordinator operation".into()),
            };
            let outcome = if detail["confirmation_required"] == true || detail["cause"].is_string()
            {
                Outcome::Failure
            } else {
                Outcome::Success
            };
            // Both failures here keep the lease; the fatal one is in `run`.
            self.event(Event::Completed {
                request_id: request.request_id,
                outcome,
                detail,
                fatal: false,
            })?;
            self.current_request = None;
            self.controls.deadline = None;
        }
    }
    fn retain_history(&mut self, recorder: &Value) -> Result<()> {
        let path = self.directory.join(format!(
            "history-g{}.json",
            self.identity.run.as_ref().unwrap().generation
        ));
        if !save_once(
            &path,
            &json!({"identity":self.identity,"recording":recorder,"historical":true}),
        )? {
            return Ok(());
        }
        self.history.push(
            json!({"identity":self.identity,"evidence":path,"bag":recorder["bag"]["path"],
            "messages":recorder["bag"]["messages"],"historical":true}),
        );
        if self.history.len() > 32 {
            self.history.remove(0);
        }
        Ok(())
    }
    fn shutdown(&mut self) -> Result<()> {
        let recorder = if let Some(index) = self.recorder.take() {
            self.stop_recorder(index)?
        } else {
            Value::Null
        };
        self.retain_history(&recorder)?;
        self.stop_helpers(false)?;
        for handle in [self.observer, self.harmonic].into_iter().flatten() {
            self.workers[handle.0].send(&Control::Stop)?;
        }
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        // The failure path reaches here with the helpers live; their stop
        // never skips the workers' close below.
        let helpers = self.stop_helpers(false);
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
                return helpers;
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
/// Two simulations on one ROS domain share every topic (#303). The domain is
/// explicit (runtime-architecture.md), so a second open is refused, not moved.
/// The lock goes with the process, also on SIGKILL.
/// shortcut: the lock folder is per user ($TMPDIR); a domain another user's
/// simulation holds is not seen. Upgrade when one host runs two users' sessions.
fn lock_domain(domain: u16, runtime: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(std::env::temp_dir().join(format!("rosm-domain-{domain}.lock")))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(format!(
            "ROS domain {domain} is in use by another open simulation; set another domain in the runtime selection {}",
            runtime.display()
        )
        .into()),
        Err(fs::TryLockError::Error(error)) => Err(error.into()),
    }
}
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
        selected.models.clone(),
    )
    .map_err(io::Error::other)?;
    fs::DirBuilder::new().mode(0o700).create(directory)?;
    let directory = fs::canonicalize(directory)?;
    save(&directory.join("world.json"), &world)?;
    // The evidence copy of the selection runs each helper's argv through the
    // launch metadata's argument redaction; the coordinator keeps the list.
    let mut public = serde_json::to_value(&selected)?;
    for helper in public["helpers"].as_array_mut().into_iter().flatten() {
        let mut argv: Vec<String> = serde_json::from_value(helper["argv"].take())?;
        crate::diagnostics::redact_arguments(&mut argv, &Default::default(), &[]);
        helper["argv"] = json!(argv);
    }
    save(&directory.join("selection.json"), &public)?;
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
    let _domain = lock_domain(selected.runtime.domain, runtime)?;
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
            // Two copies of one example open the same file name (#303).
            run: Some(RunIdentity {
                id: format!(
                    "{}-{}",
                    crate::simulation_v3::stem(configuration)
                        .ok_or("simulation configuration file has no name")?,
                    std::process::id()
                ),
                generation: 1,
            }),
        },
        ros_lock: crate::context::digest(&selected.runtime.runtime_lock)?,
        world,
        partition: format!(
            "rosm-reset-{}-{}",
            std::process::id(),
            crate::diagnostics::monotonic_ns()?
        ),
        history: vec![],
        ros_selection: Value::Null,
        programs_stopped: true,
        helpers: Helpers::default(),
        resource_path: String::new(),
        root: root.clone(),
        directory: directory.clone(),
        selected,
        workers: vec![],
        observer: None,
        harmonic: None,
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
        // The visible step before any worker starts (#60): the worker limits
        // below count only after it.
        core.stage(crate::warmup::STAGE)?;
        let plan = crate::warmup::plan(
            &assets,
            &core.selected.runtime.runtime_prefix,
            &core.selected.harmonic_prefix,
            core.selected.harmonic_native.parent(),
            Some(&core.world.world_path),
            &directory.join("warm-up"),
        )
        .map_err(|e| e.to_string())?;
        let Core {
            controls,
            journal,
            identity,
            ..
        } = &mut core;
        let report = crate::warmup::run(
            &plan,
            false,
            crate::warmup::LIMIT,
            &directory.join("warm-up"),
            &mut |label| {
                let progress = match label {
                    Some(label) => emit(
                        journal,
                        identity,
                        Event::Diagnostic {
                            reason: format!("{}: {label}", crate::warmup::STAGE),
                        },
                    ),
                    None => self::owner(controls),
                };
                progress.map_err(|e: Box<dyn std::error::Error>| e.to_string().into())
            },
        )
        .map_err(|e| e.to_string())?;
        core.stage(crate::warmup::DONE)?;
        core.event(Event::Diagnostic {
            reason: report.summary(),
        })?;
        let observer = WorkerHandle(core.workers.len());
        core.observer = Some(observer);
        core.workers.push(Worker::spawn(
            "ros-context",
            &observer_selection,
            &directory.join("context"),
            &root,
        )?);
        let hello = core.workers[observer.0].ready(OBSERVER_READY, &mut core.controls)?;
        core.identity.context_id = hello.identity.context_id;
        let context_record: Value =
            serde_json::from_reader(File::open(directory.join("context/context.json"))?)?;
        core.ros_selection = context_record["selection"].clone();
        let prefix = &core.selected.harmonic_prefix;
        let path = directory.join("harmonic.launch.json");
        let mut spec = LaunchSpec {
            identity: core.identity.clone(),
            role: "harmonic".into(),
            required_operations: HARMONIC_OPERATIONS.iter().map(|s| s.to_string()).collect(),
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
            runtime_lock_sha256: crate::context::digest(
                &root.join("runtime-inputs/harmonic/pixi.lock"),
            )?,
            closure: NativeClosure::Harmonic,
            launch: None,
            environment: server_environment(
                prefix,
                &core.selected.runtime.runtime_prefix,
                &core.selected.runtime.cwd,
                &core.partition,
                &core.selected.resource_paths,
            ),
        };
        // A ROS system plugin, such as gz_ros2_control (#325), runs a node
        // inside the server: it joins the simulation's ROS context.
        spec.environment
            .extend(core.helper_environment().into_iter().filter(|(name, _)| {
                ROS_SERVER_VARIABLES.contains(&name.as_str()) || name.starts_with("ROS_")
            }));
        // The server writes its Ogre and sdformat logs under HOME (#198).
        fs::create_dir_all(&spec.environment["HOME"])?;
        core.resource_path = spec.environment["GZ_SIM_RESOURCE_PATH"].clone();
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
        // The helpers start with the world, under the context a program
        // beside the simulation gets, from the configuration's folder (#201).
        core.helpers = Helpers::new(
            core.selected.helpers.clone(),
            directory.clone(),
            std::path::absolute(configuration)?
                .parent()
                .ok_or("simulation configuration file has no folder")?
                .to_owned(),
            core.helper_environment(),
        );
        core.start_helpers()?;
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
                fatal: true,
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

#[cfg(test)]
mod tests {
    use super::{
        Controls, Helper, Helpers, Value, await_bag, bag_summary, check_helpers,
        helper_not_started, helper_started, inspect, json, request_budget, request_deadline,
        save_once,
    };
    use crate::protocol::Control;
    use crate::simulation_v3::{After, AfterEvent};
    use std::{
        collections::VecDeque,
        fs,
        path::PathBuf,
        process::Command,
        sync::mpsc,
        time::{Duration, Instant},
    };

    /// The recorder closes a 1.9 GB camera bag in 0.3 s, but its inspection
    /// takes 18 s, and inside the stop grace the terminate ended it (#250).
    /// The inspection now runs after the stop: one slower than the grace
    /// still reports, and only the owner's stop ends it.
    #[test]
    fn a_bag_inspection_slower_than_the_stop_grace_reports_and_an_owner_stop_ends_it() {
        let (owner, receiver) = mpsc::channel();
        let mut controls = Controls {
            receiver,
            deferred: VecDeque::new(),
            deadline: None,
        };
        let grace = crate::supervision::GRACE_NS / 1_000_000_000;
        let started = Instant::now();
        let fields = inspect(
            Command::new("/bin/sh").args([
                "-c",
                &format!(
                    "sleep {}; echo '{{\"messages\":2}}'; echo opened >&2",
                    grace + 1
                ),
            ]),
            &mut controls,
        )
        .unwrap();
        assert!(started.elapsed().as_secs() > grace);
        assert_eq!(fields["inspection_exit_code"], 0);
        assert_eq!(fields["bag"]["messages"], 2);
        assert_eq!(fields["inspection_stderr"], "opened\n");

        let failed = inspect(
            Command::new("/bin/sh").args(["-c", "echo torn; exit 1"]),
            &mut controls,
        )
        .unwrap();
        assert_eq!(failed["inspection_exit_code"], 1);
        assert_eq!(failed["inspection_stdout"], "torn\n");
        assert!(failed.get("bag").is_none());

        owner.send(Some(Control::Stop)).unwrap();
        let started = Instant::now();
        let stopped = inspect(Command::new("/bin/sleep").arg("30"), &mut controls).unwrap_err();
        assert_eq!(stopped.to_string(), "owner requested stop during operation");
        assert!(started.elapsed().as_secs() < 2);
    }

    /// A Reset right after Start with recording on waits for the recorder's
    /// bag (#301): in #60 a stop before it interrupted the recorder's imports.
    #[test]
    fn a_reset_right_after_start_waits_for_the_recorder_to_open_its_bag() {
        let (_owner, receiver) = mpsc::channel();
        let mut controls = Controls {
            receiver,
            deferred: VecDeque::new(),
            deadline: None,
        };
        let bag = std::env::temp_dir().join(format!("rosm-await-bag-{}", std::process::id()));
        let _ = fs::remove_dir_all(&bag);
        let mut recorder = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let opening = bag.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            fs::create_dir(&opening).unwrap();
            fs::write(opening.join("bag-g1_0.db3"), b"").unwrap();
        });
        let started = Instant::now();
        assert!(await_bag(&bag, &mut recorder, Duration::from_secs(10), &mut controls).unwrap());
        assert!(started.elapsed() >= Duration::from_millis(300));
        writer.join().unwrap();

        // No bag in the budget: the caller refuses the Reset.
        fs::remove_dir_all(&bag).unwrap();
        let started = Instant::now();
        assert!(
            !await_bag(
                &bag,
                &mut recorder,
                Duration::from_millis(200),
                &mut controls
            )
            .unwrap()
        );
        assert!(started.elapsed() < Duration::from_secs(2));

        // A recorder that exits while the Reset waits is a lost role.
        recorder.kill().unwrap();
        recorder.wait().unwrap();
        let lost = await_bag(&bag, &mut recorder, Duration::from_secs(10), &mut controls);
        assert!(
            lost.unwrap_err()
                .to_string()
                .starts_with("active native role exited")
        );
    }

    /// A recorded camera topic's decoded last frame (180 KB in #250) stays in
    /// the files: the reset completion keeps the counts and fits a frame.
    #[test]
    fn a_reset_completion_carries_the_bag_counts_without_the_decoded_last_records() {
        let bag = serde_json::json!({"path":"/run/bag-g1","messages":2,"topics":{"/camera":2},
            "last":{"/camera":{"fields":{"data":vec![255; 60_000]}}}});
        let summary = bag_summary(&bag);
        assert_eq!(summary["messages"], 2);
        assert_eq!(summary["path"], "/run/bag-g1");
        assert!(summary.get("last").is_none());
        assert!(serde_json::to_vec(&summary).unwrap().len() < crate::protocol::MAX_FRAME_BYTES);
        assert!(bag_summary(&serde_json::Value::Null).is_null());
    }

    #[test]
    fn a_world_s_first_observation_waits_for_a_cold_server_start_and_later_ones_keep_30_s() {
        assert_eq!(request_budget("observe", true), 60);
        assert_eq!(request_budget("observe", false), 30);
        assert_eq!(request_budget("pause", true), 10);
        assert!(
            request_budget("observe", true) * 1000 <= 60_000,
            "the protocol cap"
        );
    }

    #[test]
    fn reset_runs_with_no_request_deadline_and_every_other_operation_with_one() {
        assert!(request_deadline("reset", 60_000).is_none());
        assert!(request_deadline("observe", 60_000).is_some());
    }

    /// A reset that fails non-fatally after retaining its history leaves
    /// `history-g{N}.json` behind; the next reset or the stop retains the
    /// same generation again and must keep the file, not fail (#202).
    #[test]
    fn retaining_a_generation_s_history_twice_keeps_the_first_file() {
        let path = std::env::temp_dir().join(format!(
            "rosm-history-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(save_once(&path, &serde_json::json!({"generation": 1})).unwrap());
        assert!(!save_once(&path, &serde_json::json!({"generation": "again"})).unwrap());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "{\n  \"generation\": 1\n}\n"
        );
        fs::remove_file(path).unwrap();
    }

    fn helper(name: &str, script: &str) -> Helper {
        Helper {
            name: name.into(),
            argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
            node: None,
            after: None,
        }
    }

    /// A helper that starts after `predecessor` exits.
    fn after_exit(name: &str, script: &str, predecessor: &str) -> Helper {
        Helper {
            after: Some(After {
                helper: Some(predecessor.into()),
                model: None,
                on: AfterEvent::Exit,
            }),
            ..helper(name, script)
        }
    }

    fn helpers_in(tag: &str, declared: Vec<Helper>) -> (PathBuf, Helpers) {
        let directory = std::env::temp_dir().join(format!(
            "rosm-helpers-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let helpers = Helpers::new(
            declared,
            directory.clone(),
            directory.clone(),
            [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into(),
        );
        (directory, helpers)
    }

    /// Every exit until `count` exits are seen, in the order of the polls.
    fn exits(helpers: &mut Helpers, count: usize) -> Vec<(String, i64)> {
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let mut exited = vec![];
        while exited.len() < count {
            assert!(Instant::now() < deadline, "only {exited:?} exited");
            exited.extend(helpers.poll().unwrap());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        exited
    }

    /// `after: {helper, on: exit}` (#325): the helper starts only when its
    /// predecessor exits with code 0, and the journal note names the order.
    #[test]
    fn a_helper_after_a_helper_starts_when_the_predecessor_exits() {
        let (directory, mut helpers) = helpers_in(
            "after-exit",
            vec![
                helper("first", "sleep 0.3; exit 0"),
                after_exit("second", "exit 0", "first"),
                after_exit("third", "exit 0", "second"),
            ],
        );
        helpers.start(1).unwrap();
        assert!(!directory.join("processes/second-g1").exists());
        assert_eq!(
            exits(&mut helpers, 3),
            [
                ("first-g1".to_owned(), 0),
                ("second-g1".to_owned(), 0),
                ("third-g1".to_owned(), 0)
            ]
        );
        assert_eq!(
            std::mem::take(&mut helpers.notes),
            [
                helper_started("second-g1", "helper first-g1 exited"),
                helper_started("third-g1", "helper second-g1 exited"),
            ]
        );
        fs::remove_dir_all(directory).unwrap();
    }

    /// A helper that starts after `model` is spawned.
    fn after_spawned(name: &str, script: &str, model: &str) -> Helper {
        Helper {
            after: Some(After {
                helper: None,
                model: Some(model.into()),
                on: AfterEvent::Spawned,
            }),
            ..helper(name, script)
        }
    }

    /// `after: {model, on: spawned}` (#325, #339): the world opens paused, so
    /// the helper waits for the first Start; a later pause and Start does
    /// not start it again.
    #[test]
    fn a_helper_after_a_spawned_model_starts_on_the_first_start() {
        let (directory, mut helpers) = helpers_in(
            "after-spawned",
            vec![
                helper("rsp", "sleep 30"),
                after_spawned("spawner", "sleep 30", "cart"),
            ],
        );
        helpers.start(1).unwrap();
        assert_eq!(helpers.running.len(), 1);
        assert!(!directory.join("processes/spawner-g1").exists());
        assert!(helpers.notes.is_empty());
        helpers.started().unwrap();
        assert_eq!(helpers.running.len(), 2);
        assert!(directory.join("processes/spawner-g1/stdout.log").exists());
        assert_eq!(
            std::mem::take(&mut helpers.notes),
            [helper_started(
                "spawner-g1",
                "model cart spawned and the first Start"
            )]
        );
        // A pause and a second Start.
        helpers.started().unwrap();
        assert_eq!(helpers.running.len(), 2);
        assert!(helpers.notes.is_empty());
        let (_, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    /// A stop before the first Start starts no helper that waits for it (#339).
    #[test]
    fn a_stop_before_the_first_start_starts_no_spawned_helper() {
        let (directory, mut helpers) = helpers_in(
            "spawned-stop",
            vec![
                after_spawned("spawner", "exit 0", "cart"),
                after_exit("next", "exit 0", "spawner"),
            ],
        );
        helpers.start(1).unwrap();
        let (exited, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        assert!(exited.is_empty());
        helpers.started().unwrap();
        assert!(helpers.running.is_empty());
        assert!(helpers.notes.is_empty());
        assert!(!directory.join("processes").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    /// The exit chain after a spawned helper keeps its rule (#339): the
    /// follower waits for the first Start and then for its predecessor's exit.
    #[test]
    fn the_exit_chain_after_a_spawned_helper_starts_after_the_first_start() {
        let (directory, mut helpers) = helpers_in(
            "spawned-chain",
            vec![
                after_spawned("broadcaster", "sleep 0.2; exit 0", "cart"),
                after_exit("controller", "exit 0", "broadcaster"),
            ],
        );
        helpers.start(1).unwrap();
        assert!(helpers.poll().unwrap().is_empty());
        assert!(!directory.join("processes/controller-g1").exists());
        helpers.started().unwrap();
        assert_eq!(
            exits(&mut helpers, 2),
            [
                ("broadcaster-g1".to_owned(), 0),
                ("controller-g1".to_owned(), 0)
            ]
        );
        assert_eq!(
            helpers.notes,
            [
                helper_started("broadcaster-g1", "model cart spawned and the first Start"),
                helper_started("controller-g1", "helper broadcaster-g1 exited"),
            ]
        );
        fs::remove_dir_all(directory).unwrap();
    }

    /// A reset starts the next generation paused (#339): its spawned helpers
    /// wait for the generation's first Start again.
    #[test]
    fn a_new_generation_s_spawned_helpers_wait_for_its_first_start() {
        let (directory, mut helpers) = helpers_in(
            "spawned-reset",
            vec![after_spawned("spawner", "sleep 30", "cart")],
        );
        helpers.start(1).unwrap();
        helpers.started().unwrap();
        let (_, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        helpers.start(2).unwrap();
        assert!(helpers.running.is_empty());
        assert!(!directory.join("processes/spawner-g2").exists());
        helpers.started().unwrap();
        assert_eq!(helpers.running.len(), 1);
        assert_eq!(helpers.running[0].0, "spawner-g2");
        let (_, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    /// A predecessor that fails stops the chain (#325): no later helper of
    /// the chain starts, and each one gets a named note. A helper outside
    /// the chain runs on.
    #[test]
    fn a_failed_predecessor_stops_the_chain_with_a_named_error() {
        let (directory, mut helpers) = helpers_in(
            "after-failed",
            vec![
                helper("first", "exit 1"),
                after_exit("second", "exit 0", "first"),
                after_exit("third", "exit 0", "second"),
                helper("other", "sleep 0.3; exit 0"),
            ],
        );
        helpers.start(1).unwrap();
        // Two independent helpers: under load either can be seen first.
        let mut exited = exits(&mut helpers, 2);
        exited.sort();
        assert_eq!(
            exited,
            [("first-g1".to_owned(), 1), ("other-g1".to_owned(), 0)]
        );
        assert_eq!(
            helpers.notes,
            [
                helper_not_started("second-g1", "helper first-g1 exited with code 1"),
                helper_not_started("third-g1", "helper second-g1 did not start"),
            ]
        );
        assert_eq!(
            helpers.notes[0],
            "helper second-g1 did not start: helper first-g1 exited with code 1"
        );
        assert!(!directory.join("processes/second-g1").exists());
        assert!(!directory.join("processes/third-g1").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    /// A stop does not start the helpers that wait for a stopped one.
    #[test]
    fn a_stop_starts_no_waiting_helper() {
        let (directory, mut helpers) = helpers_in(
            "after-stop",
            vec![
                // Short sleeps: an interrupt that lands between two commands
                // runs its trap after the current sleep, not after 30 s (#333).
                helper(
                    "first",
                    "trap 'exit 0' INT; echo armed; while :; do sleep 0.05; done",
                ),
                after_exit("second", "exit 0", "first"),
            ],
        );
        helpers.start(1).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while fs::read_to_string(directory.join("processes/first-g1/stdout.log")).unwrap()
            != "armed\n"
        {
            assert!(Instant::now() < deadline, "first never armed its trap");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let (exited, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        assert_eq!(exited, [("first-g1".to_owned(), 0)]);
        assert!(!directory.join("processes/second-g1").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    /// The configuration refuses an `after` that names no earlier helper
    /// or no declared model, names both, or waits for the wrong event.
    #[test]
    fn a_helper_after_that_cannot_be_kept_is_refused_by_name() {
        let models = [json!({"name":"cart"})];
        let check = |after: Value| {
            check_helpers(
                &[
                    json!({"name":"rsp","argv":["x"]}),
                    json!({"name":"jsb","argv":["x"],"after":after}),
                ],
                &models,
            )
            .map_err(|e| e.to_string())
        };
        check(json!({"helper":"rsp","on":"exit"})).unwrap();
        check(json!({"model":"cart","on":"spawned"})).unwrap();
        for (after, refusal) in [
            (
                json!({"helper":"jsb","on":"exit"}),
                "helper jsb after helper jsb: no helper of that name is declared before it",
            ),
            (
                json!({"helper":"later","on":"exit"}),
                "helper jsb after helper later: no helper of that name is declared before it",
            ),
            (
                json!({"model":"ghost","on":"spawned"}),
                "helper jsb after model ghost: no model of that name is declared",
            ),
            (
                json!({"helper":"rsp","model":"cart","on":"exit"}),
                "helper jsb after must name one helper or one model",
            ),
            (
                json!({"helper":"rsp","on":"spawned"}),
                "helper jsb after helper rsp must wait for on: exit",
            ),
            (
                json!({"model":"cart","on":"exit"}),
                "helper jsb after model cart must wait for on: spawned",
            ),
        ] {
            assert_eq!(check(after).unwrap_err(), refusal);
        }
    }

    /// The helper lifecycle (#201): each helper starts under its generation
    /// label with its log pair; an exit by itself is reported once with its
    /// code and recorded; a stop interrupts, terminates after the grace and
    /// records the signal; the next generation starts under new labels.
    #[test]
    fn helpers_start_with_logs_report_each_exit_once_stop_on_the_schedule_and_restart() {
        let directory = std::env::temp_dir().join(format!(
            "rosm-helpers-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let mut helpers = Helpers::new(
            vec![
                helper("quick", "echo out; echo err >&2; exit 3"),
                // No exec: the signal must reach the shell's child too.
                helper("ticker", "sleep 30; true"),
                helper("deaf", "trap '' INT; echo armed; sleep 30; true"),
            ],
            directory.clone(),
            directory.clone(),
            [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into(),
        );
        helpers.start(1).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let exited = loop {
            let exited = helpers.poll().unwrap();
            if !exited.is_empty() || Instant::now() > deadline {
                break exited;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(exited, [("quick-g1".to_owned(), 3)]);
        assert_eq!(helpers.poll().unwrap(), [], "reported once");
        let read = |path: &str| fs::read_to_string(directory.join("processes").join(path)).unwrap();
        assert_eq!(read("quick-g1/stdout.log"), "out\n");
        assert_eq!(read("quick-g1/stderr.log"), "err\n");
        assert_eq!(read("quick-g1/exit.json"), "{\"returncode\":3}");
        assert!(!directory.join("processes/ticker-g1/exit.json").exists());
        // The interrupt must find the trap armed, or deaf dies of it.
        while fs::read_to_string(directory.join("processes/deaf-g1/stdout.log")).unwrap()
            != "armed\n"
        {
            assert!(Instant::now() < deadline, "deaf never armed its trap");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let started = Instant::now();
        let (mut stopped, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        stopped.sort();
        assert_eq!(
            stopped,
            [("deaf-g1".to_owned(), -15), ("ticker-g1".to_owned(), -2)]
        );
        let seconds = started.elapsed().as_secs_f64();
        assert!((4.5..9.0).contains(&seconds), "{seconds}");
        assert_eq!(read("ticker-g1/exit.json"), "{\"returncode\":-2}");
        helpers.start(2).unwrap();
        assert!(directory.join("processes/ticker-g2/stdout.log").exists());
        let (stopped, result) = helpers.stop(&mut || Ok(()));
        result.unwrap();
        assert_eq!(stopped.len(), 3);
        let mut labels: Vec<PathBuf> = fs::read_dir(directory.join("processes"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        labels.sort();
        assert_eq!(labels.len(), 6, "{labels:?}");
        fs::remove_dir_all(directory).unwrap();
    }

    /// A helper still alive after the kill fails the stop, and the exits the
    /// stop saw before that still come back for their journal lines.
    #[test]
    fn a_stop_that_fails_after_the_kill_still_returns_the_exits_it_saw() {
        let directory = std::env::temp_dir().join(format!(
            "rosm-helpers-survivor-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let mut helpers = Helpers::new(
            vec![
                // Short sleeps: an interrupt that lands between two commands
                // runs its trap after the current sleep, not after 30 s (#333).
                helper(
                    "quick",
                    "trap 'exit 3' INT; echo armed; while :; do sleep 0.05; done",
                ),
            ],
            directory.clone(),
            directory.clone(),
            [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into(),
        );
        helpers.start(1).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while fs::read_to_string(directory.join("processes/quick-g1/stdout.log")).unwrap()
            != "armed\n"
        {
            assert!(Instant::now() < deadline, "quick never armed its trap");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Nothing survives SIGKILL, so the survivor is a child in the test's
        // own group: the stop signals the group `-pid`, which does not exist,
        // and the child never hears it.
        let survivor = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        helpers.running.push(("survivor-g1".into(), survivor));
        let (exited, result) = helpers.stop(&mut || Ok(()));
        assert_eq!(exited, [("quick-g1".to_owned(), 3)]);
        assert_eq!(
            result.unwrap_err().to_string(),
            crate::supervision::UNRESOLVED_AFTER_KILL
        );
        for (_, child) in &mut helpers.running {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
