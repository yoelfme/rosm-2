//! Convert a launch file into a simulation configuration version 3 (#323,
//! spec #320). The text readers ([`python`] and [`xml`]) read the file
//! without running it and give the launch actions as values; [`convert`]
//! applies the rules R0–R6 of docs/research/launch-to-simulation-corpus.md
//! section 6 to them. The same input always gives the same file.
mod python;
mod xml;

use crate::launch::{
    MISSING_ARGUMENT, PACKAGE_NOT_FOUND, evaluate_python_launch_file, fill, shell_split,
};
use rosm_runtime::assets::RuntimeAssets;
use rosm_runtime::bridge_format::{
    BULK_DEFAULT_BUFFERS, BULK_DEFAULT_FAULT_AFTER, Bulk, MAX_MAPPINGS, Mapping, MappingKind,
    MappingSet, QUEUE_DEPTH, Qos, Reliability,
};
use rosm_runtime::context::{self, Selection};
use rosm_runtime::launch::LaunchArgument;
use rosm_runtime::simulation_v3::{
    After, AfterEvent, Configuration, Finite, Helper, InitialPose, Model, Pose, write,
};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// The end of the sentence that stops the text reader (spec #320 Q10).
pub const EVALUATE: &str = "run again with `--evaluate` to read this file by running it";
/// The refusal of `--evaluate` for a launch file outside the workspace (#324).
pub const OUTSIDE_WORKSPACE: &str = "{file}: the launch file is outside the workspace {workspace}, and --evaluate runs only launch files of the workspace";
/// The refusal of a robot with the gz_ros2_control plugin in an environment
/// without the package (#325).
pub const NO_GZ_ROS2_CONTROL: &str = "model {model} uses the gz_ros2_control plugin, and the environment has no gz_ros2_control package; add ros-jazzy-gz-ros2-control to the environment";
/// The plugin file names of gz_ros2_control in a robot description.
const GZ_ROS2_CONTROL_PLUGINS: [&str; 2] = ["gz_ros2_control-system", "ign_ros2_control-system"];
/// The reason of a bridge entry whose type pair has no kind (spec #320 Q9).
pub const NO_KIND: &str = "no ROSM-2 bridge kind exists for this type";

/// The bridge kind of each type pair: ROS type, Gazebo type, kind and the
/// direction the kind carries. A new kind is one row.
/// A type pair with a kind for each direction has two rows (#330).
const TYPE_PAIRS: &[(&str, &str, MappingKind, Direction)] = &[
    (
        "rosgraph_msgs/msg/Clock",
        "gz.msgs.Clock",
        MappingKind::Clock,
        Direction::GzToRos,
    ),
    (
        "geometry_msgs/msg/PoseStamped",
        "gz.msgs.Pose_V",
        MappingKind::Pose,
        Direction::GzToRos,
    ),
    (
        "sensor_msgs/msg/Imu",
        "gz.msgs.IMU",
        MappingKind::Imu,
        Direction::GzToRos,
    ),
    (
        "geometry_msgs/msg/Twist",
        "gz.msgs.Twist",
        MappingKind::Twist,
        Direction::RosToGz,
    ),
    (
        "nav_msgs/msg/Odometry",
        "gz.msgs.Odometry",
        MappingKind::Odometry,
        Direction::GzToRos,
    ),
    (
        "tf2_msgs/msg/TFMessage",
        "gz.msgs.Pose_V",
        MappingKind::Tf,
        Direction::GzToRos,
    ),
    (
        "sensor_msgs/msg/JointState",
        "gz.msgs.Model",
        MappingKind::JointState,
        Direction::GzToRos,
    ),
    (
        "sensor_msgs/msg/LaserScan",
        "gz.msgs.LaserScan",
        MappingKind::LaserScan,
        Direction::GzToRos,
    ),
    (
        "sensor_msgs/msg/Image",
        "gz.msgs.Image",
        MappingKind::Image,
        Direction::GzToRos,
    ),
    (
        "geometry_msgs/msg/TwistStamped",
        "gz.msgs.Twist",
        MappingKind::TwistStamped,
        Direction::RosToGz,
    ),
    (
        "sensor_msgs/msg/CameraInfo",
        "gz.msgs.CameraInfo",
        MappingKind::CameraInfo,
        Direction::GzToRos,
    ),
    (
        "sensor_msgs/msg/PointCloud2",
        "gz.msgs.PointCloudPacked",
        MappingKind::PointCloud2,
        Direction::GzToRos,
    ),
    (
        "std_msgs/msg/Int32",
        "gz.msgs.Int32",
        MappingKind::Int32,
        Direction::RosToGz,
    ),
    (
        "std_msgs/msg/String",
        "gz.msgs.StringMsg",
        MappingKind::String,
        Direction::RosToGz,
    ),
    (
        "sensor_msgs/msg/NavSatFix",
        "gz.msgs.NavSat",
        MappingKind::NavSatFix,
        Direction::GzToRos,
    ),
    (
        "std_msgs/msg/Int32",
        "gz.msgs.Int32",
        MappingKind::Int32ToRos,
        Direction::GzToRos,
    ),
];

/// The ring size of a bulk kind when the launch file cannot give it.
// shortcut: a fixed size, not the sensor's; read the sensor from the SDF when a run shows the default is wrong.
const LASER_SCAN_MAX_BYTES: u32 = 1 << 20;
const IMAGE_MAX_BYTES: u32 = 1920 * 1080 * 4;
const POINT_CLOUD_MAX_BYTES: u32 = 1 << 22;
/// The queue depth and reliability of `parameter_bridge` when the launch
/// file sets none (spec #320 Q5).
const DEFAULT_DEPTH: u16 = 10;
/// The `gz sim` flags that take a value.
const VALUE_FLAGS: &[&str] = &[
    "-v",
    "--verbose",
    "--gui-config",
    "--render-engine",
    "--render-engine-gui",
    "--render-engine-server",
    "--physics-engine",
    "-z",
    "--iterations",
    "--seed",
    "--record-path",
    "--network-role",
    "--network-secondaries",
    "--initial-sim-time",
];
/// Nested include files a conversion reads at most.
const MAX_INCLUDES: usize = 16;

/// A launch value, read but not performed.
#[derive(Clone, Debug)]
pub(crate) enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    /// A launch class or substitution.
    Call(Call),
    /// The text of a file that `open(path).read()` gives.
    FileText(PathBuf),
    /// A value only Python can give; the sentence says why.
    Fail(String),
    /// Python values: a `pathlib.Path`, an open file, an imported name and
    /// a `LaunchDescription`.
    Path(String),
    Handle(String),
    Global(String, String),
    Description(Vec<Value>),
}

#[derive(Clone, Debug)]
pub(crate) struct Call {
    pub(crate) name: String,
    pub(crate) args: Vec<Value>,
    pub(crate) kwargs: Vec<(String, Value)>,
    /// `<file> line <n>`, for the sentences.
    pub(crate) at: String,
}
impl Call {
    /// A positional argument or its keyword.
    fn get(&self, index: usize, keyword: &str) -> Option<&Value> {
        self.kwargs
            .iter()
            .find(|(k, _)| k == keyword)
            .map(|(_, v)| v)
            .or_else(|| self.args.get(index))
    }
    fn keyword(&self, keyword: &str) -> Option<&Value> {
        self.get(usize::MAX, keyword)
    }
}

/// The sentence that stops the text reader at a construct only Python can
/// give a value to (spec #320 Q10).
pub(crate) fn needs_python(at: &str, what: &str) -> String {
    format!("{at}: the text reader does not run {what}; {EVALUATE}")
}

/// Runs xacro on a file with `name:=value` arguments and gives its output.
pub type Xacro<'a> = dyn Fn(&Path, &[String]) -> Result<String, String> + 'a;

/// What the converter reads from the selected runtime.
pub struct Environment<'a> {
    /// The `AMENT_PREFIX_PATH` entries, in order.
    pub prefixes: Vec<PathBuf>,
    /// The runtime prefix: the Gazebo worlds folder and the default model folders.
    pub runtime_prefix: PathBuf,
    /// The context environment, for `EnvironmentVariable`.
    pub environment: BTreeMap<String, String>,
    /// Runs the environment's xacro on a file with `name:=value` arguments.
    pub xacro: &'a Xacro<'a>,
}

impl Environment<'_> {
    fn share(&self, package: &str) -> Option<PathBuf> {
        self.prefixes
            .iter()
            .find(|prefix| {
                prefix
                    .join("share/ament_index/resource_index/packages")
                    .join(package)
                    .is_file()
            })
            .map(|prefix| prefix.join("share").join(package))
    }

    /// The launch file `file` of `package`: under its share folder, as
    /// `ros2 launch` finds it.
    pub fn launch_file(&self, package: &str, file: &str) -> Result<PathBuf, String> {
        let share = self
            .share(package)
            .ok_or_else(|| format!("package {package} not found in AMENT_PREFIX_PATH"))?;
        let mut folders = vec![share.clone()];
        while let Some(folder) = folders.pop() {
            let mut entries: Vec<_> = fs::read_dir(&folder)
                .map(|entries| entries.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            entries.sort();
            if let Some(found) = entries
                .iter()
                .find(|e| e.is_file() && e.file_name().is_some_and(|n| n == file))
            {
                return Ok(found.clone());
            }
            folders.extend(entries.into_iter().filter(|e| e.is_dir()).rev());
        }
        Err(format!(
            "launch file {file} not found in package {package}: {}",
            share.display()
        ))
    }
}

/// The four parts of the report (spec #320 Q2).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub converted: Vec<String>,
    pub dropped: Vec<String>,
    pub skipped: Vec<String>,
    pub refused: Vec<String>,
}
impl Report {
    pub fn text(&self) -> String {
        let mut text = String::new();
        for (title, lines) in [
            ("converted", &self.converted),
            ("dropped", &self.dropped),
            ("skipped bridge entries", &self.skipped),
            ("refused", &self.refused),
        ] {
            text += &format!("{title}:\n");
            if lines.is_empty() {
                text += "  none\n";
            }
            for line in lines {
                text += &format!("  {line}\n");
            }
        }
        text
    }
}

/// A conversion: the version 3 text, the files to write beside it and the
/// report.
#[derive(Debug)]
pub struct Conversion {
    pub configuration: String,
    pub files: Vec<(String, String)>,
    pub report: Report,
}

/// Convert `file` with the given `name:=value` pairs. `record` becomes
/// `record_topics`. An error is a sentence that names why the file was not
/// read; the file is then not written.
pub fn convert(
    file: &Path,
    arguments: &[(String, String)],
    record: &[String],
    environment: &Environment,
) -> Result<Conversion, String> {
    let mut reader = Reader::new(file, arguments, environment);
    reader.read(file)?;
    reader.finish(record)
}

/// Evaluates a launch file and gives its records as JSON: the description
/// worker with `--evaluate`, which starts nothing.
pub type Evaluator<'a> = dyn Fn(&Path, &[(String, String)]) -> Result<String, String> + 'a;

/// Convert `file` by running it (`--evaluate`, #324). `evaluator` gives the
/// actions the launch file makes, with every substitution, condition and
/// `OpaqueFunction` performed; they then go through the rules of
/// [`convert`], so both readers give one output. Only a launch file in
/// `workspace` is run. An XML file is read as text.
pub fn evaluate(
    file: &Path,
    arguments: &[(String, String)],
    record: &[String],
    environment: &Environment,
    workspace: &Path,
    evaluator: &Evaluator,
) -> Result<Conversion, String> {
    let inside = match (fs::canonicalize(file), fs::canonicalize(workspace)) {
        (Ok(file), Ok(workspace)) => file.starts_with(workspace),
        _ => false,
    };
    if !inside {
        return Err(fill(
            OUTSIDE_WORKSPACE,
            &[
                ("file", &file.display().to_string()),
                ("workspace", &workspace.display().to_string()),
            ],
        ));
    }
    if !file.to_string_lossy().ends_with(".py") {
        return convert(file, arguments, record, environment);
    }
    let records: serde_json::Value =
        serde_json::from_str(&evaluator(file, arguments)?).map_err(|e| {
            format!(
                "{}: the evaluation records do not read: {e}",
                file.display()
            )
        })?;
    let mut reader = Reader::new(file, arguments, environment);
    reader.directory = file.parent().unwrap_or(Path::new("")).to_path_buf();
    reader.perform(&evaluated(&records)?)?;
    reader.finish(record)
}

/// An evaluation record as a launch value: `{"call": ...}` is an action or
/// a `Command`, `{"dict": ...}` a parameter dictionary and `{"fail": ...}`
/// the sentence of a part the worker does not run.
fn evaluated(record: &serde_json::Value) -> Result<Value, String> {
    use serde_json::Value as Json;
    fn list(value: &Json) -> Result<&[Json], String> {
        match value {
            Json::Array(items) => Ok(items.as_slice()),
            Json::Null => Ok(&[]),
            other => Err(format!("an evaluation record {other} is not a list")),
        }
    }
    let pairs = |value: &Json| -> Result<Vec<(Json, Value)>, String> {
        list(value)?
            .iter()
            .map(|pair| match pair.as_array().map(Vec::as_slice) {
                Some([key, value]) => Ok((key.clone(), evaluated(value)?)),
                _ => Err(format!("an evaluation record {pair} is not a pair")),
            })
            .collect()
    };
    Ok(match record {
        Json::Null => Value::None,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        },
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(items) => Value::List(items.iter().map(evaluated).collect::<Result<_, _>>()?),
        Json::Object(object) => {
            if let Some(Json::String(name)) = object.get("call") {
                Value::Call(Call {
                    name: name.clone(),
                    args: list(&object["args"])?
                        .iter()
                        .map(evaluated)
                        .collect::<Result<_, _>>()?,
                    kwargs: pairs(&object["kwargs"])?
                        .into_iter()
                        .map(|(key, value)| (key.as_str().unwrap_or_default().to_owned(), value))
                        .collect(),
                    at: object["at"].as_str().unwrap_or_default().to_owned(),
                })
            } else if let Some(entries) = object.get("dict") {
                Value::Dict(
                    pairs(entries)?
                        .into_iter()
                        .map(|(key, value)| Ok((evaluated(&key)?, value)))
                        .collect::<Result<_, String>>()?,
                )
            } else if let Some(Json::String(sentence)) = object.get("fail") {
                Value::Fail(sentence.clone())
            } else {
                return Err(format!("an evaluation record {record} is not known"));
            }
        }
    })
}

struct World {
    path: String,
    origin: String,
    /// The xacro file and arguments that write `path` (C26): the converter
    /// runs xacro itself and writes the world beside the output.
    xacro: Option<(PathBuf, Vec<String>)>,
}

struct Spawn {
    name: String,
    file: Option<String>,
    string: Option<Value>,
    topic: Option<String>,
    pose: [f64; 6],
    at: String,
    /// The ROS namespace of the `create` node, `""` or `/ns` (#325).
    namespace: String,
    signature: String,
}

struct Publisher {
    description: Option<Value>,
    parameters: Vec<(String, String)>,
    remappings: Vec<(String, String)>,
    node: String,
    namespace: String,
}

/// A ros2_control controller spawner (#325, spec #320 Q8 and Q17).
struct Spawner {
    words: Vec<String>,
    namespace: String,
    signature: String,
    /// The signature of the `OnProcessExit` target that it waits for.
    after: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Both,
    GzToRos,
    RosToGz,
}

struct Entry {
    ros_topic: String,
    gz_topic: String,
    ros_type: String,
    gz_type: String,
    direction: Direction,
    /// The ROS-side queue the YAML gives.
    depth: Option<u16>,
    qos_profile: Option<String>,
    frame_id: Option<String>,
    /// The bridge node's namespace, and whether it expands the Gazebo names too.
    namespace: String,
    expand: bool,
}

struct Reader<'a> {
    environment: &'a Environment<'a>,
    configurations: HashMap<String, Value>,
    directory: PathBuf,
    file: PathBuf,
    includes: usize,
    world: Option<World>,
    spawns: Vec<Spawn>,
    publishers: Vec<Publisher>,
    entries: Vec<Entry>,
    /// `qos_overrides.<topic>.<publisher|subscriber>.<policy>`, and the value.
    overrides: Vec<(String, String)>,
    /// A folder and why it is there.
    resource_paths: Vec<(String, String)>,
    gz_sim_include: bool,
    /// The pushed ROS namespace, `""` or `/ns` (#325).
    namespace: String,
    spawners: Vec<Spawner>,
    /// The target of the `OnProcessExit` whose actions are being read.
    after: Option<String>,
    /// `xacro -o <output> <input> <arguments>` processes.
    xacro_outputs: Vec<(String, PathBuf, Vec<String>)>,
    /// The ROS topics of `ros_gz_image image_bridge` (#327).
    image_bridge_topics: Vec<String>,
    report: Report,
}

type Read<T> = Result<T, String>;

/// A ROS name expanded in `namespace` (`""` or `/ns`), as rcl expands it:
/// an absolute name stays, and an empty name is the namespace.
fn resolve(name: &str, namespace: &str) -> String {
    let name = name.trim_end_matches('/');
    if name.starts_with('/') {
        name.to_owned()
    } else if name.is_empty() {
        namespace.to_owned()
    } else {
        format!("{namespace}/{name}")
    }
}

/// The Gazebo model name of `name` spawned in `namespace` (spec #320 Q7):
/// `ns_robot`, because a model name has letters, digits and `_` only.
fn model_name(namespace: &str, name: &str) -> String {
    match namespace.trim_matches('/') {
        "" => name.to_owned(),
        namespace => format!("{}_{name}", namespace.replace('/', "_")),
    }
}

fn python_float(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e16 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

fn truth(text: &str, at: &str) -> Read<bool> {
    match text.trim().to_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        other => Err(format!(
            "{at}: the condition value {other} is not true or false"
        )),
    }
}

impl<'a> Reader<'a> {
    fn new(file: &Path, arguments: &[(String, String)], environment: &'a Environment<'a>) -> Self {
        Reader {
            environment,
            configurations: arguments
                .iter()
                .map(|(name, value)| (name.clone(), Value::Str(value.clone())))
                .collect(),
            directory: PathBuf::new(),
            file: file.to_path_buf(),
            includes: 0,
            world: None,
            spawns: Vec::new(),
            publishers: Vec::new(),
            entries: Vec::new(),
            overrides: Vec::new(),
            resource_paths: Vec::new(),
            gz_sim_include: false,
            namespace: String::new(),
            spawners: Vec::new(),
            after: None,
            xacro_outputs: Vec::new(),
            image_bridge_topics: Vec::new(),
            report: Report::default(),
        }
    }

    fn read(&mut self, file: &Path) -> Read<()> {
        let display = file.display().to_string();
        let text = fs::read_to_string(file)
            .map_err(|e| format!("launch file not readable: {e}: {display}"))?;
        let name = file.to_string_lossy();
        let (outer_file, outer_directory) = (
            std::mem::replace(&mut self.file, file.to_path_buf()),
            std::mem::replace(
                &mut self.directory,
                file.parent().unwrap_or(Path::new("")).to_path_buf(),
            ),
        );
        let actions = if name.ends_with(".py") {
            let environment = self.environment;
            python::read(file, &text, &|package| {
                environment.share(package).map(|p| p.display().to_string())
            })?
        } else if name.ends_with(".xml") {
            xml::read(file, &text)?
        } else {
            return Err(format!(
                "{display}: the text reader reads Python and XML launch files only; {EVALUATE}"
            ));
        };
        for action in &actions {
            self.perform(action)?;
        }
        self.file = outer_file;
        self.directory = outer_directory;
        Ok(())
    }

    fn here(&self) -> String {
        self.file.display().to_string()
    }

    fn text(&self, value: &Value) -> Read<String> {
        Ok(match value {
            Value::None => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => python_float(*f),
            Value::Str(s) | Value::Path(s) => s.clone(),
            Value::List(items) => items
                .iter()
                .map(|v| self.text(v))
                .collect::<Read<String>>()?,
            Value::FileText(path) => fs::read_to_string(path)
                .map_err(|e| format!("{}: {e}: {}", self.here(), path.display()))?,
            Value::Fail(sentence) => return Err(sentence.clone()),
            Value::Call(call) => self.substitution(call)?,
            Value::Global(name, at) => return Err(needs_python(at, name)),
            Value::Dict(_) | Value::Handle(_) | Value::Description(_) => {
                return Err(needs_python(&self.here(), "a Python value used as text"));
            }
        })
    }

    fn argument(&self, call: &Call, index: usize, keyword: &str) -> Read<String> {
        match call.get(index, keyword) {
            Some(value) => self.text(value),
            None => Err(format!("{}: {} has no {keyword}", call.at, call.name)),
        }
    }

    fn substitution(&self, call: &Call) -> Read<String> {
        let at = &call.at;
        match call.name.as_str() {
            "LaunchConfiguration" => {
                let name = self.argument(call, 0, "variable_name")?;
                match self.configurations.get(&name).or(call.keyword("default")) {
                    Some(value) => self.text(value),
                    None => Err(fill(MISSING_ARGUMENT, &[("name", &name), ("file", at)])),
                }
            }
            "PathJoinSubstitution" => match call.get(0, "substitutions") {
                Some(Value::List(parts)) => {
                    let mut path = PathBuf::new();
                    for part in parts {
                        path.push(self.text(part)?);
                    }
                    Ok(path.display().to_string())
                }
                Some(other) => self.text(other),
                None => Ok(String::new()),
            },
            "FindPackageShare" | "FindPackagePrefix" => {
                let package = self.argument(call, 0, "package")?;
                let share = self
                    .environment
                    .share(&package)
                    .ok_or_else(|| fill(PACKAGE_NOT_FOUND, &[("name", &package), ("file", at)]))?;
                Ok(if call.name == "FindPackageShare" {
                    share.display().to_string()
                } else {
                    share
                        .parent()
                        .and_then(Path::parent)
                        .unwrap_or(&share)
                        .display()
                        .to_string()
                })
            }
            "TextSubstitution" => self.argument(call, usize::MAX, "text"),
            "FindExecutable" => self.argument(call, 0, "name"),
            "EnvironmentVariable" => {
                let name = self.argument(call, 0, "name")?;
                match (
                    self.environment.environment.get(&name),
                    call.get(1, "default_value"),
                ) {
                    (Some(value), _) => Ok(value.clone()),
                    (None, Some(default)) => self.text(default),
                    (None, None) => Err(format!("{at}: environment variable {name} is not set")),
                }
            }
            "ThisLaunchFileDir" => Ok(self.directory.display().to_string()),
            "ThisLaunchFile" => Ok(self.here()),
            "ParameterValue" => self.argument(call, 0, "value"),
            "CommandLine" => self.argument(call, 0, "value"),
            other => Err(needs_python(at, other)),
        }
    }

    /// Whether an action's `condition` holds.
    fn runs(&self, call: &Call) -> Read<bool> {
        let Some(condition) = call.keyword("condition") else {
            return Ok(true);
        };
        let Value::Call(condition) = condition else {
            return Err(needs_python(
                &call.at,
                "a condition that is not a launch condition",
            ));
        };
        let at = &condition.at;
        match condition.name.as_str() {
            "IfCondition" => truth(&self.argument(condition, 0, "predicate_expression")?, at),
            "UnlessCondition" => Ok(!truth(
                &self.argument(condition, 0, "predicate_expression")?,
                at,
            )?),
            "LaunchConfigurationEquals" | "LaunchConfigurationNotEquals" => {
                let name = self.argument(condition, 0, "launch_configuration_name")?;
                let value = self.argument(condition, 1, "expected_value")?;
                let actual = match self.configurations.get(&name) {
                    Some(v) => self.text(v)?,
                    None => String::new(),
                };
                Ok((actual == value) == (condition.name == "LaunchConfigurationEquals"))
            }
            other => Err(needs_python(at, other)),
        }
    }

    fn perform(&mut self, value: &Value) -> Read<()> {
        match value {
            Value::List(actions) | Value::Description(actions) => {
                for action in actions {
                    self.perform(action)?;
                }
                Ok(())
            }
            Value::Call(call) => self.action(call),
            Value::Fail(sentence) => Err(sentence.clone()),
            Value::None => Ok(()),
            _ => Err(needs_python(
                &self.here(),
                "a launch description entry that is not a launch action",
            )),
        }
    }

    fn drop_note(&mut self, line: String) {
        self.report.dropped.push(line);
    }

    fn action(&mut self, call: &Call) -> Read<()> {
        if !self.runs(call)? {
            return Ok(());
        }
        match call.name.as_str() {
            "DeclareLaunchArgument" => {
                let name = self.argument(call, 0, "name")?;
                if !self.configurations.contains_key(&name)
                    && let Some(default) = call.keyword("default_value")
                {
                    let default = self.text(default)?;
                    self.configurations.insert(name, Value::Str(default));
                }
            }
            "SetLaunchConfiguration" => {
                let name = self.argument(call, 0, "name")?;
                let value = call.get(1, "value").cloned().unwrap_or(Value::None);
                // A command stays a command, so a later xacro reads it.
                let value = if command(&value).is_some() {
                    value
                } else {
                    Value::Str(self.text(&value)?)
                };
                self.configurations.insert(name, value);
            }
            "IncludeLaunchDescription" => self.include(call)?,
            "Node" => self.node(call)?,
            "ExecuteProcess" => self.process(call)?,
            "SetEnvironmentVariable"
            | "AppendEnvironmentVariable"
            | "PrependEnvironmentVariable" => self.variable(call)?,
            "TimerAction" => {
                let period = self.argument(call, 0, "period")?;
                self.drop_note(format!(
                    "TimerAction of {period} s: ROSM-2 starts the actions after it observes the world"
                ));
                if let Some(actions) = call.get(1, "actions") {
                    self.perform(actions)?;
                }
            }
            "RegisterEventHandler" => {
                let Some(Value::Call(handler)) = call.get(0, "event_handler") else {
                    return Err(needs_python(
                        &call.at,
                        "an event handler that is not a launch handler",
                    ));
                };
                let actions = match handler.name.as_str() {
                    "OnProcessExit" => handler.keyword("on_exit"),
                    "OnProcessStart" => handler.keyword("on_start"),
                    "OnExecutionComplete" => handler.keyword("on_completion"),
                    "OnShutdown" => {
                        self.drop_note("OnShutdown: ROSM-2 stops the simulation itself".into());
                        return Ok(());
                    }
                    other => return Err(needs_python(&handler.at, other)),
                };
                // A controller spawner in the actions of OnProcessExit keeps
                // the order as a helper `after` (#325).
                let target = match handler.keyword("target_action") {
                    Some(Value::Call(target))
                        if handler.name == "OnProcessExit" && target.name == "Node" =>
                    {
                        Some(self.signature(target)?)
                    }
                    _ => None,
                };
                if target.is_none() {
                    self.drop_note(format!(
                        "{}: ROSM-2 keeps the order of OnProcessExit of a node only; its actions start with the others",
                        handler.name
                    ));
                }
                let outer = std::mem::replace(&mut self.after, target);
                if let Some(actions) = actions {
                    self.perform(actions)?;
                }
                self.after = outer;
            }
            "GroupAction" => {
                // A group scopes the namespace that it pushes.
                let outer = self.namespace.clone();
                if let Some(actions) = call.get(0, "actions") {
                    self.perform(actions)?;
                }
                self.namespace = outer;
            }
            "PushRosNamespace" | "PushROSNamespace" => {
                let namespace = self.argument(call, 0, "namespace")?;
                self.namespace = resolve(&namespace, &self.namespace);
            }
            "LogInfo" => self.drop_note("LogInfo: a log message has no field".into()),
            "GzServer" => {
                let string = match call.keyword("world_sdf_string") {
                    Some(value) => self.text(value)?,
                    None => String::new(),
                };
                if !string.is_empty() {
                    self.report.refused.push(
                        "gz_server world_sdf_string: a world given as text has no file".into(),
                    );
                }
                let world = match call.keyword("world_sdf_file") {
                    Some(value) => self.text(value)?,
                    None => String::new(),
                };
                let others: Vec<&str> = call
                    .kwargs
                    .iter()
                    .map(|(k, _)| k.as_str())
                    .filter(|k| !["world_sdf_file", "world_sdf_string", "condition"].contains(k))
                    .collect();
                if !others.is_empty() {
                    self.drop_note(format!(
                        "gz_server {}: ROSM-2 starts the Gazebo server itself",
                        others.join(", ")
                    ));
                }
                if !world.is_empty() {
                    self.set_world(world, "gz_server");
                } else if string.is_empty() {
                    self.report
                        .refused
                        .push("gz_server names no world_sdf_file".into());
                }
            }
            "RosGzBridge" => self.ros_gz_bridge(call, "ros_gz_bridge")?,
            "GzSpawnModel" => {
                let mut fields = Vec::new();
                for (key, value) in &call.kwargs {
                    if key != "condition" {
                        fields.push((key.clone(), value.clone()));
                    }
                }
                self.spawn_fields(&fields, &call.at)?;
            }
            "SetParameter"
            | "SetRemap"
            | "SetUseSimTime"
            | "Shutdown"
            | "EmitEvent"
            | "LoadComposableNodes" => self.drop_note(format!(
                "{}: it has no field in the simulation configuration",
                call.name
            )),
            other => return Err(needs_python(&call.at, other)),
        }
        Ok(())
    }

    fn include(&mut self, call: &Call) -> Read<()> {
        let source = call
            .get(0, "launch_description_source")
            .or(call.keyword("launch_file_path"))
            .ok_or_else(|| format!("{}: the include names no launch file", call.at))?;
        let path = match source {
            Value::Call(source) if source.name.ends_with("LaunchDescriptionSource") => {
                self.argument(source, 0, "launch_file_path")?
            }
            other => self.text(other)?,
        };
        let mut arguments: Vec<(String, Value)> = Vec::new();
        match call.get(1, "launch_arguments") {
            None | Some(Value::None) => {}
            Some(Value::List(items)) => {
                for item in items {
                    match item {
                        Value::List(pair) if pair.len() == 2 => {
                            arguments.push((self.text(&pair[0])?, pair[1].clone()))
                        }
                        Value::Fail(sentence) => return Err(sentence.clone()),
                        _ => {
                            return Err(needs_python(
                                &call.at,
                                "launch arguments that are not name and value pairs",
                            ));
                        }
                    }
                }
            }
            Some(Value::Dict(items)) => {
                for (key, value) in items {
                    arguments.push((self.text(key)?, value.clone()));
                }
            }
            Some(Value::Fail(sentence)) => return Err(sentence.clone()),
            Some(_) => {
                return Err(needs_python(
                    &call.at,
                    "launch arguments that are not name and value pairs",
                ));
            }
        }
        let file = Path::new(&path);
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ros_gz = |package: &str| {
            file.parent()
                .is_some_and(|p| p.ends_with(format!("{package}/launch")))
        };
        let argument = |name: &str| arguments.iter().find(|(n, _)| n == name).map(|(_, v)| v);
        if ros_gz("ros_gz_sim") && name == "gz_sim.launch.py" {
            self.gz_sim_include = true;
            let gz_args = match argument("gz_args").or(argument("ign_args")) {
                Some(value) => self.text(value)?,
                None => String::new(),
            };
            let words = shell_split(&gz_args).map_err(|e| format!("{}: gz_args: {e}", call.at))?;
            for (other, _) in &arguments {
                if other != "gz_args" && other != "ign_args" {
                    self.drop_note(format!(
                        "argument {other} of the gz_sim.launch.py include: ROSM-2 starts the Gazebo server itself"
                    ));
                }
            }
            self.gz_command(&words, "the gz_sim.launch.py include");
            return Ok(());
        }
        if ros_gz("ros_gz_sim") && name == "gz_server.launch.py" {
            let fields: Vec<(String, Value)> = arguments.clone();
            return self.action(&Call {
                name: "GzServer".into(),
                args: Vec::new(),
                kwargs: fields,
                at: call.at.clone(),
            });
        }
        if ros_gz("ros_gz_sim")
            && (name == "gz_spawn_model.launch.py" || name == "ros_gz_spawn_model.launch.py")
        {
            if name == "ros_gz_spawn_model.launch.py" {
                let bridge = Call {
                    name: "RosGzBridge".into(),
                    args: Vec::new(),
                    kwargs: arguments
                        .iter()
                        .filter(|(n, _)| {
                            ["config_file", "namespace", "bridge_name"].contains(&n.as_str())
                        })
                        .cloned()
                        .collect(),
                    at: call.at.clone(),
                };
                if bridge.keyword("config_file").is_some() {
                    self.ros_gz_bridge(&bridge, "ros_gz_spawn_model.launch.py")?;
                }
            }
            let fields: Vec<(String, Value)> = arguments
                .iter()
                .filter(|(n, _)| !["config_file", "namespace", "bridge_name"].contains(&n.as_str()))
                .cloned()
                .collect();
            return self.spawn_fields(&fields, &call.at);
        }
        if ros_gz("ros_gz_bridge") && name == "ros_gz_bridge.launch.py" {
            let bridge = Call {
                name: "RosGzBridge".into(),
                args: Vec::new(),
                kwargs: arguments,
                at: call.at.clone(),
            };
            return self.ros_gz_bridge(&bridge, "ros_gz_bridge.launch.py");
        }
        self.includes += 1;
        if self.includes > MAX_INCLUDES {
            return Err(format!(
                "{}: more than {MAX_INCLUDES} include files",
                call.at
            ));
        }
        let saved = self.configurations.clone();
        for (name, value) in arguments {
            let value = match command(&value) {
                Some(_) => value,
                None => Value::Str(self.text(&value)?),
            };
            self.configurations.insert(name, value);
        }
        self.read(file)?;
        self.configurations = saved;
        Ok(())
    }

    /// The words of a `gz sim` command line after `gz sim`.
    fn gz_command(&mut self, words: &[String], origin: &str) {
        let mut worlds = Vec::new();
        let mut flags = Vec::new();
        let mut gui = false;
        let mut index = 0;
        while index < words.len() {
            let word = &words[index];
            if word == "-g" {
                gui = true;
            } else if word.starts_with('-') && word.len() > 1 {
                if VALUE_FLAGS.contains(&word.as_str()) && index + 1 < words.len() {
                    flags.push(format!("{word} {}", words[index + 1]));
                    index += 1;
                } else {
                    flags.push(word.clone());
                }
            } else {
                worlds.push(word.clone());
            }
            index += 1;
        }
        if gui && worlds.is_empty() {
            self.drop_note(format!(
                "{origin} with -g: it starts only the Gazebo GUI client, and the window shows the scene"
            ));
            return;
        }
        if gui {
            flags.insert(0, "-g".into());
        }
        for flag in flags {
            let reason = if flag == "-r" {
                "ROSM-2 opens the world paused and runs it on Start"
            } else {
                "it has no field in the simulation configuration"
            };
            self.drop_note(format!("gz sim flag {flag}: {reason}"));
        }
        match worlds.as_slice() {
            [] => self.report.refused.push(format!("{origin} names no world")),
            [world] => self.set_world(world.clone(), origin),
            _ => self.report.refused.push(format!(
                "{origin} names more than one world: {}",
                worlds.join(", ")
            )),
        }
    }

    fn set_world(&mut self, path: String, origin: &str) {
        match &self.world {
            Some(world) => self.report.refused.push(format!(
                "world {path} from {origin}: ROSM-2 opens one world, and {} from {} is first",
                world.path, world.origin
            )),
            None => {
                let xacro = self
                    .xacro_outputs
                    .iter()
                    .find(|(output, _, _)| *output == path)
                    .map(|(_, input, arguments)| (input.clone(), arguments.clone()));
                self.world = Some(World {
                    path,
                    origin: origin.to_owned(),
                    xacro,
                })
            }
        }
    }

    fn process(&mut self, call: &Call) -> Read<()> {
        let words = self.words(call.get(0, "cmd"))?;
        let program = words
            .first()
            .and_then(|w| Path::new(w).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let second = words.get(1).map(String::as_str);
        if (program == "gz" && second == Some("sim"))
            || (program == "ign" && second == Some("gazebo"))
        {
            self.gz_command(
                &words[2..],
                &format!("the process {program} {}", second.unwrap_or_default()),
            );
        } else if let (true, Some(index)) =
            (program == "xacro", words.iter().position(|w| w == "-o"))
            && index + 1 < words.len()
        {
            // `xacro -o <output> <input> name:=value`: a world that gz sim reads (C26).
            let mut rest: Vec<String> = words[1..index].to_vec();
            rest.extend(words[index + 2..].iter().cloned());
            let (arguments, inputs): (Vec<String>, Vec<String>) =
                rest.into_iter().partition(|w| w.contains(":="));
            match inputs.as_slice() {
                [input] => self.xacro_outputs.push((
                    words[index + 1].clone(),
                    PathBuf::from(input),
                    arguments,
                )),
                _ => self.drop_note(format!(
                    "process {}: it has no field in the simulation configuration",
                    words.join(" ")
                )),
            }
        } else {
            self.drop_note(format!(
                "process {}: it has no field in the simulation configuration",
                words.join(" ")
            ));
        }
        Ok(())
    }

    /// A command line as words: an XML command line is split like a shell
    /// line, and a Python list gives one word for each item.
    fn words(&self, value: Option<&Value>) -> Read<Vec<String>> {
        let mut words = Vec::new();
        for value in self.values(value)? {
            words.push(self.text(&value)?);
        }
        Ok(words)
    }

    /// A list of values; an XML command line is split into words first.
    fn values(&self, value: Option<&Value>) -> Read<Vec<Value>> {
        Ok(match value {
            None | Some(Value::None) => Vec::new(),
            Some(Value::List(items)) => {
                // An inner list is one value made of parts, as launch reads it.
                let mut values = Vec::new();
                for item in items {
                    match item {
                        Value::Call(call) if call.name == "CommandLine" => {
                            values.extend(self.values(Some(item))?)
                        }
                        _ => values.push(item.clone()),
                    }
                }
                values
            }
            Some(Value::Call(call)) if call.name == "CommandLine" => {
                let text = self.argument(call, 0, "value")?;
                shell_split(&text)
                    .map_err(|e| format!("{}: {e}", call.at))?
                    .into_iter()
                    .map(Value::Str)
                    .collect()
            }
            Some(other) => vec![other.clone()],
        })
    }

    /// `parameters=[{...}, ...]` as name and value pairs.
    fn parameters(&mut self, call: &Call, node: &str) -> Read<Vec<(String, Value)>> {
        let mut parameters = Vec::new();
        for item in self.values(call.keyword("parameters"))? {
            match item {
                Value::Dict(items) => {
                    for (key, value) in items {
                        parameters.push((self.text(&key)?, value));
                    }
                }
                Value::Fail(sentence) => return Err(sentence),
                other => {
                    let file = self.text(&other)?;
                    self.drop_note(format!("parameter file {file} of {node}: the converter reads parameters given in the launch file only"));
                }
            }
        }
        Ok(parameters)
    }

    fn node(&mut self, call: &Call) -> Read<()> {
        let package = self.argument(call, usize::MAX, "package")?;
        let executable = match call
            .keyword("executable")
            .or(call.keyword("node_executable"))
        {
            Some(value) => self.text(value)?,
            None => return Err(format!("{}: Node has no executable", call.at)),
        };
        let node = format!("{package}/{executable}");
        let namespace = self.node_namespace(call)?;
        let spawner = package == "controller_manager" && executable.starts_with("spawner");
        if self.after.is_some() && !spawner {
            self.drop_note(format!(
                "node {node} in OnProcessExit: ROSM-2 keeps the order of controller spawners only; it starts with the others"
            ));
        }
        match (package.as_str(), executable.as_str()) {
            ("ros_gz_bridge", "parameter_bridge") => self.parameter_bridge(call, &node, &namespace),
            ("ros_gz_image", "image_bridge") => {
                for topic in self.words(call.keyword("arguments"))? {
                    if topic == "--ros-args" {
                        break;
                    }
                    self.image_bridge_topics.push(resolve(&topic, &namespace));
                    self.entries.push(Entry {
                        ros_topic: topic.clone(),
                        gz_topic: topic,
                        ros_type: "sensor_msgs/msg/Image".into(),
                        gz_type: "gz.msgs.Image".into(),
                        direction: Direction::GzToRos,
                        depth: None,
                        qos_profile: None,
                        frame_id: None,
                        namespace: namespace.clone(),
                        expand: false,
                    });
                }
                Ok(())
            }
            ("ros_gz_sim", "create") => {
                self.create(call)?;
                let signature = self.signature(call)?;
                if let Some(spawn) = self.spawns.last_mut() {
                    spawn.namespace = namespace;
                    spawn.signature = signature;
                }
                Ok(())
            }
            ("robot_state_publisher", "robot_state_publisher") => {
                let mut description = None;
                let mut parameters = Vec::new();
                for (name, value) in self.parameters(call, &node)? {
                    if name == "robot_description" {
                        description = Some(self.freeze(&value)?);
                    } else {
                        parameters.push((name, self.text(&value)?));
                    }
                }
                for word in self.words(call.keyword("arguments"))? {
                    if description.is_none() && !word.starts_with('-') {
                        description = Some(Value::FileText(word.into()));
                    }
                }
                let name = match call.keyword("name") {
                    Some(value) => self.text(value)?,
                    None => "robot_state_publisher".into(),
                };
                let remappings = self.remappings(call)?;
                self.publishers.push(Publisher {
                    description,
                    parameters,
                    remappings,
                    node: resolve(&name, &namespace),
                    namespace,
                });
                Ok(())
            }
            ("controller_manager", "spawner" | "spawner.py") => {
                let words = self.words(call.keyword("arguments"))?;
                let signature = self.signature(call)?;
                self.spawners.push(Spawner {
                    words,
                    namespace,
                    signature,
                    after: self.after.clone(),
                });
                Ok(())
            }
            _ => {
                self.drop_note(format!(
                    "node {node}: it has no field in the simulation configuration"
                ));
                Ok(())
            }
        }
    }

    /// The ROS namespace of a node: its own, expanded in the pushed one.
    fn node_namespace(&self, call: &Call) -> Read<String> {
        Ok(match call.keyword("namespace") {
            Some(value) => resolve(&self.text(value)?, &self.namespace),
            None => self.namespace.clone(),
        })
    }

    /// What identifies a node as an `OnProcessExit` target: its namespace,
    /// package, executable and arguments, or its place when an argument
    /// has no text.
    fn signature(&self, call: &Call) -> Read<String> {
        let text = |keyword: &str| match call.keyword(keyword) {
            Some(value) => self.text(value),
            None => Ok(String::new()),
        };
        let arguments = self
            .words(call.keyword("arguments"))
            .map(|words| words.join(" "))
            .unwrap_or_else(|_| call.at.clone());
        Ok(format!(
            "{} {}/{}{} {arguments}",
            self.node_namespace(call)?,
            text("package")?,
            text("executable")?,
            text("node_executable")?
        ))
    }

    fn remappings(&self, call: &Call) -> Read<Vec<(String, String)>> {
        let mut remappings = Vec::new();
        for item in self.values(call.keyword("remappings"))? {
            match item {
                Value::List(pair) if pair.len() == 2 => {
                    remappings.push((self.text(&pair[0])?, self.text(&pair[1])?))
                }
                Value::Fail(sentence) => return Err(sentence),
                _ => return Err(needs_python(&call.at, "a remapping that is not a pair")),
            }
        }
        Ok(remappings)
    }

    fn parameter_bridge(&mut self, call: &Call, node: &str, namespace: &str) -> Read<()> {
        let mut parameters = self.parameters(call, node)?;
        let mut remappings = self.remappings(call)?;
        let words = self.words(call.keyword("arguments"))?;
        let mut entries = Vec::new();
        let mut index = 0;
        let mut ros_arguments = false;
        while index < words.len() {
            let word = &words[index];
            let next = words.get(index + 1);
            match (ros_arguments, word.as_str()) {
                (_, "--ros-args") => ros_arguments = true,
                (true, "--") => ros_arguments = false,
                (true, "-p" | "--param") => {
                    if let Some((name, value)) = next.and_then(|n| n.split_once(":=")) {
                        parameters.push((name.to_owned(), Value::Str(value.to_owned())));
                    }
                    index += 1;
                }
                (true, "-r" | "--remap") => {
                    if let Some((from, to)) = next.and_then(|n| n.split_once(":=")) {
                        remappings.push((from.to_owned(), to.to_owned()));
                    }
                    index += 1;
                }
                (true, other) => {
                    self.drop_note(format!("ROS argument {other} of {node}: it has no field"))
                }
                (false, entry) => match cli_entry(entry) {
                    Some(entry) => entries.push(entry),
                    None => self
                        .report
                        .skipped
                        .push(format!("{entry}: not a bridge entry")),
                },
            }
            index += 1;
        }
        let mut expand = false;
        for (name, value) in parameters {
            let text = self.text(&value)?;
            match name.as_str() {
                "config_file" => entries.extend(self.config_file(&text)?),
                "expand_gz_topic_names" => expand = truth(&text, &call.at).unwrap_or(false),
                "use_sim_time" => {}
                _ if name.starts_with("qos_overrides.") => self.overrides.push((name, text)),
                _ => self.drop_note(format!("parameter {name} of {node}: it has no field")),
            }
        }
        for mut entry in entries {
            let ros = entry.ros_topic.trim_start_matches('/').to_owned();
            if let Some((_, to)) = remappings
                .iter()
                .find(|(from, _)| from.trim_start_matches('/') == ros)
            {
                entry.ros_topic = to.clone();
            }
            entry.namespace = namespace.to_owned();
            entry.expand = expand;
            self.entries.push(entry);
        }
        Ok(())
    }

    fn ros_gz_bridge(&mut self, call: &Call, origin: &str) -> Read<()> {
        let namespace = self.node_namespace(call)?;
        let parameters = self.parameters(call, origin)?;
        for (name, value) in parameters {
            let text = self.text(&value)?;
            if name.starts_with("qos_overrides.") {
                self.overrides.push((name, text));
            } else if name != "use_sim_time" {
                self.drop_note(format!("parameter {name} of {origin}: it has no field"));
            }
        }
        let others: Vec<&str> = call
            .kwargs
            .iter()
            .map(|(k, _)| k.as_str())
            .filter(|k| !["config_file", "namespace", "parameters", "condition"].contains(k))
            .collect();
        if !others.is_empty() {
            self.drop_note(format!(
                "{origin} {}: ROSM-2 runs its own bridge",
                others.join(", ")
            ));
        }
        let file = match call.keyword("config_file") {
            Some(value) => self.text(value)?,
            None => String::new(),
        };
        if file.is_empty() {
            self.report
                .refused
                .push(format!("{origin} names no config_file"));
            return Ok(());
        }
        let entries = self.config_file(&file)?;
        self.entries.extend(entries.into_iter().map(|entry| Entry {
            namespace: namespace.clone(),
            ..entry
        }));
        Ok(())
    }

    /// The entries of a bridge YAML `config_file`, read as data.
    fn config_file(&mut self, file: &str) -> Read<Vec<Entry>> {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) => {
                self.report
                    .refused
                    .push(format!("bridge config_file {file}: {error}"));
                return Ok(Vec::new());
            }
        };
        let items: Vec<serde_yaml::Mapping> = match serde_yaml::from_str(&text) {
            Ok(items) => items,
            Err(error) => {
                self.report.refused.push(format!(
                    "bridge config_file {file}: not a list of entries: {error}"
                ));
                return Ok(Vec::new());
            }
        };
        let mut entries = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let field = |name: &str| -> Option<String> {
                item.get(name).and_then(|v| match v {
                    serde_yaml::Value::String(s) => Some(s.clone()),
                    serde_yaml::Value::Number(n) => Some(n.to_string()),
                    serde_yaml::Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                })
            };
            let label = field("topic_name")
                .or(field("ros_topic_name"))
                .or(field("service_name"))
                .unwrap_or_else(|| format!("entry {} of {file}", index + 1));
            if field("service_name").is_some() {
                self.report
                    .skipped
                    .push(format!("{label}: a service has no bridge kind"));
                continue;
            }
            let (Some(ros_type), Some(gz_type)) = (field("ros_type_name"), field("gz_type_name"))
            else {
                self.report.skipped.push(format!(
                    "{label}: the entry has no ros_type_name or gz_type_name"
                ));
                continue;
            };
            let (Some(ros_topic), Some(gz_topic)) = (
                field("ros_topic_name").or(field("topic_name")),
                field("gz_topic_name").or(field("topic_name")),
            ) else {
                self.report
                    .skipped
                    .push(format!("{label}: the entry has no topic name"));
                continue;
            };
            let direction = match field("direction").as_deref() {
                None | Some("BIDIRECTIONAL") => Direction::Both,
                Some("GZ_TO_ROS") => Direction::GzToRos,
                Some("ROS_TO_GZ") => Direction::RosToGz,
                Some(other) => {
                    self.report
                        .skipped
                        .push(format!("{label}: the direction {other} is not known"));
                    continue;
                }
            };
            if field("lazy").as_deref() == Some("true") {
                self.drop_note(format!("lazy of {label}: ROSM-2 bridges the topic at once"));
            }
            let queue = if direction == Direction::RosToGz {
                "subscriber_queue"
            } else {
                "publisher_queue"
            };
            let depth = field(queue).and_then(|d| d.parse().ok());
            for key in item.keys().filter_map(|k| k.as_str()) {
                if ![
                    "topic_name",
                    "ros_topic_name",
                    "gz_topic_name",
                    "ros_type_name",
                    "gz_type_name",
                    "direction",
                    "lazy",
                    "publisher_queue",
                    "subscriber_queue",
                    "qos_profile",
                    "frame_id",
                ]
                .contains(&key)
                {
                    self.drop_note(format!("{key} of {label}: it has no field"));
                }
            }
            entries.push(Entry {
                ros_topic,
                gz_topic,
                ros_type,
                gz_type,
                direction,
                depth,
                qos_profile: field("qos_profile"),
                frame_id: field("frame_id"),
                namespace: String::new(),
                expand: false,
            });
        }
        Ok(entries)
    }

    fn create(&mut self, call: &Call) -> Read<()> {
        let mut fields: Vec<(String, Value)> = Vec::new();
        let words = self.values(call.keyword("arguments"))?;
        let mut index = 0;
        while index < words.len() {
            let flag = self.text(&words[index])?;
            let flag = flag.trim_start_matches('-').replace('-', "_");
            let takes_value = [
                "world", "file", "param", "string", "topic", "name", "x", "y", "z", "R", "P", "Y",
            ]
            .contains(&flag.as_str());
            if takes_value && index + 1 < words.len() {
                fields.push((flag, words[index + 1].clone()));
                index += 1;
            } else if flag == "allow_renaming" {
                let value = match words.get(index + 1).map(|w| self.text(w)).transpose()? {
                    Some(v) if v == "true" || v == "false" => {
                        index += 1;
                        v
                    }
                    _ => "true".into(),
                };
                fields.push((flag, Value::Str(value)));
            } else if flag == "ros_args" {
                break;
            } else {
                self.drop_note(format!("create argument {flag}: it has no field"));
            }
            index += 1;
        }
        // A parameter wins over its flag when it is set (create.cpp lines 230–242).
        for (name, value) in self.parameters(call, "ros_gz_sim/create")? {
            if name != "use_sim_time" {
                fields.push((name, value));
            }
        }
        self.spawn_fields(&fields, &call.at)
    }

    /// One spawned model from `create` flags and parameters, the I2 include
    /// or `<gz_spawn_model>`; later fields win when they are set.
    fn spawn_fields(&mut self, fields: &[(String, Value)], at: &str) -> Read<()> {
        let mut spawn = Spawn {
            name: String::new(),
            file: None,
            string: None,
            topic: None,
            pose: [0.0; 6],
            at: at.to_owned(),
            namespace: self.namespace.clone(),
            signature: String::new(),
        };
        let mut renaming = false;
        for (key, value) in fields {
            let pose = ["x", "y", "z", "R", "P", "Y", "roll", "pitch", "yaw"]
                .iter()
                .position(|k| k == key);
            if key == "string" || key == "model_string" {
                if !matches!(value, Value::Str(s) if s.is_empty()) {
                    spawn.string = Some(self.freeze(value)?);
                }
                continue;
            }
            let text = self.text(value)?;
            if text.is_empty() {
                continue;
            }
            match (key.as_str(), pose) {
                (_, Some(index)) => {
                    let number: f64 = text.trim().parse().map_err(|_| {
                        format!("{at}: the pose value {key} {text} is not a number")
                    })?;
                    if !number.is_finite() {
                        return Err(format!("{at}: the pose value {key} {text} is not finite"));
                    }
                    if number != 0.0 {
                        spawn.pose[if index < 6 { index } else { index - 3 }] = number;
                    }
                }
                ("name" | "entity_name", _) => spawn.name = text,
                ("file", _) => spawn.file = Some(text),
                ("topic", _) => spawn.topic = Some(text),
                ("allow_renaming", _) => renaming = truth(&text, at).unwrap_or(false),
                ("world", _) => {
                    self.drop_note(format!("create world {text}: ROSM-2 opens one world"))
                }
                (other, _) => self.drop_note(format!("create {other}: it has no field")),
            }
        }
        if renaming {
            self.drop_note(format!(
                "allow_renaming of model {}: ROSM-2 spawns with no renaming",
                spawn.name
            ));
        }
        self.spawns.push(spawn);
        Ok(())
    }

    fn variable(&mut self, call: &Call) -> Read<()> {
        let name = self.argument(call, 0, "name")?;
        let value = self.argument(call, 1, "value")?;
        if name != "GZ_SIM_RESOURCE_PATH" {
            self.drop_note(format!(
                "environment variable {name}: it has no field in the simulation configuration"
            ));
            return Ok(());
        }
        let why = match call.name.as_str() {
            "AppendEnvironmentVariable" => "AppendEnvironmentVariable".to_owned(),
            other => format!("{other} became an append"),
        };
        for folder in value.split(':').filter(|f| !f.is_empty()) {
            self.resource_paths.push((folder.to_owned(), why.clone()));
        }
        Ok(())
    }

    /// A robot description with its launch arguments read now, while the
    /// file that gives them is the one being read: a command keeps its
    /// words for xacro, a file read keeps its path, the rest is text.
    fn freeze(&self, value: &Value) -> Read<Value> {
        if let Value::Call(call) = value
            && call.name == "LaunchConfiguration"
            && let Some(stored) =
                self.configurations
                    .get(&self.argument(call, 0, "variable_name")?)
            && command(stored).is_some()
        {
            return self.freeze(stored);
        }
        if let Some(parts) = command(value) {
            let mut text = String::new();
            for part in parts {
                text += &self.text(part)?;
            }
            return Ok(Value::Call(Call {
                name: "Command".into(),
                args: vec![Value::Str(text)],
                kwargs: Vec::new(),
                at: self.here(),
            }));
        }
        Ok(match value {
            Value::FileText(_) => value.clone(),
            Value::List(items) if items.len() == 1 && matches!(items[0], Value::FileText(_)) => {
                items[0].clone()
            }
            other => Value::Str(self.text(other)?),
        })
    }

    /// The file of a robot description: a file the launch file reads, or
    /// text that the converter writes beside the output, or xacro output.
    /// The inner error is a part that is refused.
    fn description(
        &self,
        value: &Value,
        stem: &str,
        files: &mut Vec<(String, String)>,
        notes: &mut Vec<String>,
    ) -> Read<Result<String, String>> {
        if let Some(words) = command(value) {
            let mut text = Vec::new();
            for word in words {
                text.push(self.text(word)?);
            }
            let words = shell_split(&text.concat()).map_err(|e| format!("{}: {e}", self.here()))?;
            let program = words
                .first()
                .and_then(|w| Path::new(w).file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if program != "xacro" {
                return Ok(Err(format!(
                    "the robot description runs {program}, which is not xacro"
                )));
            }
            let (mut input, mut arguments) = (None, Vec::new());
            for word in &words[1..] {
                if word.contains(":=") {
                    arguments.push(word.clone());
                } else if word.starts_with('-') || input.is_some() {
                    return Ok(Err(format!(
                        "xacro argument {word} is not a file or a name:=value pair"
                    )));
                } else {
                    input = Some(word.clone());
                }
            }
            let Some(input) = input else {
                return Ok(Err("xacro names no file".into()));
            };
            let input = PathBuf::from(input);
            let output = (self.environment.xacro)(&input, &arguments)?;
            let base = input
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let extension = if base.contains(".sdf") { "sdf" } else { "urdf" };
            let name = format!("{stem}.{extension}");
            notes.push(format!(
                "{name} from xacro {}{}",
                input.display(),
                arguments
                    .iter()
                    .map(|a| format!(" {a}"))
                    .collect::<String>()
            ));
            files.push((name.clone(), output));
            return Ok(Ok(name));
        }
        match value {
            Value::FileText(path) => Ok(Ok(path.display().to_string())),
            Value::Fail(sentence) => Err(sentence.clone()),
            other => {
                let text = self.text(other)?;
                if !text.trim_start().starts_with('<') {
                    return Ok(Err("the robot description is not XML".into()));
                }
                let name = format!("{stem}.urdf");
                notes.push(format!(
                    "{name} from the robot description text in the launch file"
                ));
                files.push((name.clone(), text));
                Ok(Ok(name))
            }
        }
    }

    fn finish(mut self, record: &[String]) -> Read<Conversion> {
        let mut files: Vec<(String, String)> = Vec::new();
        let mut converted = Vec::new();
        let mut written = Vec::new();
        // World.
        let world_path = self.world.as_ref().map(|w| w.path.clone());
        for (output, input, _) in std::mem::take(&mut self.xacro_outputs) {
            if world_path.as_ref() != Some(&output) {
                self.drop_note(format!(
                    "process xacro of {}: gz sim does not read its output",
                    input.display()
                ));
            }
        }
        let world = match self.world.take() {
            None => {
                self.report.refused.push(
                    "world: the launch file starts no world; write the world path before you open the file".into(),
                );
                String::new()
            }
            Some(World {
                xacro: Some((input, arguments)),
                origin,
                ..
            }) => {
                let text = (self.environment.xacro)(&input, &arguments)?;
                let name = input
                    .file_name()
                    .map(|n| n.to_string_lossy().trim_end_matches(".xacro").to_owned())
                    .unwrap_or_default();
                converted.push(format!(
                    "world {name} from xacro {}{} ({origin})",
                    input.display(),
                    arguments
                        .iter()
                        .map(|a| format!(" {a}"))
                        .collect::<String>()
                ));
                files.push((name.clone(), text));
                name
            }
            Some(world) => {
                let path = self.find_world(&world.path);
                match &path {
                    Some(path) => converted.push(format!("world {path} from {}", world.origin)),
                    None if Path::new(&world.path).is_absolute() => self
                        .report
                        .refused
                        .push(format!("world {}: the file does not exist", world.path)),
                    None => self.report.refused.push(format!(
                        "world {}: no file of that name is in the Gazebo worlds folder or the resource paths",
                        world.path
                    )),
                }
                path.unwrap_or(world.path)
            }
        };
        // Models.
        let mut models: Vec<Model> = Vec::new();
        let mut used: Vec<(usize, String)> = Vec::new();
        let spawns = std::mem::take(&mut self.spawns);
        for spawn in &spawns {
            let name = &model_name(&spawn.namespace, &spawn.name);
            if spawn.name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                self.report.refused.push(format!(
                    "model {name:?} at {}: a model name uses only ASCII letters, digits and underscores",
                    spawn.at
                ));
                continue;
            }
            if models.iter().any(|m| &m.name == name) {
                self.report
                    .refused
                    .push(format!("model {name}: the name is spawned twice"));
                continue;
            }
            let source = if let Some(file) = &spawn.file {
                if file == &world {
                    self.drop_note(format!(
                        "model {name}: its file is the world file, which the world already loads"
                    ));
                    continue;
                }
                Ok(file.clone())
            } else if let Some(string) = &spawn.string {
                self.description(string, name, &mut files, &mut written)?
            } else if let Some(topic) = &spawn.topic {
                // The publisher whose robot_description is the topic that create reads.
                let topic = resolve(topic, &spawn.namespace);
                if let Some(index) = self.publishers.iter().position(|p| {
                    p.description.is_some() && resolve("robot_description", &p.namespace) == topic
                }) {
                    let description = self.publishers[index]
                        .description
                        .clone()
                        .unwrap_or(Value::None);
                    match used.iter().find(|(i, _)| *i == index) {
                        Some((_, file)) => Ok(file.clone()),
                        None => {
                            let result =
                                self.description(&description, name, &mut files, &mut written)?;
                            if let Ok(file) = &result {
                                used.push((index, file.clone()));
                            }
                            result
                        }
                    }
                } else {
                    Err(format!(
                        "it reads the topic {topic}, which no robot_state_publisher of the launch file gives"
                    ))
                }
            } else {
                Err("create names no -file, -string or -topic".into())
            };
            let source = match source {
                Ok(source) => source,
                Err(reason) => {
                    self.report.refused.push(format!("model {name}: {reason}"));
                    continue;
                }
            };
            let [x, y, z, roll, pitch, yaw] = spawn.pose;
            let origin = match spawn.namespace.as_str() {
                "" => String::new(),
                namespace => format!(" (-name {} in namespace {namespace})", spawn.name),
            };
            converted.push(format!(
                "model {name}{origin} from {source} at x {} y {} z {} roll {} pitch {} yaw {}",
                python_float(x),
                python_float(y),
                python_float(z),
                python_float(roll),
                python_float(pitch),
                python_float(yaw)
            ));
            models.push(Model {
                name: name.clone(),
                source,
                pose: Pose {
                    position: [Finite(x), Finite(y), Finite(z)],
                    orientation: quaternion(roll, pitch, yaw).map(Finite),
                },
            });
        }
        // Helpers.
        let mut helpers: Vec<Helper> = Vec::new();
        let publishers = std::mem::take(&mut self.publishers);
        for (index, publisher) in publishers.iter().enumerate() {
            let base = model_name(&publisher.namespace, "rsp");
            let name = if !helpers.iter().any(|h| h.name == base) {
                base
            } else {
                format!("{base}_{}", index + 1)
            };
            let stem = model_name(&publisher.namespace, "robot_description");
            let file = match (
                used.iter().find(|(i, _)| *i == index),
                &publisher.description,
            ) {
                (Some((_, file)), _) => Ok(file.clone()),
                (None, Some(description)) => {
                    self.description(description, &stem, &mut files, &mut written)?
                }
                (None, None) => Err("it has no robot_description".into()),
            };
            let file = match file {
                Ok(file) => file,
                Err(reason) => {
                    self.report
                        .refused
                        .push(format!("helper {name} (robot_state_publisher): {reason}"));
                    continue;
                }
            };
            let mut argv: Vec<String> = [
                "ros2",
                "run",
                "robot_state_publisher",
                "robot_state_publisher",
            ]
            .map(String::from)
            .to_vec();
            argv.push(file.clone());
            let mut ros = Vec::new();
            for (key, value) in &publisher.parameters {
                ros.extend(["-p".to_owned(), format!("{key}:={value}")]);
            }
            for (from, to) in &publisher.remappings {
                ros.extend(["-r".to_owned(), format!("{from}:={to}")]);
            }
            if !publisher.namespace.is_empty() {
                ros.extend(["-r".to_owned(), format!("__ns:={}", publisher.namespace)]);
            }
            if !ros.is_empty() {
                argv.push("--ros-args".into());
                argv.append(&mut ros);
            }
            converted.push(format!("helper {name}: robot_state_publisher with {file}"));
            helpers.push(Helper {
                name,
                argv,
                node: Some(publisher.node.clone()),
                after: None,
            });
        }
        self.spawner_helpers(&spawns, &models, &mut helpers, &mut converted);
        converted.extend(written);
        // Bridge.
        let mappings = self.mappings(&mut converted);
        let scope_topics: Vec<String> = mappings.iter().map(|m| m.ros_topic.clone()).collect();
        if scope_topics.is_empty() {
            self.report.refused.push(
                "scope_topics: the launch file bridges no topic; write the topics to watch before you open the file".into(),
            );
        }
        // image_bridge publishes through image_transport, so each transport
        // plugin of the environment adds a topic. The bridge gives the raw
        // image, and a republish helper gives the compressed one (#327).
        if self
            .environment
            .share("compressed_image_transport")
            .is_some()
        {
            for topic in std::mem::take(&mut self.image_bridge_topics) {
                let name = format!("{}_compressed", topic.trim_matches('/').replace('/', "_"));
                let argv = [
                    "ros2",
                    "run",
                    "image_transport",
                    "republish",
                    "--ros-args",
                    "-p",
                    "in_transport:=raw",
                    "-p",
                    "out_transport:=compressed",
                    "-r",
                    &format!("in:={topic}"),
                    "-r",
                    &format!("out/compressed:={topic}/compressed"),
                    "-r",
                    &format!("__node:={name}"),
                ]
                .map(String::from)
                .to_vec();
                converted.push(format!(
                    "helper {name}: image_transport republish of {topic} to {topic}/compressed, as image_bridge publishes it with the compressed_image_transport plugin"
                ));
                helpers.push(Helper {
                    node: Some(format!("/{name}")),
                    name,
                    argv,
                    after: None,
                });
            }
        }
        for topic in record {
            converted.push(format!("record topic {topic}"));
        }
        // Resource paths.
        let resource_paths = self.resource_folders(&mut converted);
        let world_text = match files.iter().find(|(name, _)| *name == world) {
            Some((_, text)) => Some(text.clone()),
            None => fs::read_to_string(&world).ok(),
        };
        let initial_state = self.initial_state(world_text, &resource_paths, &mut converted);
        // A robot with the gz_ros2_control plugin needs the package in the
        // environment, because the server loads the plugin from it (#325).
        for model in &models {
            let text = match files.iter().find(|(name, _)| *name == model.source) {
                Some((_, text)) => Some(text.clone()),
                None => fs::read_to_string(&model.source).ok(),
            };
            if text.is_some_and(|t| GZ_ROS2_CONTROL_PLUGINS.iter().any(|p| t.contains(p))) {
                if self.environment.share("gz_ros2_control").is_none() {
                    return Err(fill(NO_GZ_ROS2_CONTROL, &[("model", &model.name)]));
                }
                converted.push(format!(
                    "model {} uses the gz_ros2_control plugin, which the environment has",
                    model.name
                ));
            }
        }
        let bridge = (!mappings.is_empty()).then_some(MappingSet {
            version: 1,
            mappings,
        });
        if let Some(set) = &bridge {
            set.validate()
                .map_err(|e| format!("the converted bridge is not valid: {e}"))?;
        }
        let configuration = Configuration {
            version: 3,
            world,
            world_name: None,
            initial_state,
            scope_topics,
            record_topics: record.to_vec(),
            harmonic_prefix: None,
            models,
            helpers,
            resource_paths,
            bridge,
        };
        let mut report = self.report;
        converted.append(&mut report.converted);
        report.converted = converted;
        Ok(Conversion {
            configuration: write(&configuration),
            files,
            report,
        })
    }

    /// The controller spawners as helpers (#325): `ros2 run controller_manager
    /// spawner` with the launch file's arguments, in the robot's namespace.
    /// A spawner in `OnProcessExit` of a `create` node waits for that model,
    /// and in `OnProcessExit` of a spawner for its exit. A predecessor is
    /// always declared before the helper that waits for it.
    fn spawner_helpers(
        &mut self,
        spawns: &[Spawn],
        models: &[Model],
        helpers: &mut Vec<Helper>,
        converted: &mut Vec<String>,
    ) {
        let spawners = std::mem::take(&mut self.spawners);
        let mut names: Vec<String> = Vec::new();
        for spawner in &spawners {
            let controller: String = spawner
                .words
                .first()
                .map(|w| {
                    w.chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect()
                })
                .unwrap_or_else(|| "spawner".into());
            let base = model_name(&spawner.namespace, &controller);
            let mut name = base.clone();
            let mut count = 1;
            while names.contains(&name) || helpers.iter().any(|h| h.name == name) {
                count += 1;
                name = format!("{base}_{count}");
            }
            names.push(name);
        }
        let after = |target: &str| -> Option<After> {
            if let Some(spawn) = spawns.iter().find(|s| s.signature == target) {
                let model = model_name(&spawn.namespace, &spawn.name);
                return models.iter().any(|m| m.name == model).then_some(After {
                    helper: None,
                    model: Some(model),
                    on: AfterEvent::Spawned,
                });
            }
            let index = spawners.iter().position(|s| s.signature == target)?;
            Some(After {
                helper: Some(names[index].clone()),
                model: None,
                on: AfterEvent::Exit,
            })
        };
        let mut waiting: Vec<usize> = (0..spawners.len()).collect();
        while !waiting.is_empty() {
            // The first spawner whose predecessor is declared; a cycle starts with the others.
            let ready = |index: &usize| match spawners[*index].after.as_deref().and_then(after) {
                Some(After {
                    helper: Some(helper),
                    ..
                }) => helpers.iter().any(|h| h.name == helper),
                _ => true,
            };
            let position = waiting.iter().position(ready).unwrap_or(0);
            let index = waiting.remove(position);
            let spawner = &spawners[index];
            let mut wait = spawner.after.as_deref().and_then(after);
            if wait
                .as_ref()
                .and_then(|a| a.helper.as_ref())
                .is_some_and(|h| !helpers.iter().any(|helper| &helper.name == h))
            {
                wait = None;
            }
            let order = match (&spawner.after, &wait) {
                (
                    _,
                    Some(After {
                        model: Some(model), ..
                    }),
                ) => format!(" after model {model} is spawned"),
                (
                    _,
                    Some(After {
                        helper: Some(helper),
                        ..
                    }),
                ) => format!(" after helper {helper} exits"),
                (Some(_), _) => {
                    self.drop_note(format!(
                        "OnProcessExit order of helper {}: its target is not a converted model or spawner, so it starts with the others",
                        names[index]
                    ));
                    String::new()
                }
                (None, _) => String::new(),
            };
            let mut argv: Vec<String> = ["ros2", "run", "controller_manager", "spawner"]
                .map(String::from)
                .to_vec();
            argv.extend(spawner.words.iter().cloned());
            if !spawner.namespace.is_empty() {
                argv.extend([
                    "--ros-args".to_owned(),
                    "-r".to_owned(),
                    format!("__ns:={}", spawner.namespace),
                ]);
            }
            converted.push(format!(
                "helper {}: controller spawner {}{order}",
                names[index],
                spawner.words.join(" ")
            ));
            helpers.push(Helper {
                name: names[index].clone(),
                argv,
                node: None,
                after: wait,
            });
        }
    }

    /// The world file, as Gazebo finds it: the path, or a name in the worlds
    /// folder, the resource paths or the package model folders.
    fn find_world(&self, path: &str) -> Option<String> {
        let candidate = Path::new(path);
        if candidate.is_file() {
            return Some(path.to_owned());
        }
        if candidate.is_absolute() {
            return None;
        }
        let mut folders = vec![
            self.environment
                .runtime_prefix
                .join("share/gz/gz-sim8/worlds"),
        ];
        folders.extend(self.resource_paths.iter().map(|(f, _)| PathBuf::from(f)));
        folders.extend(self.default_model_folders());
        folders
            .iter()
            .map(|folder| folder.join(path))
            .find(|file| file.is_file())
            .map(|file| file.display().to_string())
    }

    /// The world-frame poses of the world's models, when the world includes
    /// a model: ROSM-2 derives them itself only for a world with no
    /// `<include>` (reset.md). An included model's name is its `<name>`, or
    /// the name in the model file that `model://` finds in the resource
    /// paths. A pose that is not a plain world-frame pose, or an include
    /// that is not found, gives no `initial_state` and a refused line.
    fn initial_state(
        &mut self,
        text: Option<String>,
        resource_paths: &[String],
        converted: &mut Vec<String>,
    ) -> Option<Vec<InitialPose>> {
        let text = text?;
        let text = rosm_runtime::world::gazebo_comments(&text);
        let document = roxmltree::Document::parse(&text).ok()?;
        let world_element = document
            .root_element()
            .children()
            .find(|n| n.has_tag_name("world"))?;
        if !world_element.children().any(|n| n.has_tag_name("include")) {
            return None;
        }
        let mut folders: Vec<PathBuf> = resource_paths.iter().map(PathBuf::from).collect();
        folders.extend(
            self.environment
                .environment
                .get("GZ_SIM_RESOURCE_PATH")
                .into_iter()
                .flat_map(|v| v.split(':'))
                .filter(|f| !f.is_empty())
                .map(PathBuf::from),
        );
        folders.extend(self.default_model_folders());
        let child = |node: roxmltree::Node, tag: &str| {
            node.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .map(|t| t.trim().to_owned())
        };
        let mut poses = Vec::new();
        for node in world_element
            .children()
            .filter(|n| n.has_tag_name("model") || n.has_tag_name("include"))
        {
            let name = if node.has_tag_name("model") {
                node.attribute("name").map(str::to_owned)
            } else {
                let uri = child(node, "uri").unwrap_or_default();
                child(node, "name").or_else(|| {
                    let model = uri.strip_prefix("model://")?;
                    folders.iter().find_map(|folder| {
                        let config =
                            fs::read_to_string(folder.join(model).join("model.config")).ok()?;
                        let config = roxmltree::Document::parse(&config).ok()?;
                        let file = config
                            .descendants()
                            .find(|n| n.has_tag_name("sdf"))?
                            .text()?;
                        let sdf = fs::read_to_string(folder.join(model).join(file.trim())).ok()?;
                        let sdf = rosm_runtime::world::gazebo_comments(&sdf);
                        let sdf = roxmltree::Document::parse(&sdf).ok()?;
                        sdf.descendants()
                            .find(|n| n.has_tag_name("model"))?
                            .attribute("name")
                            .map(str::to_owned)
                    })
                })
            };
            let label = node
                .attribute("name")
                .map(str::to_owned)
                .or_else(|| child(node, "uri"))
                .unwrap_or_default();
            let Some(name) = name else {
                self.report.refused.push(format!(
                    "initial_state: the world includes {label}, and no resource path holds its model; write initial_state by hand"
                ));
                return None;
            };
            let pose = node.children().find(|n| n.has_tag_name("pose"));
            let plain = pose.is_none_or(|p| {
                p.attribute("relative_to")
                    .is_none_or(|r| r.is_empty() || r == "world")
                    && p.attribute("rotation_format")
                        .is_none_or(|f| f == "euler_rpy")
                    && p.attribute("degrees").is_none_or(|d| d == "false")
            });
            let values: Vec<f64> = pose
                .and_then(|p| p.text())
                .unwrap_or("0 0 0 0 0 0")
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            if !plain || values.len() != 6 || values.iter().any(|v| !v.is_finite()) {
                self.report.refused.push(format!(
                    "initial_state: the pose of model {name} is not six world-frame values; write initial_state by hand"
                ));
                return None;
            }
            converted.push(format!(
                "initial_state {name} at x {} y {} z {} roll {} pitch {} yaw {}",
                python_float(values[0]),
                python_float(values[1]),
                python_float(values[2]),
                python_float(values[3]),
                python_float(values[4]),
                python_float(values[5])
            ));
            poses.push(InitialPose {
                name,
                position: [Finite(values[0]), Finite(values[1]), Finite(values[2])],
                orientation: quaternion(values[3], values[4], values[5]).map(Finite),
            });
        }
        Some(poses)
    }

    /// `<runtime>/share/<package>/models`, which the server gets by default.
    fn default_model_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = fs::read_dir(self.environment.runtime_prefix.join("share"))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path().join("models"))
                    .filter(|m| m.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        folders.sort();
        folders
    }

    fn resource_folders(&mut self, converted: &mut Vec<String>) -> Vec<String> {
        let mut candidates = std::mem::take(&mut self.resource_paths);
        // The gz_sim.launch.py include adds each package's gazebo_model_path
        // export without a line in the launch file (spec #320 Q13).
        if self.gz_sim_include {
            for prefix in &self.environment.prefixes {
                let share = prefix.join("share");
                let mut packages: Vec<PathBuf> = fs::read_dir(&share)
                    .map(|entries| entries.flatten().map(|e| e.path()).collect())
                    .unwrap_or_default();
                packages.sort();
                for package in packages {
                    let Ok(text) = fs::read_to_string(package.join("package.xml")) else {
                        continue;
                    };
                    let Ok(document) = roxmltree::Document::parse(&text) else {
                        continue;
                    };
                    let name = package
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    for export in document
                        .descendants()
                        .filter(|n| n.has_tag_name("gazebo_ros"))
                    {
                        for key in ["gazebo_model_path", "gazebo_media_path"] {
                            if let Some(path) = export.attribute(key) {
                                let path =
                                    path.replace("${prefix}", &package.display().to_string());
                                candidates.push((path, format!("{key} export of package {name}")));
                            }
                        }
                    }
                }
            }
        }
        let defaults = self.default_model_folders();
        let worlds = self
            .environment
            .runtime_prefix
            .join("share/gz/gz-sim8/worlds");
        let mut folders: Vec<String> = Vec::new();
        for (folder, why) in candidates {
            let path = Path::new(&folder);
            if folders.contains(&folder) || path == worlds || defaults.iter().any(|d| d == path) {
                continue;
            }
            if !path.is_dir() {
                self.report.refused.push(format!(
                    "resource path {folder} ({why}): the folder does not exist"
                ));
                continue;
            }
            converted.push(format!("resource path {folder} ({why})"));
            folders.push(folder);
        }
        folders
    }

    fn mappings(&mut self, converted: &mut Vec<String>) -> Vec<Mapping> {
        let mut mappings: Vec<Mapping> = Vec::new();
        let entries = std::mem::take(&mut self.entries);
        let mut overridden = vec![false; self.overrides.len()];
        for entry in entries {
            let gz_type = entry.gz_type.replace("ignition.msgs.", "gz.msgs.");
            let ros_type = match entry.ros_type.split('/').collect::<Vec<_>>().as_slice() {
                [package, name] => format!("{package}/msg/{name}"),
                _ => entry.ros_type.clone(),
            };
            // The namespace prefixes a relative ROS name, and a relative
            // Gazebo name when the bridge expands Gazebo names (spec #320 Q7).
            let ros_topic = resolve(&entry.ros_topic, &entry.namespace);
            let gz_topic = match entry.expand {
                true => resolve(&entry.gz_topic, &entry.namespace),
                false => format!("/{}", entry.gz_topic.trim_start_matches('/')),
            };
            // The row of the entry's direction; else the first, whose skip or drop note names its direction.
            let rows = || {
                TYPE_PAIRS
                    .iter()
                    .filter(|(r, g, _, _)| *r == ros_type && *g == gz_type)
            };
            let Some((_, _, kind, carried)) = rows()
                .find(|(_, _, _, carried)| *carried == entry.direction)
                .or_else(|| rows().next())
            else {
                self.report
                    .skipped
                    .push(format!("{ros_topic} {ros_type} ({gz_type}): {NO_KIND}"));
                continue;
            };
            let (kind_direction, lost) = if *carried == Direction::GzToRos {
                ("Gazebo to ROS", "ROS to Gazebo")
            } else {
                ("ROS to Gazebo", "Gazebo to ROS")
            };
            if entry.direction == Direction::Both {
                // A pair with a kind for each direction still gets one mapping: a topic has one.
                let why = if rows().count() > 1 {
                    format!(
                        "a topic has one mapping, and its {} kind carries {kind_direction}",
                        kind_name(kind)
                    )
                } else {
                    format!("the {} kind carries {kind_direction} only", kind_name(kind))
                };
                self.drop_note(format!(
                    "the {lost} half of the bidirectional entry {ros_topic}: {why}"
                ));
            } else if entry.direction != *carried {
                self.report.skipped.push(format!(
                    "{ros_topic} {ros_type}: the entry is {lost}, and the kind carries {kind_direction} only"
                ));
                continue;
            }
            if mappings.len() == MAX_MAPPINGS {
                self.report.skipped.push(format!(
                    "{ros_topic} {ros_type}: a bridge has at most {MAX_MAPPINGS} mappings"
                ));
                continue;
            }
            let id = ros_topic.trim_start_matches('/').replace('/', "_");
            if let Some(other) = mappings
                .iter()
                .find(|m| m.ros_topic == ros_topic || m.gz_topic == gz_topic || m.id == id)
            {
                self.report.skipped.push(format!(
                    "{ros_topic} {ros_type} from {gz_topic}: mapping {} already bridges {} to {}, and a topic has one mapping",
                    other.id, other.gz_topic, other.ros_topic
                ));
                continue;
            }
            let mut reliability = Reliability::Reliable;
            let mut overridden_reliable = false;
            let mut depth = entry.depth.unwrap_or(DEFAULT_DEPTH);
            if let Some(profile) = &entry.qos_profile {
                if profile == "SENSOR_DATA" {
                    reliability = Reliability::BestEffort;
                    depth = 5;
                } else {
                    self.drop_note(format!("qos_profile {profile} of {ros_topic}: the mapping keeps reliable, depth {depth}"));
                }
            }
            for (index, (key, value)) in self.overrides.iter().enumerate() {
                let Some(rest) = key.strip_prefix(&format!("qos_overrides.{ros_topic}.")) else {
                    continue;
                };
                overridden[index] = true;
                let policy = rest.rsplit('.').next().unwrap_or(rest);
                match (policy, value.as_str()) {
                    ("reliability", "reliable") => {
                        reliability = Reliability::Reliable;
                        overridden_reliable = true;
                    }
                    ("reliability", "best_effort") => reliability = Reliability::BestEffort,
                    ("depth", depth_text) if depth_text.parse::<u16>().is_ok() => {
                        depth = depth_text.parse().unwrap_or(DEFAULT_DEPTH)
                    }
                    _ => self
                        .report
                        .dropped
                        .push(format!("{key} {value}: the mapping has no field for it")),
                }
            }
            if (kind.is_command() || *kind == MappingKind::Image)
                && reliability == Reliability::BestEffort
            {
                reliability = Reliability::Reliable;
                self.report.dropped.push(format!(
                    "best_effort of {ros_topic}: the {} kind is reliable only",
                    kind_name(kind)
                ));
            }
            // Gazebo publishes the clock and the joint states at 1 kHz, also while paused; the
            // bridge throttles them by dropping, and a full reliable queue faults the session
            // (docs/development/bridge.md, #324).
            let throttled = matches!(kind, MappingKind::Clock | MappingKind::JointState);
            if throttled && reliability == Reliability::Reliable && overridden_reliable {
                self.report.dropped.push(format!(
                    "reliable of {ros_topic}: the {} kind is best effort, because its 1 kHz source fills a reliable queue",
                    kind_name(kind)
                ));
            }
            if throttled {
                reliability = Reliability::BestEffort;
            }
            if !QUEUE_DEPTH.contains(&depth) {
                let clamped = depth.clamp(*QUEUE_DEPTH.start(), *QUEUE_DEPTH.end());
                self.report.dropped.push(format!(
                    "depth {depth} of {ros_topic}: a mapping queue is 1 to 64, so it is {clamped}"
                ));
                depth = clamped;
            }
            let frame_id = match kind {
                MappingKind::Twist | MappingKind::TwistStamped => Some("body".to_owned()),
                kind if !spatial(kind) => None,
                _ => entry.frame_id.clone(),
            };
            let bulk = match kind {
                MappingKind::LaserScan => Some(LASER_SCAN_MAX_BYTES),
                MappingKind::Image => Some(IMAGE_MAX_BYTES),
                MappingKind::PointCloud2 => Some(POINT_CLOUD_MAX_BYTES),
                _ => None,
            }
            .map(|max_bytes| Bulk {
                buffers: BULK_DEFAULT_BUFFERS,
                max_bytes,
                fault_after: BULK_DEFAULT_FAULT_AFTER,
            });
            if *kind == MappingKind::Pose {
                self.report.skipped.push(format!("{ros_topic} {ros_type}: the pose kind needs a model entity, which a launch file does not give"));
                continue;
            }
            let mut line = format!(
                "bridge {id}: {gz_topic} to {ros_topic}, {}",
                kind_name(kind)
            );
            if frame_id.is_none() && spatial(kind) {
                line += ", frame from the Gazebo message";
            }
            if let Some(bulk) = &bulk {
                line += &format!(", bulk {} bytes by default", bulk.max_bytes);
            }
            if throttled {
                line += ", best effort because its 1 kHz source fills a reliable queue";
            }
            converted.push(line);
            mappings.push(Mapping {
                id,
                kind: kind.clone(),
                gz_topic,
                ros_topic,
                frame_id,
                child_frame_id: None,
                entity: None,
                bulk,
                qos: Qos { reliability, depth },
            });
        }
        for (index, (key, value)) in self.overrides.iter().enumerate() {
            if !overridden[index] {
                self.report
                    .dropped
                    .push(format!("{key} {value}: it names no bridged ROS topic"));
            }
        }
        mappings
    }
}

/// Whether a kind's message has a frame that the mapping may name.
fn spatial(kind: &MappingKind) -> bool {
    !matches!(
        kind,
        MappingKind::Clock
            | MappingKind::Tf
            | MappingKind::JointState
            | MappingKind::Int32
            | MappingKind::String
            | MappingKind::Int32ToRos
    )
}

/// The name a configuration file gives the kind.
fn kind_name(kind: &MappingKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The parts of a `Command` substitution, through `ParameterValue`.
fn command(value: &Value) -> Option<Vec<&Value>> {
    match value {
        Value::Call(call) if call.name == "Command" => match call.get(0, "command") {
            Some(Value::List(parts)) => Some(parts.iter().collect()),
            Some(part) => Some(vec![part]),
            None => Some(Vec::new()),
        },
        Value::Call(call) if call.name == "ParameterValue" => {
            call.get(0, "value").and_then(command)
        }
        Value::List(items) if items.len() == 1 => command(&items[0]),
        _ => None,
    }
}

/// A `parameter_bridge` argument `topic@ros_type(@|[|])gz_type`.
fn cli_entry(text: &str) -> Option<Entry> {
    let (topic, rest) = text.split_once('@')?;
    let at = rest.find(['@', '[', ']'])?;
    let direction = match &rest[at..at + 1] {
        "@" => Direction::Both,
        "[" => Direction::GzToRos,
        _ => Direction::RosToGz,
    };
    Some(Entry {
        ros_topic: topic.to_owned(),
        gz_topic: topic.to_owned(),
        ros_type: rest[..at].to_owned(),
        gz_type: rest[at + 1..].to_owned(),
        direction,
        depth: None,
        qos_profile: None,
        frame_id: None,
        namespace: String::new(),
        expand: false,
    })
}

/// The arguments a launch file declares at its top level, with their
/// defaults, choices and descriptions, read as text (#326): nothing runs,
/// and an `OpaqueFunction` later in the file does not stop the read. A part
/// that is not literal text is left out.
pub fn declared_arguments(
    file: &Path,
    environment: &Environment,
) -> Result<Vec<LaunchArgument>, String> {
    let text = fs::read_to_string(file)
        .map_err(|e| format!("launch file not readable: {e}: {}", file.display()))?;
    let name = file.to_string_lossy();
    let actions = if name.ends_with(".py") {
        python::read(file, &text, &|package| {
            environment.share(package).map(|p| p.display().to_string())
        })?
    } else if name.ends_with(".xml") {
        xml::read(file, &text)?
    } else {
        return Ok(Vec::new());
    };
    let text = |value: &Value| match value {
        Value::Str(text) => Some(text.clone()),
        _ => None,
    };
    Ok(actions
        .iter()
        .filter_map(|action| match action {
            Value::Call(call) if call.name == "DeclareLaunchArgument" => Some(LaunchArgument {
                name: text(call.get(0, "name")?)?,
                // A default made of substitutions is shown as written; the
                // conversion computes it.
                default: match call.keyword("default_value") {
                    None | Some(Value::None) => None,
                    Some(value) => Some(shown(value)),
                },
                description: call.keyword("description").map(shown),
                choices: match call.keyword("choices") {
                    Some(Value::List(items)) => items.iter().filter_map(text).collect(),
                    _ => Vec::new(),
                },
            }),
            _ => None,
        })
        .collect())
}

/// A launch value as the arguments form shows it: text as is, a list joined,
/// a substitution as `$(name)`.
fn shown(value: &Value) -> String {
    match value {
        Value::Str(text) | Value::Path(text) => text.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => python_float(*f),
        Value::Bool(b) => b.to_string(),
        Value::List(items) => items.iter().map(shown).collect(),
        Value::Call(call) => format!("$({})", call.name),
        _ => "…".to_owned(),
    }
}

/// Convert a launch file under a runtime selection, the one path of
/// `rosm2 sim from-launch` and the window's Open simulation… (spec #320 Q2).
/// The workspace's last Build, `<cwd>/.rosm/install`, is the first overlay;
/// the paths in the output go through that link, so they stay valid after
/// the next Build. xacro runs from the runtime prefix under the context
/// environment. With `evaluate`, the launch worker of those assets reads the
/// file (#324). `locate` gives the launch file. Nothing is written but a
/// context file in the temporary folder, removed after the evaluation.
pub fn convert_selection(
    mut selection: Selection,
    locate: &dyn Fn(&Environment) -> Result<PathBuf, String>,
    arguments: &[(String, String)],
    record: &[String],
    evaluate: Option<&RuntimeAssets>,
) -> Result<Conversion, String> {
    let link = selection.cwd.join(".rosm/install");
    let install = fs::canonicalize(&link).ok();
    if let Some(target) = &install {
        selection.overlays.insert(0, target.clone());
    }
    let resolved = context::resolve(selection).map_err(|error| error.to_string())?;
    let prefix = resolved.selection.runtime_prefix.clone();
    let mut environment = resolved.environment.clone();
    if let Some(target) = &install {
        let (target, link) = (target.to_string_lossy(), link.to_string_lossy());
        for value in environment.values_mut() {
            *value = value.replace(target.as_ref(), link.as_ref());
        }
    }
    let xacro = |file: &Path, arguments: &[String]| -> Result<String, String> {
        let output = std::process::Command::new(prefix.join("bin/xacro"))
            .arg(file)
            .args(arguments)
            .env_clear()
            .envs(&environment)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| format!("xacro could not start: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "xacro {} failed: {}",
                file.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let converter = Environment {
        prefixes: environment
            .get("AMENT_PREFIX_PATH")
            .map(|paths| {
                paths
                    .split(':')
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default(),
        runtime_prefix: prefix.clone(),
        environment: environment.clone(),
        xacro: &xacro,
    };
    let launch = locate(&converter)?;
    let Some(assets) = evaluate else {
        return convert(&launch, arguments, record, &converter);
    };
    let context_file = std::env::temp_dir().join(format!(
        "rosm2-evaluate-{}-{}-context.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let text = serde_json::to_string(&resolved).map_err(|error| error.to_string())?;
    fs::write(&context_file, text)
        .map_err(|error| format!("{}: {error}", context_file.display()))?;
    let evaluator = |file: &Path, arguments: &[(String, String)]| {
        evaluate_python_launch_file(
            &prefix.join("bin/python"),
            assets,
            &context_file,
            file,
            arguments,
            &environment,
        )
    };
    let result = self::evaluate(
        &launch,
        arguments,
        record,
        &converter,
        &resolved.selection.cwd,
        &evaluator,
    );
    let _ = fs::remove_file(&context_file);
    result
}

/// The quaternion `[x, y, z, w]` of fixed-axis roll, pitch and yaw, as
/// gz-math gives it (Quaternion.hh lines 379–383).
pub fn quaternion(roll: f64, pitch: f64, yaw: f64) -> [f64; 4] {
    let (sr, cr) = (roll / 2.0).sin_cos();
    let (sp, cp) = (pitch / 2.0).sin_cos();
    let (sy, cy) = (yaw / 2.0).sin_cos();
    // `+ 0.0` writes a negative zero as 0.0.
    [
        sr * cp * cy - cr * sp * sy + 0.0,
        cr * sp * cy + sr * cp * sy + 0.0,
        cr * cp * sy - sr * sp * cy + 0.0,
        cr * cp * cy + sr * sp * sy + 0.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // -1.5708 is the yaw spawn_poses.yaml writes, not pi/2.
    #[allow(clippy::approx_constant)]
    #[test]
    fn a_yaw_only_pose_is_the_simple_circuit_quaternion() {
        assert_eq!(
            quaternion(0.0, 0.0, -1.5708),
            [0.0, 0.0, -0.7071080798594735, 0.7071054825112363]
        );
        assert_eq!(quaternion(0.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_bridge_argument_gives_its_direction() {
        let entry = cli_entry("/clock@rosgraph_msgs/msg/Clock[gz.msgs.Clock").unwrap();
        assert!(entry.direction == Direction::GzToRos && entry.gz_type == "gz.msgs.Clock");
        assert!(
            cli_entry("/cmd@geometry_msgs/msg/Twist]gz.msgs.Twist")
                .unwrap()
                .direction
                == Direction::RosToGz
        );
        assert!(cli_entry("/a@b@c").unwrap().direction == Direction::Both);
        assert!(cli_entry("no-type").is_none());
    }
}
