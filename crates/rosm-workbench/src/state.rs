//! Presentation state consumes observed worker results; it never establishes ownership.
use rosm_runtime::protocol::Identity;
use rosm_workspace::{
    EntryPoint, LaunchArgument, MissingDependencies, manifest_label, robostack_name,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};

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
    /// read-only in-window modal that renders `CAPABILITIES` (#84, #145).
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
    /// The view Cmd-1 to Cmd-5 select, in tab order (#355).
    pub fn from_key(key: &str) -> Option<Self> {
        let index: usize = key.parse().ok()?;
        Self::ALL.get(index.checked_sub(1)?).copied()
    }
}

/// The Keyboard shortcuts modal's table, by area (#355). The modal and the
/// tests read this one list.
pub const SHORTCUTS: [(&str, &[(&str, &str)]); 6] = [
    (
        "Run",
        &[
            ("Cmd-B", "Build"),
            ("Cmd-R", "Start program"),
            ("Cmd-.", "Stop owned run"),
        ],
    ),
    (
        "Layout",
        &[
            ("Cmd-0", "Show or hide the sidebar"),
            ("Cmd-Option-I", "Show or hide the Inspector"),
            ("Cmd-Option-O", "Show or hide the run output"),
            ("Cmd-\\", "Split right or close the split"),
        ],
    ),
    (
        "Views",
        &[
            ("Cmd-1", "Packages in the focused pane"),
            ("Cmd-2", "Graph in the focused pane"),
            ("Cmd-3", "Scene in the focused pane"),
            ("Cmd-4", "Runs in the focused pane"),
            ("Cmd-5", "Recordings in the focused pane"),
        ],
    ),
    (
        "Scene camera",
        &[
            ("Arrows", "Orbit"),
            ("Shift-arrows", "Pan"),
            ("+ or -", "Zoom in or out"),
            ("0", "Reset camera"),
        ],
    ),
    (
        "Terminal",
        &[("Cmd-C", "Copy the selection"), ("Cmd-V", "Paste")],
    ),
    (
        "Window",
        &[
            ("Cmd-O", "Open workspace"),
            ("Cmd-Shift-C", "Supported capabilities"),
            ("Tab or Shift-Tab", "Move between controls"),
            ("Escape", "Close a dialog or a menu"),
            ("Cmd-W", "Close window"),
            ("Cmd-Q", "Quit"),
        ],
    ),
];

/// The Keyboard shortcuts modal's line when the search matches no row.
pub const SHORTCUTS_EMPTY: &str = "No shortcut matches the search.";

/// The areas and rows of `SHORTCUTS` whose area, keys or action contain
/// `query`, ignoring case. An area without a matching row is left out.
pub fn shortcuts_matching(query: &str) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    let query = query.trim().to_lowercase();
    SHORTCUTS
        .iter()
        .map(|(area, rows)| {
            let rows = rows
                .iter()
                .filter(|(keys, action)| {
                    format!("{area} {keys} {action}")
                        .to_lowercase()
                        .contains(&query)
                })
                .copied()
                .collect::<Vec<_>>();
            (*area, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}

/// The file name of the window binary built from this crate. The bare `rosm2`
/// name is the command line, which opens this binary with `rosm2 open` (#95).
pub const WINDOW_BINARY: &str = "rosm2-app";

/// The text the window binary prints for `--help`.
pub fn usage() -> String {
    format!(
        "{WINDOW_BINARY} [startup.json]\nNative ROS workbench. Configuration selects workspace, runtime selection JSON, program, literal arguments, supervisor, evidence_root and optional editor argv. Opening a workspace does not build or run project code. Optional start_simulation explicitly starts the configured simulation on launch."
    )
}

/// The capability table the Supported capabilities modal shows. Each row is
/// a capability name, a status word (`supported`, `partial`, `viewer planned`
/// or `deferred`) and its notes. The table is fixed per build, so the modal and
/// the tests read this one list and the content cannot drift (#84, #145).
pub const CAPABILITIES: [(&str, &str, &str); 11] = [
    (
        "Workspace build and Python launch",
        "supported",
        "Selected pinned runtime; explicit build and owned process supervision",
    ),
    (
        "Graph and message preview",
        "supported",
        "Native observer; known generated message support and bounded previews",
    ),
    (
        "External nodes",
        "supported",
        "Observe without authority to stop their processes",
    ),
    (
        "Simulation",
        "supported",
        "Explicit Harmonic configuration; native scene and observed world control",
    ),
    (
        "Typed ROS-Harmonic bridge",
        "partial",
        "Explicit Clock, Pose, IMU, Odometry, TF, JointState, CameraInfo and NavSatFix mappings; body-frame Twist and TwistStamped, Int32 and String commands; LaserScan, Image and PointCloud2 through the bulk ring",
    ),
    (
        "Parameters in the UI",
        "supported",
        "Get and set through the node's parameter services with endpoint identity",
    ),
    (
        "Services and actions in the UI",
        "partial",
        "Available through the Terminal tab with rosm2. No typed caller in this increment.",
    ),
    (
        "Managed lifecycle in the UI",
        "supported",
        "Discover state and transitions, request a transition and observe its result",
    ),
    (
        "Independent Ubuntu LAN",
        "partial",
        "Awaiting separate-host qualification",
    ),
    (
        "Scientific fidelity and performance",
        "partial",
        "Not qualified; reference calibration and release measurements remain",
    ),
    (
        "Developer ID and hosted CI",
        "deferred",
        "Deferred; current development uses source builds and local checks",
    ),
];

/// The tone of a capability status word: `partial` and `viewer planned` are
/// waiting (amber), `deferred` is idle (muted), `supported` is settled.
pub fn capability_tone(status: &str) -> Tone {
    match status {
        "partial" | "viewer planned" => Tone::Amber,
        "deferred" => Tone::Muted,
        _ => Tone::Plain,
    }
}

/// The in-window modals. One is open at a time (#145).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Capabilities,
    /// The reset confirmation that Reset world… opens (#147).
    Reset,
    /// The launch arguments form of Open simulation… (#326).
    LaunchArguments,
    /// Help → Keyboard shortcuts: a search field and the grouped table (#355).
    Shortcuts,
}

/// The reset confirmation's title and the amber sentence before the
/// external node names (#147).
pub const RESET_TITLE: &str = "Reset this simulation run?";
pub const RESET_EXTERNAL_NODES: &str =
    "External ROS nodes remain running and may still influence the world:";

/// The reset confirmation's text as it opened: the body, and the external
/// nodes on the graph at that moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetDialog {
    pub body: String,
    pub external_nodes: Vec<String>,
}

/// Which modal is open and the accessibility id of the control that had focus
/// when it opened, so closing it hands focus back (#145).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModalState(Option<(Modal, Option<String>)>);
impl ModalState {
    pub fn open_modal(&self) -> Option<Modal> {
        self.0.as_ref().map(|(modal, _)| *modal)
    }
    /// Open `modal`. A request while it is open keeps the first opener.
    pub fn open(&mut self, modal: Modal, opener: Option<String>) {
        if self.open_modal() != Some(modal) {
            self.0 = Some((modal, opener));
        }
    }
    /// Close the open modal and return its opener, or `None` when no modal
    /// was open.
    pub fn close(&mut self) -> Option<Option<String>> {
        self.0.take().map(|(_, opener)| opener)
    }
    /// A key pressed while the window has focus: Escape closes the modal.
    pub fn key(&mut self, key: &str) -> Option<Option<String>> {
        if key == "escape" { self.close() } else { None }
    }
}

/// Rejection returned when a Build or Start request arrives during an active run.
pub const OWNED_OPERATION_ACTIVE: &str = "An owned operation is already active";

/// The Packages view text for a package that declares no entry point (#82).
pub const NO_ENTRY_POINTS: &str = "No entry points declared";
/// The Packages view text under the selected entry point row (#82).
pub const SELECTED_PROGRAM: &str = "Selected program";
/// The Packages view button that runs `pixi install` on the workspace
/// environment's manifest (#122).
pub const INSTALL_PACKAGES: &str = "Install packages";
/// The runtime line's word when the selected prefix does not exist yet; the
/// Install packages button stays enabled (#125, #141).
pub const NOT_INSTALLED_YET: &str = "Not installed yet";
/// The banner when the selected prefix does not exist yet, in place of the
/// raw `No such file or directory` of the preparation (#274).
pub const NOT_INSTALLED_PRESS_INSTALL: &str =
    "Not installed yet; press \"Install packages\" in the sidebar";
/// The same banner without a `pixi.toml` beside the selection, so with no
/// Install packages button (#274).
pub const NOT_INSTALLED_NO_MANIFEST: &str =
    "Not installed yet; install the selected runtime prefix, then select the runtime again";
/// The reason Start program is disabled while a simulation is open and no
/// entry point is selected (#192).
pub const SELECT_A_PROGRAM_IN_PACKAGES: &str = "Select a program in Packages";
/// Why Start program is disabled while the build label shows a build from
/// before this window opened: that build is not loaded (#260).
pub const BUILD_AGAIN_IN_THIS_WINDOW: &str = "built before this window opened, build again";
/// Why Start program is disabled while this window's build is loaded and
/// the next run's command is resolved, just after a run ends (#260).
pub const PREPARING_NEXT_RUN: &str = "preparing the next run";
/// Why Start program beside a simulation waits: a world operation is in
/// flight (#259).
pub const WORLD_OPERATION_PENDING: &str = "wait for the world operation to finish";
/// Why Start program beside a simulation waits: the world is neither
/// running nor paused (#259).
pub const WORLD_NOT_READY: &str = "the world is not running or paused";
/// Why Start program beside a simulation waits: the coordinator has not yet
/// seen the last program stop (#259).
pub const PROGRAM_STILL_STOPPING: &str = "the last program is still stopping";
/// Why Start program is disabled while a past run is shown (#259).
pub const PAST_RUN_SHOWN: &str = "a past run is shown";
/// Why Build is disabled while the workspace is prepared (#259).
pub const PREPARING_WORKSPACE: &str = "preparing the workspace";
/// The refusal of a launch file as the program beside a simulation (#192).
pub const LAUNCH_FILE_BESIDE_SIMULATION: &str =
    "A launch file cannot run beside a simulation in this increment";

/// The selected runtime as the Packages view shows it (#122): the prefix
/// path and lock file name of the selection, the `pixi.toml` beside the
/// selection file when one exists, and the `pixi` an install would run when
/// it is found. The backend publishes it when the runtime is selected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub prefix: String,
    pub lock: String,
    pub manifest: Option<String>,
    pub pixi: Option<String>,
    /// The selection's prefix exists. A missing prefix is a first install,
    /// not a refusal (#125, #141).
    pub installed: bool,
}

/// The Install packages button of the Packages view header (#122).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallButton {
    /// `Install packages`, with the disabled reason after a separator when
    /// pixi is absent, so one button node carries both for VoiceOver.
    pub label: String,
    pub enabled: bool,
}

/// The entry point the program was selected from, by package and entry name.
/// It survives a build, which re-resolves the program path (#82).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedEntryPoint {
    pub package: String,
    pub name: String,
}

/// The identity the remembered arguments text is keyed by in the settings
/// store (#91): the package and name of an entry point, or the
/// workspace-relative path of a file chosen with the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramIdentity {
    EntryPoint { package: String, name: String },
    File { relative_path: String },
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
        label: format!("{}, {}", entry.name, entry.kind.label()),
        selectable: entry.unselectable.is_none(),
        reason: entry.unselectable.clone(),
        note: entry.note.clone(),
    }
}

/// The one place a launch argument line is built: the name, the default or
/// `required`, and the description when declared (#82).
pub fn launch_argument_row(argument: &LaunchArgument) -> String {
    let mut row = match &argument.default {
        Some(default) => format!("{}, default {default}", argument.name),
        None => format!("{}, required", argument.name),
    };
    if !argument.choices.is_empty() {
        row.push_str(", choices ");
        row.push_str(&argument.choices.join(" | "));
    }
    if let Some(description) = &argument.description {
        row.push_str(", ");
        row.push_str(description);
    }
    row
}

/// The one place the missing-dependency lines of a package row are built
/// (#120): one line per missing blocking key with the RoboStack name when
/// the key is a ROS package name and the manifest label, then one warning
/// line per missing exec, test or doc key.
pub fn missing_dependency_rows(
    missing: &MissingDependencies,
    manifest: Option<&Path>,
) -> Vec<String> {
    let manifest = manifest_label(manifest);
    missing
        .blocking
        .iter()
        .map(|key| match robostack_name(key) {
            Some(name) => format!("Missing dependency {key}, {name}, {manifest}"),
            None => format!("Missing dependency {key}, {manifest}"),
        })
        .chain(missing.warning.iter().map(|key| {
            format!("Warning: exec, test or doc dependency {key} is not in the environment")
        }))
        .collect()
}

/// The one refusal of the arguments field: the text ends inside a quote (#89).
pub const ARGUMENTS_UNBALANCED_QUOTE: &str = "Arguments: unbalanced quote";
/// The placeholder of the empty arguments field (#89).
pub const NO_ARGUMENTS: &str = "No arguments";

/// Split one arguments text the way a POSIX shell splits a command line,
/// with no expansion (#89). Whitespace separates words. Single quotes keep
/// everything literal. Double quotes keep spaces, and a backslash inside them
/// escapes only a double quote or a backslash. A backslash outside quotes
/// escapes the next character; a trailing one is literal. `$HOME`, `~`, `*`
/// and `$(...)` stay as typed. The one error is an unbalanced quote.
pub fn split_arguments(text: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word = String::new();
    // A word is open once a character or a quote was seen, so `''` is one
    // empty argument and plain whitespace is none.
    let mut open = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                open = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err(ARGUMENTS_UNBALANCED_QUOTE),
                    }
                }
            }
            '"' => {
                open = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            Some(c) => {
                                word.push('\\');
                                word.push(c);
                            }
                            None => return Err(ARGUMENTS_UNBALANCED_QUOTE),
                        },
                        Some(c) => word.push(c),
                        None => return Err(ARGUMENTS_UNBALANCED_QUOTE),
                    }
                }
            }
            '\\' => {
                open = true;
                word.push(chars.next().unwrap_or('\\'));
            }
            c if c.is_whitespace() => {
                if open {
                    words.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            c => {
                open = true;
                word.push(c);
            }
        }
    }
    if open {
        words.push(word);
    }
    Ok(words)
}

/// Quote one argument so that `split_arguments` gives it back (#89, #90).
/// This is the one quoter: the startup prefill of the field and the Runs
/// view arguments line both read it. An argument that holds whitespace, a
/// quote or a backslash, and an empty argument, is single-quoted with a
/// single quote inside written as `'\''`. Anything else, `$HOME`, `*` and
/// `<redacted>` included, is written as it is, because the splitter expands
/// nothing.
pub fn quote_argument(argument: &str) -> String {
    let plain = !argument.is_empty()
        && !argument
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\'));
    if plain {
        argument.to_owned()
    } else {
        format!("'{}'", argument.replace('\'', "'\\''"))
    }
}

/// Join a vector into one arguments text so that `split_arguments` gives the
/// vector back (#89): each argument through `quote_argument`, joined by one
/// space.
pub fn join_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| quote_argument(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The one place an argument row is built: the one-based index and the
/// argument as the program receives it (#89).
pub fn argument_row(index: usize, argument: &str) -> String {
    format!("{index}: {argument}")
}

/// The accessible label of the arguments field for the named program (#89).
pub fn arguments_field_label(program: &str) -> String {
    format!("Arguments for {program}")
}

/// The text filled into the empty arguments field once per selection while a
/// simulation is open and the selected entry point is a script or a console
/// script (#194), so a program's timers follow simulation time.
pub const USE_SIM_TIME_ARGUMENTS: &str = "--ros-args -p use_sim_time:=true";

/// The arguments of the selected program: the text as typed, and the vector
/// Start sends or the one error (#89). The text is the source of truth; the
/// vector and the error are derived from it and never edited apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramArguments {
    pub text: String,
    /// The split vector, or empty while the text has an error.
    pub vector: Vec<String>,
    /// `ARGUMENTS_UNBALANCED_QUOTE` while the text ends inside a quote.
    pub error: Option<String>,
}
impl ProgramArguments {
    pub fn from_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let (vector, error) = match split_arguments(&text) {
            Ok(vector) => (vector, None),
            Err(error) => (Vec::new(), Some(error.to_owned())),
        };
        Self {
            text,
            vector,
            error,
        }
    }
    /// The text for a vector given as a list, such as the startup JSON
    /// `arguments`, so that the field shows what Start sends.
    pub fn from_vector(vector: Vec<String>) -> Self {
        Self {
            text: join_arguments(&vector),
            vector,
            error: None,
        }
    }
    /// One row per argument of the vector, in order.
    pub fn rows(&self) -> Vec<String> {
        self.vector
            .iter()
            .enumerate()
            .map(|(index, argument)| argument_row(index + 1, argument))
            .collect()
    }
}

/// The label of the Help menu item and of the sidebar Environment row that
/// open the Supported capabilities modal (#145, #148).
pub const SUPPORTED_CAPABILITIES: &str = "Supported capabilities…";
/// The accessibility id of that sidebar row, so the modal returns focus to it.
pub const SIDEBAR_CAPABILITIES: &str = "sidebar-capabilities";
/// The node name prefix of ROSM-2's own observer (`workers/ros_observer.py`).
/// The Connected system leaves it out (#148).
pub const OBSERVER_NODE_PREFIX: &str = "rosm_observer_";

/// One row of the sidebar's Connected system (#148): a discovered node and
/// its ownership word, `external` or `owned, <state>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeRow {
    pub node: SelectedNode,
    pub ownership: String,
    pub tag: OwnershipTag,
    /// The live run's step for an owned node, `None` for an external one.
    pub step: Option<&'static str>,
}

/// The outlined ownership tag (#166), the one badge-like element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipTag {
    Owned,
    External,
}
impl OwnershipTag {
    pub fn word(self) -> &'static str {
        match self {
            Self::Owned => "owned",
            Self::External => "external",
        }
    }
}

/// The sidebar's Environment profile row (#148): the selection name, `Jazzy,
/// pinned` or the issue count in amber, and each issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentRow {
    pub name: String,
    pub status: String,
    pub tone: Tone,
    pub issues: Vec<String>,
}

/// The kind word of a discovered topic (#148), from the durability its
/// publishers report: `retained` when every one keeps the last message,
/// `events` when any is volatile, `unknown` with no publisher or no report.
pub fn topic_kind(topic: &Value) -> &'static str {
    let durabilities: Vec<_> = topic["publishers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|publisher| publisher["qos"]["durability"].as_str())
        .collect();
    if durabilities.contains(&Some("VOLATILE")) {
        "events"
    } else if !durabilities.is_empty() && durabilities.iter().all(|d| *d == Some("TRANSIENT_LOCAL"))
    {
        "retained"
    } else {
        "unknown"
    }
}

/// One inspector section (#149): a heading, an optional note at its right
/// (the latest message's stamp) and key and value rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectorSection {
    pub heading: &'static str,
    pub aside: Option<String>,
    pub rows: Vec<(String, String)>,
}

/// The two actions that end a node's parameters (#168, #173).
pub const SET_A_PARAMETER: &str = "Set a parameter…";
pub const CALL_A_SERVICE: &str = "Call a service…";
/// Why Call a service… is disabled (#174): its hover text and the end of
/// its accessibility label.
pub const CALL_A_SERVICE_UNAVAILABLE: &str = "Not available: ROSM-2 cannot call a service yet.";

/// The inspector content of the selected topic or node (#149), built from
/// state only, so the window draws it and the tests read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspector {
    /// `topic` or `node`.
    pub kind: &'static str,
    pub name: String,
    pub type_name: Option<String>,
    pub status: String,
    pub tone: Tone,
    /// The exact argument vector the workbench runs for the subject, the
    /// executable first. Only the owned node has one.
    pub command: Option<Vec<String>>,
    pub sections: Vec<InspectorSection>,
    /// The owned node a topic's `Owned node parameters` section belongs to.
    pub owned_node: Option<SelectedNode>,
    /// The actions after a selected node's Parameters (#173): each label,
    /// and why it is disabled when it is (#174).
    pub node_actions: Vec<(&'static str, Option<&'static str>)>,
    pub external_note: Option<&'static str>,
    /// The ownership tag beside a node's name; a topic has none.
    pub tag: Option<OwnershipTag>,
    /// The caption beside an Image topic's picture (#227):
    /// `640 × 480 · rgb8 · 5.0 Hz measured`; once the frame is older than
    /// `PICTURE_STALE_AFTER`, `· frame 4 s old` in place of the rate (#230, #290).
    pub picture: Option<String>,
    /// `not previewed: 32FC1` for an encoding the preview does not draw (#230).
    pub not_previewed: Option<String>,
    /// The picture's accessible description: topic, size, encoding, age (#230).
    pub picture_description: Option<String>,
}

/// A failure with its owner (#158), built only from discovery, process state
/// and the program's or backend's own text. Each evidence line is its source
/// word (`discovery`, `/rosout`, `process`, `simulation`) and the fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureCase {
    pub owner: &'static str,
    pub title: &'static str,
    pub evidence: Vec<(&'static str, String)>,
    /// The heading and the lines of the owner's own text, verbatim.
    pub verbatim: Option<(String, Vec<String>)>,
    pub actions: Vec<FailureAction>,
}

/// The actions of a failure case (#158).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureAction {
    OpenInEditor,
    InspectNode(SelectedNode),
    /// A file and line the traceback text names, as written there.
    OpenAt {
        path: String,
        line: u32,
    },
    /// Open the simulation configuration its run record names again.
    RetryOpen(String),
    SimulationOutput,
}
impl FailureAction {
    pub fn label(&self) -> String {
        match self {
            Self::OpenInEditor => "Open in editor".into(),
            Self::InspectNode(_) => "Inspect node".into(),
            Self::OpenAt { path, line } => {
                let file = Path::new(path)
                    .file_name()
                    .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
                format!("Open {file}:{line} in editor")
            }
            Self::RetryOpen(_) => "Retry open".into(),
            Self::SimulationOutput => "Simulation output".into(),
        }
    }
}

/// The Scene view's empty state (#152).
pub const NO_SIMULATION_OPEN: &str = "No simulation open";
/// The owner lines of the failure cases (#158).
pub const OWNER_PROGRAM: &str = "Owner: the program";
pub const OWNER_ROSM2: &str = "Owner: ROSM-2";
/// Topics every ROS node touches by itself; they say nothing about the program.
const ROS_OWN_TOPICS: [&str; 2] = ["/rosout", "/parameter_events"];

/// The innermost `File "<path>", line <n>` of a Python traceback, read
/// from the text alone: the path is never looked up on disk.
// shortcut: Python tracebacks only; add other formats when a program needs one.
fn traceback_location(lines: &[String]) -> Option<(String, u32)> {
    lines.iter().rev().find_map(|line| {
        let rest = line.trim_start().strip_prefix("File \"")?;
        let (path, rest) = rest.split_once("\", line ")?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        Some((path.to_owned(), digits.parse().ok()?))
    })
}

fn counted(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// A field discovery does not report.
pub const UNKNOWN: &str = "unknown";
/// The status phrases of a topic (#149).
pub const TYPE_SUPPORT_UNAVAILABLE: &str = "Type support unavailable, listed, not decoded";
pub const LOG_STREAM: &str = "Log stream, silence is normal";
pub const EVENT_STREAM: &str = "Event stream, not a snapshot";
pub const ADVANCING: &str = "Advancing";
pub const RETAINED_SNAPSHOT: &str = "Retained snapshot";
/// A live topic with no measured rate yet.
/// The Inspector status of an Image topic whose frame the observer refused
/// as larger than the preview buffer; the banner has the `image_too_large`
/// diagnostic (#230).
pub const IMAGE_TOO_LARGE: &str = "Frame larger than the preview buffer, not drawn";
/// The encodings the Image preview draws (#230).
pub const DRAWN_ENCODINGS: [&str; 3] = ["rgb8", "bgr8", "mono8"];
/// A picture older than this is marked with its age (#230); a live preview
/// is replaced every 200 ms.
pub const PICTURE_STALE_AFTER: std::time::Duration = std::time::Duration::from_secs(1);
/// The status of an Image topic whose picture is stale (#290).
pub const NO_NEW_FRAME: &str = "No new frame for {age} s";
/// After the Rate row of a stale picture: the rate is not current (#290).
pub const BEFORE_STOP: &str = ", before the frames stopped";
pub const LIVE_SAMPLE: &str = "Publishing, live sample";
/// A live topic with the measured rate of the selected topic (#157).
pub const LIVE_SAMPLE_AT: &str = "Publishing at {rate}, live sample";
/// The rate row's label of a rate measured against wall time (#157).
pub const WALL_CLOCK: &str = "wall-clock";
/// The sidebar word of a volatile topic with no measured rate now (#175).
pub const NOT_MEASURED: &str = "not measured";
/// The word of an infrastructure topic without a rate (#175).
pub const ON_EVENT: &str = "on event";
/// The note of an external node's inspector (artboard `V2NoSimulation`).
pub const EXTERNAL_NODE_NOTE: &str = "ROSM-2 observes it and can call its services. Stop owned run \
     and Reset world do not touch it; a reset confirmation says so.";

/// A QoS enum name as the inspector reads it: `BEST_EFFORT` is `best effort`.
fn qos_word(value: &Value) -> String {
    value.as_str().map_or(UNKNOWN.to_owned(), |word| {
        word.to_lowercase().replace('_', " ")
    })
}

/// A measured rate, `5.0 Hz measured`, against wall time when there is no
/// `/clock`.
fn measured(rate: &Value) -> String {
    let text = format!("{:.1} Hz measured", rate["hz"].as_f64().unwrap_or(0.));
    if rate["clock"] == "sim" {
        text
    } else {
        format!("{text} {WALL_CLOCK}")
    }
}

/// The rows of a Data flow list (#168): `In` or `Out` on the first item,
/// `none` without one, `unknown` when discovery does not report it.
fn flow_rows(label: &str, items: Option<Vec<String>>) -> Vec<(String, String)> {
    match items {
        None => vec![(label.into(), UNKNOWN.into())],
        Some(items) if items.is_empty() => vec![(label.into(), "none".into())],
        Some(items) => items
            .into_iter()
            .enumerate()
            .map(|(i, item)| (if i == 0 { label.into() } else { String::new() }, item))
            .collect(),
    }
}

/// The peers of a Data flow item: at most three names, then a count (#164).
fn peers(names: Option<Vec<String>>, none: &str, plural: &str) -> String {
    match names {
        None => UNKNOWN.to_owned(),
        Some(names) if names.is_empty() => none.to_owned(),
        Some(names) if names.len() > 3 => format!("{} {plural}", names.len()),
        Some(names) => names.join(", "),
    }
}

/// The fully qualified nodes of a topic's reported endpoint list, without
/// ROSM-2's observer, or `None` when the observer does not report the list.
fn endpoint_names(endpoints: &Value) -> Option<Vec<String>> {
    let names = endpoints.as_array()?.iter().map(|endpoint| SelectedNode {
        name: endpoint["node"].as_str().unwrap_or("").to_owned(),
        namespace: endpoint["namespace"].as_str().unwrap_or("/").to_owned(),
    });
    Some(
        names
            .filter(|node| !node.name.starts_with(OBSERVER_NODE_PREFIX))
            .map(|node| node.fully_qualified())
            .collect(),
    )
}

/// A reported list as one row value: `unknown`, `none` or the names.
fn listed(names: Option<Vec<String>>) -> String {
    match names {
        None => UNKNOWN.to_owned(),
        Some(names) if names.is_empty() => "none".to_owned(),
        Some(names) => names.join(", "),
    }
}

/// The dotted key and value rows of a decoded message, at most `limit`.
fn message_rows(prefix: &str, value: &Value, rows: &mut Vec<(String, String)>, limit: usize) {
    let key = |name: &str| {
        if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}.{name}")
        }
    };
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                message_rows(&key(name), field, rows, limit);
            }
        }
        // A long array reads as its length, never as a dump.
        Value::Array(items) if items.iter().any(|item| item.is_object() || item.is_array()) => {
            for (i, item) in items.iter().enumerate() {
                message_rows(&key(&i.to_string()), item, rows, limit);
            }
        }
        Value::Array(items) if items.len() > 8 => {
            if rows.len() < limit {
                rows.push((prefix.to_owned(), format!("{} values", items.len())));
            }
        }
        Value::Array(items) => {
            if rows.len() < limit {
                let text: Vec<_> = items.iter().map(sample_text).collect();
                rows.push((prefix.to_owned(), text.join(", ")));
            }
        }
        other => {
            if rows.len() < limit {
                rows.push((prefix.to_owned(), sample_text(other)));
            }
        }
    }
}

/// A laser scan's ranges as one row (#216): the count, the infinite rays
/// (the observer spells them `.inf` and `-.inf` so the sample stays JSON,
/// #104) and the finite span in metres, or `none finite`.
fn scan_summary(ranges: &[Value]) -> String {
    let infinite = ranges
        .iter()
        .filter(|r| matches!(r.as_str(), Some(".inf" | "-.inf")))
        .count();
    let finite = ranges.iter().filter_map(Value::as_f64);
    let span = match (finite.clone().reduce(f64::min), finite.reduce(f64::max)) {
        (Some(min), Some(max)) => format!("{min:.2} m to {max:.2} m finite"),
        _ => "none finite".to_owned(),
    };
    format!("{} ranges, {infinite} infinite, {span}", ranges.len())
}

/// A sample field's text: a float at the artboards' three decimals (#163),
/// anything else as `value_text` writes it.
fn sample_text(value: &Value) -> String {
    match value {
        Value::Number(n) if !n.is_i64() && !n.is_u64() => {
            format!("{:.3}", n.as_f64().unwrap_or(0.))
        }
        other => value_text(other, 0),
    }
}

/// The preview line of a selected topic that has no message yet (#138).
pub const WAITING_FOR_MESSAGE: &str = "Waiting for the next message on {topic}";
/// The ownership text of a node the workbench cannot tie to its owned run.
pub const EXTERNAL_OWNERSHIP: &str = "external or unknown ownership";
/// The ownership text of a node the live launch run's description expects (#132).
pub const OWNED_BY_LAUNCH_RUN: &str = "owned by the launch run, {process}";
/// A process of the live launch run whose node name only the process decides (#132).
pub const NODE_NAME_AT_RUNTIME: &str = "{process}, node name decided at runtime";
/// The ownership text of a node the live program's own process reported (#162).
pub const OWNED_BY_PROGRAM: &str = "owned by the program";
/// The ownership text of a node a helper of the open simulation declares (#182).
pub const OWNED_BY_HELPER: &str = "owned by the simulation, helper {name}";
/// The ownership text of the typed bridge's own node (#182).
pub const OWNED_BY_BRIDGE: &str = "owned by ROSM-2, bridge";
/// The ownership text of the open simulation's `ros2 bag record` node (#269).
pub const OWNED_BY_RECORDER: &str = "owned by the simulation, recorder";
/// The node name `ros2 bag record` takes (#269).
pub const RECORDER_NODE: &str = "/rosbag2_recorder";

/// The refusal for a word of a launch run's arguments that is not a
/// `name:=value` pair (#131).
pub const LAUNCH_ARGUMENT_NOT_PAIR: &str = "Launch arguments take name:=value: {argument}";
/// The refusal for a pair whose name the launch file does not declare.
pub const LAUNCH_ARGUMENT_UNDECLARED: &str =
    "Launch argument {name} is not declared; declared: {declared}";
/// The refusal for a declared argument with no default and no given value.
pub const LAUNCH_ARGUMENT_REQUIRED: &str = "Launch argument {name} is required";

/// The refusal for a value that the argument's `choices` does not allow (#326).
pub const LAUNCH_ARGUMENT_CHOICE: &str = "Launch argument {name} is {value}; choices: {choices}";

/// The `name:=value` pairs of a launch run, from the split arguments, checked
/// against the launch file's statically read arguments before anything runs
/// (#131). With no declared argument read, the names are left to the
/// description reader, which refuses an undeclared one itself.
pub fn launch_argument_pairs(
    arguments: &[String],
    declared: &[LaunchArgument],
) -> Result<Vec<(String, String)>, String> {
    let names: Vec<&str> = declared.iter().map(|a| a.name.as_str()).collect();
    let mut pairs = Vec::new();
    for argument in arguments {
        let Some((name, value)) = argument.split_once(":=") else {
            return Err(LAUNCH_ARGUMENT_NOT_PAIR.replace("{argument}", argument));
        };
        if !names.is_empty() && !names.contains(&name) {
            return Err(LAUNCH_ARGUMENT_UNDECLARED
                .replace("{name}", name)
                .replace("{declared}", &names.join(", ")));
        }
        if let Some(argument) = declared.iter().find(|a| a.name == name)
            && !argument.choices.is_empty()
            && !argument.choices.iter().any(|c| c == value)
        {
            return Err(LAUNCH_ARGUMENT_CHOICE
                .replace("{name}", name)
                .replace("{value}", value)
                .replace("{choices}", &argument.choices.join(" | ")));
        }
        pairs.push((name.to_owned(), value.to_owned()));
    }
    if let Some(missing) = declared
        .iter()
        .find(|a| a.is_required() && !pairs.iter().any(|(name, _)| *name == a.name))
    {
        return Err(LAUNCH_ARGUMENT_REQUIRED.replace("{name}", &missing.name));
    }
    Ok(pairs)
}

/// The pairs of the launch arguments form of Open simulation… (#326): the
/// field holds only the values that differ from the defaults, so an empty
/// field converts the file with its own defaults.
pub fn launch_form_pairs(
    text: &str,
    declared: &[LaunchArgument],
) -> Result<Vec<(String, String)>, String> {
    launch_argument_pairs(&split_arguments(text)?, declared)
}

/// The form text after a click on a choice: the pair of `name` takes `value`
/// in its place, or comes last.
pub fn choose_launch_value(text: &str, name: &str, value: &str) -> String {
    let pair = format!("{name}:={value}");
    let mut words = split_arguments(text).unwrap_or_default();
    match words
        .iter_mut()
        .find(|word| word.split_once(":=").is_some_and(|(n, _)| n == name))
    {
        Some(word) => *word = pair,
        None => words.push(pair),
    }
    join_arguments(&words)
}

/// The title of the arguments form, with the launch file name (#326).
pub const LAUNCH_FORM_TITLE: &str = "Open simulation from {file}";
/// The form's sentence over the declared arguments.
pub const LAUNCH_FORM_BODY: &str =
    "Click a choice or write name:=value pairs. An argument you do not write keeps its default.";
/// The form's confirm button.
pub const LAUNCH_FORM_OPEN: &str = "Open simulation";
/// The evaluation dialog (spec #320 Q10): its title and its button. The
/// body is the text reader's sentence.
pub const EVALUATION_TITLE: &str = "The text reader cannot read this launch file";
pub const EVALUATION_RUN: &str = "Run the launch file to read it";

/// A launch file picked in Open simulation…, with the arguments it declares.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchForm {
    pub id: u64,
    pub file: std::path::PathBuf,
    pub declared: Vec<LaunchArgument>,
}

/// A launch file the text reader stopped at, with the pairs and the sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationRequest {
    pub id: u64,
    pub file: std::path::PathBuf,
    pub arguments: Vec<(String, String)>,
    pub sentence: String,
}

/// The launch files the user chose to evaluate (spec #320 Q10), each with
/// its digest at that moment: the choice holds until the file changes.
/// shortcut: the memory lasts for the window session; keep it in the
/// settings file when the owner wants it across sessions.
#[derive(Debug, Default)]
pub struct EvaluationMemory(BTreeMap<std::path::PathBuf, String>);
impl EvaluationMemory {
    pub fn approve(&mut self, file: &Path) {
        if let Ok(digest) = rosm_runtime::evidence::digest_file(file) {
            self.0.insert(file.to_path_buf(), digest);
        }
    }
    pub fn approved(&self, file: &Path) -> bool {
        self.0.get(file).is_some_and(|digest| {
            rosm_runtime::evidence::digest_file(file).is_ok_and(|now| now == *digest)
        })
    }
}

/// The visual weight of a state. Each tone resolves to visual system token
/// names through `tokens()`. The UI resolves those names in the token module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    Plain,
    Muted,
    Amber,
    Coral,
}

/// The `DESIGN.md` semantic role a tone renders its text with (#83, #143).
/// No tone fills its surface: a failure is coral text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneTokens {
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
                text: "state-settled",
            },
            Self::Muted => ToneTokens { text: "state-idle" },
            Self::Amber => ToneTokens {
                text: "state-waiting",
            },
            Self::Coral => ToneTokens {
                text: "state-fault",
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
    /// `pixi install` on the workspace environment's manifest (#121).
    Installing,
    Starting,
    Running,
    Stopping(StopPhase),
    Finished {
        kind: String,
        exit: Option<i32>,
        /// The owner asked for the stop (#111).
        stop_requested: bool,
    },
    Failed(OwnedFailure),
}

/// Typed inputs to the owned-run transition table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedInput {
    BuildRequested,
    InstallRequested,
    StartRequested,
    Observed,
    StopRequested,
    Escalated(StopPhase),
    Unresolved,
    Finished {
        kind: String,
        exit: Option<i32>,
        stop_requested: bool,
    },
    ConnectionFailed,
}

impl OwnedRun {
    fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Building | Self::Installing | Self::Starting | Self::Running | Self::Stopping(_)
        )
    }
    /// Pure transition table. No I/O, no timers and no supervisor.
    pub fn apply(self, input: OwnedInput) -> Result<Self, &'static str> {
        match input {
            OwnedInput::BuildRequested
            | OwnedInput::InstallRequested
            | OwnedInput::StartRequested
                if self.is_active() =>
            {
                Err(OWNED_OPERATION_ACTIVE)
            }
            OwnedInput::BuildRequested => Ok(Self::Building),
            OwnedInput::InstallRequested => Ok(Self::Installing),
            OwnedInput::StartRequested => Ok(Self::Starting),
            OwnedInput::Observed => Ok(match self {
                Self::Starting => Self::Running,
                other => other,
            }),
            OwnedInput::StopRequested => match self {
                Self::Building | Self::Installing | Self::Starting | Self::Running => {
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
            OwnedInput::Finished {
                kind,
                exit,
                stop_requested,
            } => match self {
                unresolved @ Self::Failed(OwnedFailure::UnresolvedAfterKill) => Ok(unresolved),
                active if active.is_active() => Ok(Self::Finished {
                    kind,
                    exit,
                    stop_requested,
                }),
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
            Self::Installing => "Installing packages…".into(),
            Self::Starting => "Starting program…".into(),
            Self::Running => "Owned program active".into(),
            Self::Stopping(StopPhase::Graceful) => "Stopping owned execution…".into(),
            Self::Stopping(StopPhase::Terminate) => {
                "Stopping owned execution… terminate sent".into()
            }
            Self::Stopping(StopPhase::Kill) => "Stopping owned execution… kill sent".into(),
            Self::Finished {
                kind,
                exit,
                stop_requested,
            } => format!(
                "{kind} {}",
                crate::run_record::finished_status(*stop_requested, *exit)
            ),
            Self::Failed(OwnedFailure::CleanupRequested) => {
                "Failed; owned cleanup requested".into()
            }
            Self::Failed(OwnedFailure::UnresolvedAfterKill) => {
                "Failed; owned processes unresolved after kill".into()
            }
        }
    }
    /// The tone for this state (#78). A finished run with a nonzero or unknown
    /// exit is amber so an unexpected end is never read as a quiet success. A
    /// stop the owner asked for is muted like exit 0 (#111).
    pub fn tone(&self) -> Tone {
        match self {
            Self::Idle
            | Self::Finished { exit: Some(0), .. }
            | Self::Finished {
                stop_requested: true,
                ..
            } => Tone::Muted,
            Self::Building
            | Self::Installing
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

/// The refusal for a second open while a console session is starting, live
/// or closing (#100).
pub const CONSOLE_SESSION_OPEN: &str = "A console session is already open";
/// The refusal for a close without a starting, live or closing session.
pub const NO_CONSOLE_SESSION_TO_CLOSE: &str = "No console session to close";
/// The refusal for an open without a prepared workspace: there is no
/// context to export on top of the shell.
pub const CONSOLE_NEEDS_RUNTIME: &str =
    "Open a workspace and select a runtime before opening a console session";

/// The console session of the Terminal tab (#100, ADR 0004): the user's
/// login shell under the supervisor, a view of the window and not an owned
/// run. Every variant has exactly one display string.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleSession {
    #[default]
    Absent,
    Starting,
    Live,
    Closing(StopPhase),
    Exited {
        exit: Option<i32>,
    },
    Failed(OwnedFailure),
}

/// Typed inputs to the console session transition table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsoleInput {
    OpenRequested,
    Observed,
    CloseRequested,
    Escalated(StopPhase),
    Unresolved,
    Exited { exit: Option<i32> },
    ConnectionFailed,
}

/// A worker outcome as the banner shows it, never its debug form (#111).
pub fn outcome_word(outcome: &rosm_runtime::protocol::Outcome) -> &'static str {
    use rosm_runtime::protocol::Outcome;
    match outcome {
        Outcome::Success => "succeeded",
        Outcome::Failure => "failed",
        Outcome::Cancelled => "cancelled",
        Outcome::TimedOut => "timed out",
    }
}

/// The exit line of a console session: the shell's exit status, the signal
/// that ended it (a negative status from the launcher), or unknown.
pub fn console_exit_status(exit: Option<i32>) -> String {
    match exit {
        Some(code) if code < 0 => format!("Shell ended by signal {}", -code),
        Some(code) => format!("Shell exited with status {code}"),
        None => "Shell exited; status unknown".into(),
    }
}

impl ConsoleSession {
    /// Starting, live or closing: the session holds a shell process, so the
    /// window asks before closing (#100).
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Live | Self::Closing(_))
    }
    /// Pure transition table. No I/O, no timers and no supervisor.
    pub fn apply(self, input: ConsoleInput) -> Result<Self, &'static str> {
        match input {
            ConsoleInput::OpenRequested if self.is_active() => Err(CONSOLE_SESSION_OPEN),
            ConsoleInput::OpenRequested => Ok(Self::Starting),
            ConsoleInput::Observed => Ok(match self {
                Self::Starting => Self::Live,
                other => other,
            }),
            ConsoleInput::CloseRequested => match self {
                Self::Starting | Self::Live => Ok(Self::Closing(StopPhase::Graceful)),
                closing @ Self::Closing(_) => Ok(closing),
                _ => Err(NO_CONSOLE_SESSION_TO_CLOSE),
            },
            ConsoleInput::Escalated(phase) if self.is_active() => Ok(Self::Closing(phase)),
            ConsoleInput::Escalated(_) => Err(NO_CONSOLE_SESSION_TO_CLOSE),
            ConsoleInput::Unresolved => match self {
                Self::Closing(_) => Ok(Self::Failed(OwnedFailure::UnresolvedAfterKill)),
                _ => Err(NO_CONSOLE_SESSION_TO_CLOSE),
            },
            ConsoleInput::Exited { exit } => match self {
                unresolved @ Self::Failed(OwnedFailure::UnresolvedAfterKill) => Ok(unresolved),
                active if active.is_active() => Ok(Self::Exited { exit }),
                _ => Err("No console session to finish"),
            },
            ConsoleInput::ConnectionFailed => Ok(Self::Failed(OwnedFailure::CleanupRequested)),
        }
    }
    /// The exact user-visible string for this state.
    pub fn display(&self) -> String {
        match self {
            Self::Absent => "No console session".into(),
            Self::Starting => "Starting console session…".into(),
            Self::Live => "Console session active".into(),
            Self::Closing(StopPhase::Graceful) => "Closing console session…".into(),
            Self::Closing(StopPhase::Terminate) => "Closing console session… terminate sent".into(),
            Self::Closing(StopPhase::Kill) => "Closing console session… kill sent".into(),
            Self::Exited { exit } => console_exit_status(*exit),
            Self::Failed(OwnedFailure::CleanupRequested) => {
                "Console session failed; cleanup requested".into()
            }
            Self::Failed(OwnedFailure::UnresolvedAfterKill) => {
                "Console session failed; processes unresolved after kill".into()
            }
        }
    }
    /// The tone for this state. A shell that ended with a nonzero, signal or
    /// unknown status is amber, as a finished owned run is.
    pub fn tone(&self) -> Tone {
        match self {
            Self::Absent | Self::Exited { exit: Some(0) } => Tone::Muted,
            Self::Starting | Self::Live | Self::Closing(StopPhase::Graceful) => Tone::Plain,
            Self::Closing(StopPhase::Terminate | StopPhase::Kill) | Self::Exited { .. } => {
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
    /// The coordinator loads the native libraries before any worker starts
    /// (#60); the worker limits count only after it.
    Loading,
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
    /// The coordinator began loading native libraries, then ended it (#60).
    Loading,
    Loaded,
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
            WorldInput::Loading if self == Self::Starting => Self::Loading,
            WorldInput::Loaded if self == Self::Loading => Self::Starting,
            WorldInput::Loading | WorldInput::Loaded => self,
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
            // A pause stays requested until simulation time is observed
            // stopped (#146).
            WorldInput::Observed { paused: false }
                if self == Self::Pending(WorldOperation::Pause) =>
            {
                self
            }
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
            Self::Loading => rosm_runtime::warmup::LABEL.into(),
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
            Self::Starting | Self::Loading | Self::Running | Self::Paused | Self::Pending(_) => {
                Tone::Plain
            }
            Self::Invalidated => Tone::Amber,
            Self::Failed { .. } => Tone::Coral,
        }
    }
}

/// Rejection returned when a parameter request arrives while one is pending
/// for the selected node (#79).
pub const PARAMETER_OPERATION_PENDING: &str = "A parameter operation is already pending";
/// Rejection returned when a parameter request arrives with no node selected.
pub const NO_PARAMETER_NODE: &str = "Select a node to inspect its parameters";
/// The parameter type names the worker and the workbench exchange. They are
/// the `rcl_interfaces` parameter types written as words.
pub const PARAMETER_TYPES: [&str; 10] = [
    "bool",
    "integer",
    "double",
    "string",
    "byte_array",
    "bool_array",
    "integer_array",
    "double_array",
    "string_array",
    "not_set",
];

/// The node selected in the Graph view, by name and namespace. The backend
/// correlates every parameter result against it (#79).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedNode {
    pub name: String,
    pub namespace: String,
}
impl SelectedNode {
    /// The fully qualified node name: the namespace, one slash and the name.
    pub fn fully_qualified(&self) -> String {
        format!("{}/{}", self.namespace.trim_end_matches('/'), self.name)
    }
    /// The name the window shows: `unknown` while discovery reports rmw's
    /// placeholder name or namespace (#162).
    pub fn display_name(&self) -> String {
        if self.name == "_NODE_NAME_UNKNOWN_" || self.namespace == "_NODE_NAMESPACE_UNKNOWN_" {
            return UNKNOWN.to_owned();
        }
        self.fully_qualified()
    }
}

/// The one selection of the window (#166), shared by the sidebar, the Graph
/// view and the Inspector. Selecting a node clears a topic and the other
/// way round, because it holds one of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphSelection {
    #[default]
    None,
    Node(SelectedNode),
    /// A topic by name.
    Topic(String),
}

/// The four parameter operations the worker answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParameterOperation {
    List,
    Get,
    Set,
    SetAtomically,
}
impl ParameterOperation {
    pub const ALL: [Self; 4] = [Self::List, Self::Get, Self::Set, Self::SetAtomically];
    /// The operation word used in the display strings.
    pub fn name(self) -> &'static str {
        match self {
            Self::List => "List",
            Self::Get => "Get",
            Self::Set => "Set",
            Self::SetAtomically => "Atomic set",
        }
    }
    /// The protocol request name the worker declares in its hello.
    pub fn request(self) -> &'static str {
        match self {
            Self::List => "list_parameters",
            Self::Get => "get_parameters",
            Self::Set => "set_parameters",
            Self::SetAtomically => "set_parameters_atomically",
        }
    }
    pub fn from_request(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|operation| operation.request() == name)
    }
}

/// The parameter list of the selected node. Every variant has exactly one
/// display string (#79).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParameterState {
    #[default]
    NoSelection,
    Listing,
    Listed {
        count: usize,
    },
    Getting {
        count: usize,
    },
    Setting {
        name: String,
    },
    SettingAtomically {
        count: usize,
    },
    Set {
        name: String,
    },
    SetAll {
        count: usize,
    },
    Rejected {
        name: String,
        reason: String,
    },
    AtomicRejected {
        reason: String,
    },
    TimedOut {
        operation: ParameterOperation,
    },
    Failed {
        operation: ParameterOperation,
        reason: String,
    },
}
impl ParameterState {
    /// The operation in flight, when one is.
    pub fn pending(&self) -> Option<ParameterOperation> {
        match self {
            Self::Listing => Some(ParameterOperation::List),
            Self::Getting { .. } => Some(ParameterOperation::Get),
            Self::Setting { .. } => Some(ParameterOperation::Set),
            Self::SettingAtomically { .. } => Some(ParameterOperation::SetAtomically),
            _ => None,
        }
    }
    /// The exact user-visible string for this state.
    pub fn display(&self) -> String {
        match self {
            Self::NoSelection => NO_PARAMETER_NODE.into(),
            Self::Listing => "Listing parameters…".into(),
            Self::Listed { count } => format!("{count} parameters"),
            Self::Getting { count } => format!("Getting {count} values…"),
            Self::Setting { name } => format!("Setting {name}…"),
            Self::SettingAtomically { count } => {
                format!("Setting {count} parameters atomically…")
            }
            Self::Set { name } => format!("{name} set"),
            Self::SetAll { count } => format!("{count} parameters set"),
            Self::Rejected { name, reason } => format!("{name} rejected: {reason}"),
            Self::AtomicRejected { reason } => {
                format!("Atomic update rejected: {reason}. No value changed")
            }
            Self::TimedOut { operation } => {
                format!("{} timed out. Values unknown", operation.name())
            }
            Self::Failed { operation, reason } => {
                format!("{} failed: {reason}", operation.name())
            }
        }
    }
    /// The tone for this state.
    pub fn tone(&self) -> Tone {
        match self {
            Self::NoSelection => Tone::Muted,
            Self::Listing
            | Self::Listed { .. }
            | Self::Getting { .. }
            | Self::Setting { .. }
            | Self::SettingAtomically { .. }
            | Self::Set { .. }
            | Self::SetAll { .. } => Tone::Plain,
            Self::Rejected { .. } | Self::AtomicRejected { .. } | Self::TimedOut { .. } => {
                Tone::Amber
            }
            Self::Failed { .. } => Tone::Coral,
        }
    }
}

/// The last result word of one parameter row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowResult {
    #[default]
    NotRead,
    Read,
    Unchanged,
    Set,
    Rejected(String),
}
impl RowResult {
    pub fn display(&self) -> String {
        match self {
            Self::NotRead => "not read".into(),
            Self::Read => "read".into(),
            Self::Unchanged => "unchanged".into(),
            Self::Set => "set".into(),
            Self::Rejected(reason) => format!("rejected: {reason}"),
        }
    }
}

/// A value the node answered, as text, with the time it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadValue {
    pub text: String,
    pub read_at: String,
}

/// One parameter of the selected node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterRow {
    pub name: String,
    pub type_name: String,
    pub value: Option<ReadValue>,
    pub result: RowResult,
}

/// The endpoint that answered the last operation: the node, the service and
/// the worker's observation stamp. The parameter section and the lifecycle
/// section show it with the same words (#79, #81).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub node: String,
    pub service: String,
    pub observed_ns: u64,
}
pub type ParameterEndpoint = Endpoint;
pub type LifecycleEndpoint = Endpoint;
impl Endpoint {
    pub fn display(&self) -> String {
        format!(
            "{}, {}, observed at {} ns",
            self.node, self.service, self.observed_ns
        )
    }
}

/// A parameter request from the inspector. The names are the rows it touches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParameterRequest {
    List,
    /// An empty list reads every parameter.
    Get {
        names: Vec<String>,
    },
    Set {
        name: String,
    },
    SetAtomically {
        names: Vec<String>,
    },
}
impl ParameterRequest {
    pub fn operation(&self) -> ParameterOperation {
        match self {
            Self::List => ParameterOperation::List,
            Self::Get { .. } => ParameterOperation::Get,
            Self::Set { .. } => ParameterOperation::Set,
            Self::SetAtomically { .. } => ParameterOperation::SetAtomically,
        }
    }
}

/// The worker's answer to the pending request. The identity and request
/// correlation stays in the backend; the table only sees the observed facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParameterCompletion {
    Listed {
        /// Each name with its declared type.
        parameters: Vec<(String, String)>,
        endpoint: ParameterEndpoint,
    },
    Got {
        /// Each name with its value as text.
        values: Vec<(String, String)>,
        read_at: String,
        endpoint: ParameterEndpoint,
    },
    Set {
        name: String,
        accepted: bool,
        reason: String,
        endpoint: ParameterEndpoint,
    },
    SetAll {
        accepted: bool,
        reason: String,
        endpoint: ParameterEndpoint,
    },
    TimedOut,
    Failed {
        reason: String,
    },
}

/// Typed inputs to the parameter transition table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParameterInput {
    Selected(SelectedNode),
    /// Deselection, disconnect or invalidation.
    Cleared,
    Requested(ParameterRequest),
    Completed(ParameterCompletion),
    /// A text that does not parse as the chosen type. Only that row is
    /// marked and nothing is sent.
    ParseRefused {
        name: String,
        type_name: String,
    },
}

/// The parameter inspector of the selected node: the node, the state, the
/// rows and the endpoint that answered last.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parameters {
    pub node: Option<SelectedNode>,
    pub state: ParameterState,
    pub rows: Vec<ParameterRow>,
    pub endpoint: Option<ParameterEndpoint>,
    /// The rows the pending request touches, so a timeout can return them to
    /// `not read` and a rejected atomic set can mark them `unchanged`.
    #[serde(default)]
    pub pending_names: Vec<String>,
}
impl Parameters {
    /// True when this node is the selected one, so its result is current.
    pub fn is_selected(&self, node: &SelectedNode) -> bool {
        self.node.as_ref() == Some(node)
    }
    /// Apply the input to a copy and report the result without changing self.
    pub fn apply_check(&self, input: ParameterInput) -> Result<(), String> {
        self.clone().apply(input)
    }
    fn row_mut(&mut self, name: &str) -> Option<&mut ParameterRow> {
        self.rows.iter_mut().find(|row| row.name == name)
    }
    fn known(&self, names: &[String]) -> Result<(), String> {
        let node = self.node.as_ref().ok_or(NO_PARAMETER_NODE)?;
        for name in names {
            if !self.rows.iter().any(|row| &row.name == name) {
                return Err(format!("No parameter {name} on {}", node.fully_qualified()));
            }
        }
        Ok(())
    }
    /// Pure transition table. No I/O, no timers and no supervisor. A
    /// completion with no pending operation is a late result and is ignored.
    pub fn apply(&mut self, input: ParameterInput) -> Result<(), String> {
        match input {
            ParameterInput::Selected(node) => {
                *self = Self {
                    node: Some(node),
                    state: ParameterState::Listing,
                    ..Self::default()
                };
                Ok(())
            }
            ParameterInput::Cleared => {
                *self = Self::default();
                Ok(())
            }
            ParameterInput::Requested(request) => {
                if self.node.is_none() {
                    return Err(NO_PARAMETER_NODE.into());
                }
                if self.state.pending().is_some() {
                    return Err(PARAMETER_OPERATION_PENDING.into());
                }
                let (state, names) = match request {
                    ParameterRequest::List => (ParameterState::Listing, Vec::new()),
                    ParameterRequest::Get { names } => {
                        self.known(&names)?;
                        let names = if names.is_empty() {
                            self.rows.iter().map(|row| row.name.clone()).collect()
                        } else {
                            names
                        };
                        (ParameterState::Getting { count: names.len() }, names)
                    }
                    ParameterRequest::Set { name } => {
                        self.known(std::slice::from_ref(&name))?;
                        (ParameterState::Setting { name: name.clone() }, vec![name])
                    }
                    ParameterRequest::SetAtomically { names } => {
                        if names.is_empty() {
                            return Err("Mark at least one value to set atomically".into());
                        }
                        self.known(&names)?;
                        (
                            ParameterState::SettingAtomically { count: names.len() },
                            names,
                        )
                    }
                };
                self.state = state;
                self.pending_names = names;
                Ok(())
            }
            ParameterInput::Completed(completion) => {
                let Some(operation) = self.state.pending() else {
                    return Ok(());
                };
                let names = std::mem::take(&mut self.pending_names);
                match (operation, completion) {
                    (
                        ParameterOperation::List,
                        ParameterCompletion::Listed {
                            parameters,
                            endpoint,
                        },
                    ) => {
                        self.rows = parameters
                            .into_iter()
                            .map(|(name, type_name)| ParameterRow {
                                name,
                                type_name,
                                value: None,
                                result: RowResult::NotRead,
                            })
                            .collect();
                        self.state = ParameterState::Listed {
                            count: self.rows.len(),
                        };
                        self.endpoint = Some(endpoint);
                    }
                    (
                        ParameterOperation::Get,
                        ParameterCompletion::Got {
                            values,
                            read_at,
                            endpoint,
                        },
                    ) => {
                        for (name, text) in values {
                            if let Some(row) = self.row_mut(&name) {
                                row.value = Some(ReadValue {
                                    text,
                                    read_at: read_at.clone(),
                                });
                                row.result = RowResult::Read;
                            }
                        }
                        self.state = ParameterState::Listed {
                            count: self.rows.len(),
                        };
                        self.endpoint = Some(endpoint);
                    }
                    (
                        ParameterOperation::Set,
                        ParameterCompletion::Set {
                            name,
                            accepted,
                            reason,
                            endpoint,
                        },
                    ) => {
                        if let Some(row) = self.row_mut(&name) {
                            row.result = if accepted {
                                RowResult::Set
                            } else {
                                RowResult::Rejected(reason.clone())
                            };
                        }
                        self.state = if accepted {
                            ParameterState::Set { name }
                        } else {
                            ParameterState::Rejected { name, reason }
                        };
                        self.endpoint = Some(endpoint);
                    }
                    (
                        ParameterOperation::SetAtomically,
                        ParameterCompletion::SetAll {
                            accepted,
                            reason,
                            endpoint,
                        },
                    ) => {
                        for name in &names {
                            if let Some(row) = self.row_mut(name) {
                                row.result = if accepted {
                                    RowResult::Set
                                } else {
                                    RowResult::Unchanged
                                };
                            }
                        }
                        self.state = if accepted {
                            ParameterState::SetAll { count: names.len() }
                        } else {
                            ParameterState::AtomicRejected { reason }
                        };
                        self.endpoint = Some(endpoint);
                    }
                    (operation, ParameterCompletion::TimedOut) => {
                        // The node's state is unknown: the rows of the request
                        // show `not read` until the next Get.
                        for name in &names {
                            if let Some(row) = self.row_mut(name) {
                                row.value = None;
                                row.result = RowResult::NotRead;
                            }
                        }
                        self.state = ParameterState::TimedOut { operation };
                    }
                    (operation, ParameterCompletion::Failed { reason }) => {
                        self.state = ParameterState::Failed { operation, reason };
                    }
                    (operation, other) => {
                        self.state = ParameterState::Failed {
                            operation,
                            reason: format!("unexpected completion {other:?}"),
                        };
                        return Err(format!(
                            "{} completed with an answer for another operation",
                            operation.name()
                        ));
                    }
                }
                Ok(())
            }
            ParameterInput::ParseRefused { name, type_name } => {
                let reason = format!("value is not a {type_name}");
                if let Some(row) = self.row_mut(&name) {
                    row.result = RowResult::Rejected(reason.clone());
                }
                Err(PARAMETER_VALUE_REFUSED
                    .replace("{name}", &name)
                    .replace("{type}", &type_name))
            }
        }
    }
}

/// Rejection returned when a lifecycle request arrives while one is pending
/// for the selected node (#81).
pub const LIFECYCLE_OPERATION_PENDING: &str = "A lifecycle operation is already pending";
/// Rejection returned when a lifecycle request arrives with no node selected.
pub const NO_LIFECYCLE_NODE: &str = "Select a node to inspect its lifecycle";
/// The display string of a node without lifecycle services, and the rejection
/// of a transition request to one.
pub const NOT_A_MANAGED_NODE: &str = "Not a managed node";

/// The three lifecycle operations the worker answers (#81).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifecycleOperation {
    GetState,
    GetAvailableTransitions,
    ChangeState,
}
impl LifecycleOperation {
    pub const ALL: [Self; 3] = [
        Self::GetState,
        Self::GetAvailableTransitions,
        Self::ChangeState,
    ];
    /// The operation word used in the display strings.
    pub fn name(self) -> &'static str {
        match self {
            Self::GetState => "Get state",
            Self::GetAvailableTransitions => "Get available transitions",
            Self::ChangeState => "Change state",
        }
    }
    /// The protocol request name the worker declares in its hello.
    pub fn request(self) -> &'static str {
        match self {
            Self::GetState => "get_lifecycle_state",
            Self::GetAvailableTransitions => "get_available_transitions",
            Self::ChangeState => "change_lifecycle_state",
        }
    }
    pub fn from_request(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|operation| operation.request() == name)
    }
}

/// A lifecycle state as the node reports it: the upstream id and label. The
/// workbench shows the label and never maps it to another word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleLabel {
    pub id: u8,
    pub label: String,
}

/// One transition the node offers now, with the goal state it reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleTransition {
    pub id: u8,
    pub label: String,
    pub goal: LifecycleLabel,
}

/// The lifecycle section of the selected node. Every variant has exactly one
/// display string (#81). The section status string is the display string.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifecycleState {
    #[default]
    NoSelection,
    Discovering,
    NotManaged,
    Ready {
        state: String,
    },
    Transitioning {
        transition: String,
    },
    Observing {
        transition: String,
        accepted: bool,
    },
    Accepted {
        transition: String,
        state: String,
    },
    Rejected {
        transition: String,
        state: String,
    },
    Unreachable {
        transition: String,
        accepted: bool,
        reason: String,
    },
    TimedOut {
        transition: String,
    },
    Failed {
        operation: LifecycleOperation,
        reason: String,
    },
}
fn answer_word(accepted: bool) -> &'static str {
    if accepted { "accepted" } else { "rejected" }
}
impl LifecycleState {
    /// The exact user-visible string for this state.
    pub fn display(&self) -> String {
        match self {
            Self::NoSelection => NO_LIFECYCLE_NODE.into(),
            Self::Discovering => "Discovering lifecycle…".into(),
            Self::NotManaged => NOT_A_MANAGED_NODE.into(),
            Self::Ready { state } => state.clone(),
            Self::Transitioning { transition } => format!("{transition} requested"),
            Self::Observing {
                transition,
                accepted,
            } => format!("{transition} {}. reading state…", answer_word(*accepted)),
            Self::Accepted { transition, state } => {
                format!("{transition} accepted. observed {state}")
            }
            Self::Rejected { transition, state } => {
                format!("{transition} rejected. observed {state}")
            }
            Self::Unreachable {
                transition,
                accepted,
                reason,
            } => format!(
                "{transition} {}. node unreachable: {reason}",
                answer_word(*accepted)
            ),
            Self::TimedOut { transition } => format!("{transition} timed out. State unknown"),
            Self::Failed { operation, reason } => {
                format!("{} failed: {reason}", operation.name())
            }
        }
    }
    /// The tone for this state.
    pub fn tone(&self) -> Tone {
        match self {
            Self::NoSelection | Self::NotManaged => Tone::Muted,
            Self::Discovering
            | Self::Ready { .. }
            | Self::Transitioning { .. }
            | Self::Observing { .. }
            | Self::Accepted { .. } => Tone::Plain,
            Self::Rejected { .. } | Self::Unreachable { .. } | Self::TimedOut { .. } => Tone::Amber,
            Self::Failed { .. } => Tone::Coral,
        }
    }
}

/// The node's answer to the requested transition, as the requested field
/// shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestResult {
    Requested,
    Accepted,
    Rejected,
    TimedOut,
}
/// The requested field: the transition, its goal state as the node reported
/// it when it offered the transition, and the node's answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestedTransition {
    pub transition: String,
    pub goal: LifecycleLabel,
    pub result: RequestResult,
}
impl RequestedTransition {
    pub fn display(&self) -> String {
        let word = match self.result {
            RequestResult::Requested => "requested",
            RequestResult::Accepted => "accepted",
            RequestResult::Rejected => "rejected",
            RequestResult::TimedOut => "timed out",
        };
        format!("{} {word}", self.transition)
    }
}

/// The observed field: the state the worker read back after the transition.
/// It is never derived from the request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Observed {
    Reading,
    State(String),
    Unreachable(String),
    Unknown,
}
impl Observed {
    pub fn display(&self) -> String {
        match self {
            Self::Reading => "reading state…".into(),
            Self::State(state) => state.clone(),
            Self::Unreachable(reason) => format!("node unreachable: {reason}"),
            Self::Unknown => "State unknown".into(),
        }
    }
}

/// A lifecycle request from the inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleRequest {
    /// Read the state and the transitions again without a transition.
    Refresh,
    /// Request the offered transition with this id.
    Transition { id: u8 },
}

/// The worker's answer to the pending request. The identity and request
/// correlation stays in the backend; the table only sees the observed facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleCompletion {
    /// The get state answer. A node without lifecycle services is a success
    /// with `managed` false and no state.
    State {
        managed: bool,
        state: Option<LifecycleLabel>,
        endpoint: LifecycleEndpoint,
    },
    Transitions {
        transitions: Vec<LifecycleTransition>,
        endpoint: LifecycleEndpoint,
    },
    /// The change state answer: the node's own success flag.
    Changed {
        accepted: bool,
        endpoint: LifecycleEndpoint,
    },
    /// The worker found no such node in the graph.
    Unreachable {
        reason: String,
    },
    TimedOut {
        reason: String,
    },
    Failed {
        reason: String,
    },
}

/// Typed inputs to the lifecycle transition table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleInput {
    Selected(SelectedNode),
    /// Deselection, disconnect or invalidation.
    Cleared,
    Requested(LifecycleRequest),
    Completed(LifecycleCompletion),
}

/// The lifecycle section of the selected node: the node, the section state,
/// whether the node is managed, its current state, the transitions it offers,
/// the requested and observed fields, and the endpoint that answered last.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lifecycle {
    /// The selected node. It is the same node as `Parameters::node`: both
    /// sections are driven by the one selection in the Graph view (#79, #81).
    pub node: Option<SelectedNode>,
    pub state: LifecycleState,
    /// `None` until the worker answered the first get state.
    pub managed: Option<bool>,
    /// The state the node reported last. `None` while it is unknown.
    pub current: Option<LifecycleLabel>,
    pub transitions: Vec<LifecycleTransition>,
    pub requested: Option<RequestedTransition>,
    pub observed: Option<Observed>,
    pub endpoint: Option<LifecycleEndpoint>,
    /// The operation in flight. The table sets it for a request and for the
    /// follow-up it returns, and clears it on the completion.
    #[serde(default)]
    pub pending: Option<LifecycleOperation>,
}
impl Lifecycle {
    /// True when this node is the selected one, so its result is current.
    pub fn is_selected(&self, node: &SelectedNode) -> bool {
        self.node.as_ref() == Some(node)
    }
    /// The operation in flight, when one is.
    pub fn pending(&self) -> Option<LifecycleOperation> {
        self.pending
    }
    /// Apply the input to a copy and report the result without changing self.
    pub fn apply_check(&self, input: LifecycleInput) -> Result<Option<LifecycleOperation>, String> {
        self.clone().apply(input)
    }
    fn begin_discovery(&mut self) -> Option<LifecycleOperation> {
        *self = Self {
            node: self.node.take(),
            state: LifecycleState::Discovering,
            pending: Some(LifecycleOperation::GetState),
            ..Self::default()
        };
        Some(LifecycleOperation::GetState)
    }
    /// The state is unknown: the last observed word is not kept as current and
    /// the offered transitions are dropped with it.
    fn forget_state(&mut self) {
        self.current = None;
        self.transitions.clear();
    }
    fn set_requested(&mut self, result: RequestResult) {
        if let Some(requested) = &mut self.requested {
            requested.result = result;
        }
    }
    /// Pure transition table. No I/O, no timers and no supervisor. It returns
    /// the follow-up operation the backend sends next for the same node, and
    /// marks it pending. A completion with no pending operation is a late
    /// result and is ignored.
    pub fn apply(&mut self, input: LifecycleInput) -> Result<Option<LifecycleOperation>, String> {
        match input {
            LifecycleInput::Selected(node) => {
                *self = Self {
                    node: Some(node),
                    ..Self::default()
                };
                Ok(self.begin_discovery())
            }
            LifecycleInput::Cleared => {
                *self = Self::default();
                Ok(None)
            }
            LifecycleInput::Requested(request) => {
                let Some(node) = &self.node else {
                    return Err(NO_LIFECYCLE_NODE.into());
                };
                if self.pending.is_some() {
                    return Err(LIFECYCLE_OPERATION_PENDING.into());
                }
                match request {
                    LifecycleRequest::Refresh => Ok(self.begin_discovery()),
                    LifecycleRequest::Transition { id } => {
                        if self.managed != Some(true) {
                            return Err(NOT_A_MANAGED_NODE.into());
                        }
                        let Some(transition) = self.transitions.iter().find(|t| t.id == id) else {
                            return Err(format!(
                                "No transition {id} offered by {}",
                                node.fully_qualified()
                            ));
                        };
                        self.requested = Some(RequestedTransition {
                            transition: transition.label.clone(),
                            goal: transition.goal.clone(),
                            result: RequestResult::Requested,
                        });
                        self.observed = None;
                        self.state = LifecycleState::Transitioning {
                            transition: transition.label.clone(),
                        };
                        self.pending = Some(LifecycleOperation::ChangeState);
                        Ok(Some(LifecycleOperation::ChangeState))
                    }
                }
            }
            LifecycleInput::Completed(completion) => {
                let Some(operation) = self.pending.take() else {
                    return Ok(None);
                };
                let transition = match &self.state {
                    LifecycleState::Transitioning { transition }
                    | LifecycleState::Observing { transition, .. } => Some(transition.clone()),
                    _ => None,
                };
                let accepted = match &self.state {
                    LifecycleState::Observing { accepted, .. } => Some(*accepted),
                    _ => None,
                };
                match (operation, completion, transition) {
                    (
                        LifecycleOperation::GetState,
                        LifecycleCompletion::State {
                            managed: false,
                            endpoint,
                            ..
                        },
                        transition,
                    ) => {
                        self.endpoint = Some(endpoint);
                        self.managed = Some(false);
                        self.forget_state();
                        self.state = match (transition, accepted) {
                            // The services vanished after the node answered:
                            // the result is kept and the node is unreachable.
                            (Some(transition), Some(accepted)) => {
                                let reason = "node offers no lifecycle services".to_string();
                                self.observed = Some(Observed::Unreachable(reason.clone()));
                                LifecycleState::Unreachable {
                                    transition,
                                    accepted,
                                    reason,
                                }
                            }
                            _ => LifecycleState::NotManaged,
                        };
                        Ok(None)
                    }
                    (
                        LifecycleOperation::GetState,
                        LifecycleCompletion::State {
                            managed: true,
                            state: Some(state),
                            endpoint,
                        },
                        transition,
                    ) => {
                        self.endpoint = Some(endpoint);
                        self.managed = Some(true);
                        self.current = Some(state.clone());
                        self.state = match (transition, accepted) {
                            (Some(transition), Some(true)) => {
                                self.observed = Some(Observed::State(state.label.clone()));
                                LifecycleState::Accepted {
                                    transition,
                                    state: state.label,
                                }
                            }
                            (Some(transition), Some(false)) => {
                                self.observed = Some(Observed::State(state.label.clone()));
                                LifecycleState::Rejected {
                                    transition,
                                    state: state.label,
                                }
                            }
                            _ => LifecycleState::Discovering,
                        };
                        // The transitions the node offers depend on its state.
                        self.pending = Some(LifecycleOperation::GetAvailableTransitions);
                        Ok(Some(LifecycleOperation::GetAvailableTransitions))
                    }
                    (
                        LifecycleOperation::GetState,
                        LifecycleCompletion::State {
                            managed: true,
                            state: None,
                            ..
                        },
                        _,
                    ) => {
                        self.state = LifecycleState::Failed {
                            operation,
                            reason: "the node reported no state".into(),
                        };
                        Ok(None)
                    }
                    (
                        LifecycleOperation::GetAvailableTransitions,
                        LifecycleCompletion::Transitions {
                            transitions,
                            endpoint,
                        },
                        _,
                    ) => {
                        self.transitions = transitions;
                        self.endpoint = Some(endpoint);
                        if self.state == LifecycleState::Discovering {
                            self.state = LifecycleState::Ready {
                                state: self
                                    .current
                                    .as_ref()
                                    .map(|c| c.label.clone())
                                    .unwrap_or_default(),
                            };
                        }
                        Ok(None)
                    }
                    (
                        LifecycleOperation::ChangeState,
                        LifecycleCompletion::Changed { accepted, endpoint },
                        Some(transition),
                    ) => {
                        self.endpoint = Some(endpoint);
                        self.set_requested(if accepted {
                            RequestResult::Accepted
                        } else {
                            RequestResult::Rejected
                        });
                        self.observed = Some(Observed::Reading);
                        self.state = LifecycleState::Observing {
                            transition,
                            accepted,
                        };
                        // The observed result is the state read back, never
                        // the request.
                        self.pending = Some(LifecycleOperation::GetState);
                        Ok(Some(LifecycleOperation::GetState))
                    }
                    (_, LifecycleCompletion::Unreachable { reason }, transition) => {
                        self.forget_state();
                        self.state = match (transition, accepted) {
                            (Some(transition), Some(accepted)) => {
                                self.observed = Some(Observed::Unreachable(reason.clone()));
                                LifecycleState::Unreachable {
                                    transition,
                                    accepted,
                                    reason,
                                }
                            }
                            _ => {
                                self.observed = Some(Observed::Unreachable(reason.clone()));
                                LifecycleState::Failed {
                                    operation,
                                    reason: format!("node unreachable: {reason}"),
                                }
                            }
                        };
                        Ok(None)
                    }
                    (_, LifecycleCompletion::TimedOut { reason }, transition) => {
                        // A timeout is never a success: the state is unknown.
                        self.forget_state();
                        self.state = match transition {
                            Some(transition) => {
                                if accepted.is_none() {
                                    self.set_requested(RequestResult::TimedOut);
                                }
                                self.observed = Some(Observed::Unknown);
                                LifecycleState::TimedOut { transition }
                            }
                            None => LifecycleState::Failed { operation, reason },
                        };
                        Ok(None)
                    }
                    (_, LifecycleCompletion::Failed { reason }, _) => {
                        self.state = LifecycleState::Failed { operation, reason };
                        Ok(None)
                    }
                    (operation, other, _) => {
                        self.state = LifecycleState::Failed {
                            operation,
                            reason: format!("unexpected completion {other:?}"),
                        };
                        Err(format!(
                            "{} completed with an answer for another operation",
                            operation.name()
                        ))
                    }
                }
            }
        }
    }
}

/// The text a read value shows: a string as it is, any other value as JSON,
/// and the omitted count of a bounded preview after it.
pub fn value_text(value: &Value, omitted: u64) -> String {
    let text = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if omitted > 0 {
        format!("{text} … {omitted} more omitted")
    } else {
        text
    }
}

/// Parse the value field text for a parameter. A `{type}:` prefix names the
/// type to send; without one the declared type is used. Returns the chosen
/// type and the parsed value, or `None` when the text is not a value of that
/// type. Nothing is sent for `None`.
pub fn parse_parameter_text(text: &str, declared: &str) -> (String, Option<Value>) {
    let (type_name, value_text) = PARAMETER_TYPES
        .iter()
        .find_map(|candidate| {
            text.strip_prefix(candidate)
                .and_then(|rest| rest.strip_prefix(':'))
                .map(|rest| (candidate.to_string(), rest.trim_start()))
        })
        .unwrap_or((declared.to_owned(), text));
    let value = parse_parameter_value(value_text, &type_name);
    (type_name, value)
}

fn parse_scalar(text: &str, kind: &str) -> Option<Value> {
    match kind {
        "bool" => match text.trim() {
            "true" | "True" | "TRUE" => Some(Value::Bool(true)),
            "false" | "False" | "FALSE" => Some(Value::Bool(false)),
            _ => None,
        },
        "integer" => text.trim().parse::<i64>().ok().map(Value::from),
        "double" => text
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number),
        "string" => Some(Value::String(text.to_owned())),
        _ => None,
    }
}

fn element_matches(value: &Value, element: &str) -> bool {
    match element {
        "bool" => value.is_boolean(),
        "integer" => value.is_i64(),
        "double" => value.is_number(),
        "string" => value.is_string(),
        "byte" => value.as_u64().is_some_and(|byte| byte <= 255),
        _ => false,
    }
}

/// Parse one value text as the given type. Arrays are JSON arrays whose
/// elements all have the element type.
pub fn parse_parameter_value(text: &str, type_name: &str) -> Option<Value> {
    if let Some(element) = type_name.strip_suffix("_array") {
        let items = serde_json::from_str::<Value>(text.trim()).ok()?;
        let items = items.as_array()?;
        if items.iter().all(|item| element_matches(item, element)) {
            Some(Value::Array(items.clone()))
        } else {
            None
        }
    } else {
        parse_scalar(text, type_name)
    }
}

/// A text field whose refused submit is shown under it (#139): the inspector
/// parameter value field and the Start arguments field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InputField {
    ParameterValue,
    Arguments,
    /// The run output's Filter (#153).
    LogFilter,
    /// The launch arguments form of Open simulation… (#326).
    LaunchArguments,
    /// The Keyboard shortcuts modal's search field (#355).
    ShortcutSearch,
}
impl InputField {
    /// The stable id of the field's element and accessibility node.
    pub fn id(self) -> &'static str {
        match self {
            Self::ParameterValue => "parameter-value",
            Self::Arguments => "program-arguments",
            Self::LogFilter => "log-filter",
            Self::LaunchArguments => "modal-launch-arguments",
            Self::ShortcutSearch => "modal-shortcut-search",
        }
    }
    /// The id of the message node under the field.
    pub fn error_id(self) -> &'static str {
        match self {
            Self::ParameterValue => "parameter-value-error",
            Self::Arguments => "program-arguments-error",
            Self::LogFilter => "log-filter-error",
            Self::LaunchArguments => "modal-launch-arguments-error",
            Self::ShortcutSearch => "modal-shortcut-search-error",
        }
    }
}

/// The refusal of a value text that does not parse as the chosen type.
pub const PARAMETER_VALUE_REFUSED: &str = "{name}: value is not a {type}";

/// One accessible status region: a stable id, the display string as its
/// label and the tone the UI maps to a visual token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusNode {
    pub id: &'static str,
    pub label: String,
    pub tone: Tone,
}

/// Where a line of run output came from (#153). Program output is the
/// owned processes' stdout and stderr; Workbench is ROSM-2's own lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputSource {
    Stdout,
    Stderr,
    Rosout,
    Simulation,
    Workbench,
}
impl OutputSource {
    /// The word of the source column.
    pub fn word(self) -> &'static str {
        match self {
            Self::Stdout => "stdout",
            Self::Stderr => "stderr",
            Self::Rosout => "rosout",
            Self::Simulation => "simulation",
            Self::Workbench => "workbench",
        }
    }
    /// The bottom pane tab that lists the source.
    pub fn tab(self) -> crate::layout::OutputTab {
        use crate::layout::OutputTab;
        match self {
            Self::Stdout | Self::Stderr => OutputTab::Program,
            Self::Rosout => OutputTab::Rosout,
            Self::Simulation => OutputTab::Simulation,
            Self::Workbench => OutputTab::Workbench,
        }
    }
}

/// The severity of a line of run output (#153). Program stdout is `out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Out,
    Info,
    Warn,
    Error,
}
impl Severity {
    /// The word of the severity column.
    pub fn word(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
    pub fn tone(self) -> Tone {
        match self {
            Self::Out => Tone::Plain,
            Self::Info => Tone::Muted,
            Self::Warn => Tone::Amber,
            Self::Error => Tone::Coral,
        }
    }
    /// The severity of a stderr line: the ROS console level when the line
    /// starts with one, otherwise an error.
    fn of_stderr(text: &str) -> Self {
        let level = text.split_once(']').map(|(level, _)| level);
        match level {
            Some("[DEBUG" | "[INFO") => Self::Info,
            Some("[WARN" | "[WARNING") => Self::Warn,
            _ => Self::Error,
        }
    }
}

/// One line of run output (#153): the run it is kept under, its stamp,
/// source, node or component, severity and the verbatim text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    pub run: Option<String>,
    pub generation: Option<u64>,
    /// `12.300 s` while a simulation is open, `wall 10:31:04` otherwise,
    /// empty for a line read back from a record that holds no times.
    pub stamp: String,
    pub source: OutputSource,
    pub node: String,
    pub severity: Severity,
    pub text: String,
}

/// The process name of a launch output line, `[talker-1] …` → `talker`,
/// and the text after the prefix.
fn launch_process(text: &str) -> Option<(&str, &str)> {
    let (prefix, rest) = text.strip_prefix('[')?.split_once("] ")?;
    let (name, number) = prefix.rsplit_once('-')?;
    number
        .chars()
        .all(|c| c.is_ascii_digit())
        .then_some((name, rest))
}

/// The lines of a program output stream: stdout is `out`, stderr takes the
/// ROS console level. A launch line names its process; any other line
/// names `program`.
fn program_lines(
    source: OutputSource,
    program: &str,
    text: &str,
) -> impl Iterator<Item = (String, Severity, String)> {
    text.lines().map(move |line| {
        let (node, rest) = launch_process(line).unwrap_or((program, line));
        let severity = match source {
            OutputSource::Stderr => Severity::of_stderr(rest),
            _ => Severity::Out,
        };
        (node.to_owned(), severity, line.to_owned())
    })
}

fn historical_run_label(row: crate::views::RunRow) -> String {
    match row.generation {
        Some(generation) => format!("Run {}, generation {generation}, historical", row.run),
        None => format!("Run {}, historical", row.run),
    }
}

/// The most lines the window keeps; older ones are dropped and counted.
pub const JOURNAL_CAPACITY: usize = 10_000;
/// The newest records the Runs view lists; the loader counts the rest.
pub const LISTED_RECORDS: usize = 100;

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
    /// The `pixi.toml` beside the selected runtime file, when it exists (#120).
    #[serde(default)]
    pub manifest_path: Option<String>,
    /// The keys of each package that the selected prefixes do not provide,
    /// published whether or not the preparation was refused (#120).
    #[serde(default)]
    pub missing_dependencies: Vec<MissingDependencies>,
    /// The selected runtime's prefix, lock, manifest and pixi (#122).
    #[serde(default)]
    pub environment: Option<Environment>,
    pub entrypoint: Option<String>,
    /// The arguments field text, its vector and its error (#89). Start sends
    /// the vector; the text applies to the next Start only.
    #[serde(default)]
    pub arguments: ProgramArguments,
    /// The entry point the `USE_SIM_TIME_ARGUMENTS` fill was last decided
    /// for (#194), filled or left with its text: the same selection is never
    /// refilled, so the field stays the source of truth (#89).
    #[serde(default)]
    pub sim_time_filled_for: Option<String>,
    /// The entry point the program was selected from, or `None` for a file
    /// chosen with the picker (#82).
    #[serde(default)]
    pub selected_entry_point: Option<SelectedEntryPoint>,
    /// The launch arguments the selected launch file declares (#82). Start
    /// checks a launch run's `name:=value` pairs against them (#131).
    #[serde(default)]
    pub launch_arguments: Vec<LaunchArgument>,
    /// The arguments form of Open simulation… with a launch file (#326). A
    /// new id opens the form.
    #[serde(default)]
    pub launch_form: Option<LaunchForm>,
    /// The text reader stopped at that launch file (spec #320 Q10). A new id
    /// shows the evaluation dialog.
    #[serde(default)]
    pub evaluation_request: Option<EvaluationRequest>,
    /// The refusal of the last submit of each text field (#139). A field
    /// edit clears its entry; the banner never repeats it.
    #[serde(default)]
    pub field_errors: BTreeMap<InputField, String>,
    pub preview: Option<Value>,
    pub owned: OwnedRun,
    /// The console session of the Terminal tab (#100). It is a view of the
    /// window with its own record, never part of `owned`.
    pub console: ConsoleSession,
    /// The record id of the current or last console session.
    pub console_id: Option<String>,
    /// A built overlay exists for the selected workspace. The backend sets it
    /// from its own `built` handle after a program run finishes, so it cannot be
    /// derived from the owned-run state alone and stays a boolean (#76).
    pub build_ready: bool,
    /// The backend holds a build made in this window, though `build_ready`
    /// waits for the next run's command (#260).
    #[serde(default)]
    pub build_loaded: bool,
    /// The backend prepares the workspace; Build waits for it (#259).
    #[serde(default)]
    pub preparing: bool,
    /// The id of the build record whose install overlay the live owned
    /// program imports from. Set when Start is accepted and cleared when the
    /// owned run ends, so the view disables Delete for that record while the
    /// program runs (#80).
    #[serde(default)]
    pub live_build_record: Option<String>,
    /// The identity of the live owned run, set when Start is accepted and
    /// cleared when the run ends, so the header names it (#144).
    #[serde(default)]
    pub live_run: Option<rosm_runtime::protocol::RunIdentity>,
    /// Each process of the live launch run with the full node name its
    /// description expects, if any. Set when Start is accepted and cleared
    /// when the run ends, so the Graph view attributes nodes to it (#132).
    #[serde(default)]
    pub launch_nodes: Vec<(String, Option<String>)>,
    /// The full names of the nodes the live program's own process reported
    /// creating, cleared when the run ends (#162).
    #[serde(default)]
    pub program_nodes: Vec<String>,
    /// Each helper of the open simulation's configuration with the full node
    /// name it declares, if any, set when the simulation opens (#182).
    #[serde(default)]
    pub helper_nodes: Vec<(String, Option<String>)>,
    /// The model names the open simulation's configuration spawns, the
    /// robots Select robot prefers (#260).
    #[serde(default)]
    pub robot_models: Vec<String>,
    /// The full names of the nodes the last owned run claimed, kept after it
    /// ends so a failure can say which are gone from discovery (#158).
    #[serde(default)]
    pub ended_run_nodes: Vec<String>,
    /// The simulation run, exit code and wall time of a backend that exited
    /// before any world observation (#158). A new simulation clears it.
    #[serde(default)]
    pub open_failure: Option<(String, Option<i32>, u64)>,
    /// The run output journal of this window session (#153).
    pub log: VecDeque<LogLine>,
    pub log_dropped: u64,
    /// The earlier run the run output shows, or `None` for this session's
    /// journal (#153), and that run's lines read back from its record.
    #[serde(default)]
    pub journal_run: Option<String>,
    #[serde(default)]
    pub historical_journal: Vec<LogLine>,
    pub runs: Vec<Value>,
    /// Records the history loader read but did not list: `runs` keeps the
    /// newest `LISTED_RECORDS`, the folders stay on disk.
    #[serde(default)]
    pub older_records: usize,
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
    /// The node or topic the user selected last (#166). The window reads
    /// `selected()`, which falls back to the default.
    #[serde(default)]
    pub selection: GraphSelection,
    /// The parameter inspector of the node selected in the Graph view (#79).
    #[serde(default)]
    pub parameters: Parameters,
    /// The lifecycle section of the same selected node (#81).
    #[serde(default)]
    pub lifecycle: Lifecycle,
    pub bridge: Option<rosm_bridge::BridgeStatus>,
    pub bridge_evidence: Option<String>,
    pub scene_identity: Option<Identity>,
    pub entities: Option<Value>,
    /// The worker's last diagnostics list (#183), kept past the scene's
    /// invalidation so the final run record stores it.
    #[serde(default)]
    pub scene_diagnostics: Value,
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
    /// The worker's capture time and sequence of each accepted frame of the
    /// last second, plus the newest one before it (#152).
    #[serde(skip)]
    pub frame_window: VecDeque<(u64, u64)>,
    /// The scene camera's direction, which the scene thread keeps (#352).
    #[serde(skip)]
    pub camera: Camera,
    /// The selected Image topic's latest frame (#227), copied out of its
    /// leased buffer; the Inspector draws it while its topic's sample is held.
    #[serde(skip)]
    pub preview_image: Option<std::sync::Arc<PreviewImage>>,
    /// The Scene overlays turned on (#354), by `SceneOverlay` order, as the
    /// window's `Layout` keeps them for the workspace.
    #[serde(skip)]
    pub scene_overlays: [bool; 3],
    /// The overlay topics' latest messages (#354).
    #[serde(skip)]
    pub scene_feed: crate::overlays::SceneFeed,
}

/// One Image preview frame as the window draws it (#227): BGRA8, tight rows.
#[derive(Debug)]
pub struct PreviewImage {
    pub topic: String,
    pub sequence: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// When the window copied the frame, for its age (#230).
    pub received_at: std::time::Instant,
}

/// One Image preview frame's rows as the window's BGRA texture (#230):
/// `rgb8`, `bgr8` and `mono8`, each row read at `stride`, its padding
/// skipped; `None` for another encoding. 8-bit channels have no byte order,
/// so `is_bigendian` does not apply.
pub fn bgra(
    encoding: &str,
    width: usize,
    stride: usize,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let channels = match encoding {
        "rgb8" | "bgr8" => 3,
        "mono8" => 1,
        _ => return Ok(None),
    };
    if stride < width * channels {
        return Err(format!(
            "image preview step is shorter than a {encoding} row"
        ));
    }
    let pixels = bytes
        .chunks(stride)
        .flat_map(|row| row[..width * channels].chunks(channels))
        .flat_map(|p| match encoding {
            "rgb8" => [p[2], p[1], p[0], 255],
            "bgr8" => [p[0], p[1], p[2], 255],
            _ => [p[0], p[0], p[0], 255],
        })
        .collect();
    Ok(Some(pixels))
}
impl Default for WorkbenchState {
    fn default() -> Self {
        Self {
            view: View::Packages,
            historical: None,
            environment: None,
            context: None,
            graph: None,
            observation_selection: None,
            sample: None,
            diagnostic: None,
            workspace: None,
            selection_path: None,
            manifest_path: None,
            missing_dependencies: Vec::new(),
            entrypoint: None,
            arguments: ProgramArguments::default(),
            sim_time_filled_for: None,
            selected_entry_point: None,
            launch_arguments: Vec::new(),
            launch_form: None,
            evaluation_request: None,
            field_errors: BTreeMap::new(),
            preview: None,
            owned: OwnedRun::Idle,
            console: ConsoleSession::Absent,
            console_id: None,
            build_ready: false,
            build_loaded: false,
            preparing: false,
            live_build_record: None,
            live_run: None,
            launch_nodes: Vec::new(),
            program_nodes: Vec::new(),
            helper_nodes: Vec::new(),
            robot_models: Vec::new(),
            ended_run_nodes: Vec::new(),
            open_failure: None,
            log: VecDeque::new(),
            log_dropped: 0,
            journal_run: None,
            historical_journal: Vec::new(),
            runs: Vec::new(),
            historical_output: None,
            delete_failure: None,
            older_records: 0,
            scene: None,
            world: World::NotConfigured,
            selection: GraphSelection::None,
            parameters: Parameters::default(),
            lifecycle: Lifecycle::default(),
            bridge: None,
            bridge_evidence: None,
            scene_identity: None,
            entities: None,
            scene_diagnostics: Value::Null,
            picked: None,
            frame_descriptor: None,
            frame: None,
            frame_received_at: None,
            frame_window: VecDeque::new(),
            camera: Camera::default(),
            preview_image: None,
            scene_overlays: [false; 3],
            scene_feed: Default::default(),
            presentation: VecDeque::new(),
            control_timings: VecDeque::new(),
            input_feedback: VecDeque::new(),
            input_feedback_sequence: 0,
            pending_view_feedback: None,
        }
    }
}
impl WorkbenchState {
    /// The refusal shown under the field, if any (#139).
    pub fn field_error(&self, field: InputField) -> Option<&str> {
        self.field_errors.get(&field).map(String::as_str)
    }
    /// The message node under a refused field. Its id is the field's id with
    /// `-error`, so the view and the accessibility tree read one source.
    pub fn field_error_node(&self, field: InputField) -> Option<StatusNode> {
        self.field_error(field).map(|label| StatusNode {
            id: field.error_id(),
            label: label.to_owned(),
            tone: Tone::Coral,
        })
    }
    /// The ownership text of a discovered node, by its full name: owned by
    /// the live launch run when its description expects that name (#132).
    pub fn node_ownership(&self, node: &str) -> String {
        if let Some(word) = self.simulation_ownership(node) {
            return word;
        }
        match self
            .launch_nodes
            .iter()
            .find(|(_, expected)| expected.as_deref() == Some(node))
        {
            Some((process, _)) => OWNED_BY_LAUNCH_RUN.replace("{process}", process),
            None if self.program_nodes.iter().any(|name| name == node) => {
                OWNED_BY_PROGRAM.to_owned()
            }
            None => EXTERNAL_OWNERSHIP.to_owned(),
        }
    }
    /// The banner of a faulted bridge (#258): `Typed bridge fault: …` while
    /// the bridge status is `faulted`. A stop, a reset or a new open replaces
    /// the status, so the line goes only after the user acts.
    pub fn bridge_fault(&self) -> Option<String> {
        let status = self.bridge.as_ref().filter(|b| b.state == "faulted")?;
        Some(format!("Typed bridge fault: {}", status.error.as_deref()?))
    }
    /// Keep a new bridge status (#258). A new fault also goes to the
    /// Workbench log once, so it has a record after the banner goes.
    pub fn apply_bridge(&mut self, status: rosm_bridge::BridgeStatus) {
        let unchanged = self.bridge.as_ref().is_some_and(|previous| {
            previous.state == status.state
                && previous.error == status.error
                && previous.identity == status.identity
                && previous.ros == status.ros
                && previous.harmonic == status.harmonic
        });
        if unchanged {
            return;
        }
        if let Some(error) = &status.error
            && self.bridge.as_ref().and_then(|b| b.error.as_ref()) != Some(error)
        {
            self.append_workbench(
                "bridge",
                Severity::Error,
                format!("Typed bridge fault: {error}"),
            );
        }
        self.bridge = Some(status);
    }
    /// One line per bulk bridge mapping (#215, spec #184) from the native
    /// counters the bridge status carries: the ring, its drops and leases,
    /// and for a reliable mapping the run of full rings against its
    /// declared fault count, and `faulted` once the session faulted on that
    /// ring (the counters are the last good ones from before the fault).
    /// Empty until the first exchange.
    pub fn bridge_bulk_lines(&self) -> Vec<String> {
        let Some(status) = self.bridge.as_ref() else {
            return Vec::new();
        };
        let Some(counters) = status.harmonic["counters"].as_object() else {
            return Vec::new();
        };
        counters
            .iter()
            .filter(|(_, c)| c["buffers"].is_u64())
            .map(|(id, c)| {
                let buffers = c["buffers"].as_u64().unwrap_or(0);
                let mut line = format!(
                    "{}: {buffers} buffer{} × {:.1} KiB, {} dropped, {} leased",
                    c["ros_topic"].as_str().unwrap_or(id),
                    if buffers == 1 { "" } else { "s" },
                    c["max_bytes"].as_f64().unwrap_or(0.0) / 1024.0,
                    c["dropped"],
                    c["leased"]
                );
                if c["reliability"] == "reliable" {
                    line += &format!(", {} of {} full rings", c["full"], c["fault_after"]);
                }
                if status.state == "faulted" && status.fault_mapping.as_deref() == Some(id.as_str())
                {
                    line += ", faulted";
                }
                line
            })
            .collect()
    }
    /// The ownership text of a node the open simulation owns beside the
    /// program (#182): the typed bridge's node, or a helper's declared node.
    fn simulation_ownership(&self, node: &str) -> Option<String> {
        let bridge = self
            .bridge
            .as_ref()
            .map(|status| rosm_bridge::node_name(&status.identity));
        if bridge.as_deref() == Some(node) {
            return Some(OWNED_BY_BRIDGE.to_owned());
        }
        // The coordinator's own recorder, while its recording is live (#269).
        if node == RECORDER_NODE
            && self.simulation_open()
            && self
                .scene
                .as_ref()
                .is_some_and(|scene| scene["recording"]["active"] == true)
        {
            return Some(OWNED_BY_RECORDER.to_owned());
        }
        self.simulation_open()
            .then(|| {
                self.helper_nodes
                    .iter()
                    .find(|(_, expected)| expected.as_deref() == Some(node))
            })
            .flatten()
            .map(|(name, _)| OWNED_BY_HELPER.replace("{name}", name))
    }
    /// The processes of the live launch run, and the helpers of the open
    /// simulation, with no expected node name, so the inspector says why
    /// their nodes stay unattributed (#132, #182).
    pub fn runtime_named_processes(&self) -> Vec<String> {
        self.launch_nodes
            .iter()
            .chain(self.helper_nodes.iter().filter(|_| self.simulation_open()))
            .filter(|(_, expected)| expected.is_none())
            .map(|(process, _)| NODE_NAME_AT_RUNTIME.replace("{process}", process))
            .collect()
    }

    /// The header's run status sentence (#144), the one owned-run phrase
    /// (#146): `Owned run <n>, generation <g>, running` while an owned run is
    /// live, where `<n>` counts the owned program and launch records with
    /// the live one last; `No owned run active` when nothing runs or the last
    /// run ended settled. A run that ended badly keeps #136's words. A build
    /// or install reads in the build status, not here. It has the owned-run
    /// status id, so the run status is one node.
    pub fn header_run_status(&self) -> StatusNode {
        let live = self.live_run.as_ref();
        let number = self.owned_run_number();
        let (label, tone) = match (&self.owned, live) {
            (OwnedRun::Starting, Some(_)) => (format!("Starting run {number}"), Tone::Muted),
            (OwnedRun::Running, Some(run)) => (
                format!("Owned run {number}, generation {}, running", run.generation),
                Tone::Plain,
            ),
            (OwnedRun::Stopping(StopPhase::Graceful), Some(_)) => {
                (format!("Stopping run {number}"), Tone::Amber)
            }
            (OwnedRun::Stopping(StopPhase::Terminate), Some(_)) => (
                format!("Stop escalated, terminate sent, run {number}"),
                Tone::Amber,
            ),
            (OwnedRun::Stopping(StopPhase::Kill), Some(_)) => (
                format!("Stop escalated, kill sent, run {number}"),
                Tone::Amber,
            ),
            // The supervisor reports the phase only, not a pid (ADR 0005).
            (OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill), _) => (
                "Stop escalated, owned processes unresolved".to_owned(),
                Tone::Coral,
            ),
            (OwnedRun::Failed(OwnedFailure::CleanupRequested), _) => (
                "Connection lost, owned cleanup requested".to_owned(),
                Tone::Coral,
            ),
            (
                OwnedRun::Finished {
                    kind,
                    exit,
                    stop_requested: false,
                },
                _,
            ) if matches!(kind.as_str(), "run" | rosm_workspace::LAUNCH_KIND)
                && *exit != Some(0) =>
            {
                (
                    format!(
                        "Run {number} {}",
                        crate::run_record::finished_status(false, *exit)
                    ),
                    Tone::Coral,
                )
            }
            _ => ("No owned run active".to_owned(), Tone::Muted),
        };
        StatusNode {
            id: "owned-run-status",
            label,
            tone,
        }
    }
    /// The number of the live owned run, or of the last one when none is
    /// live: the owned program and launch records, with the live one last.
    fn owned_run_number(&self) -> usize {
        let live = self.live_run.as_ref().map(|run| run.id.as_str());
        let records = self
            .runs
            .iter()
            .filter(|record| {
                matches!(
                    record["kind"].as_str(),
                    Some("run" | rosm_workspace::LAUNCH_KIND)
                ) && live.is_none_or(|id| record["id"] != id)
            })
            .count();
        records + usize::from(live.is_some())
    }
    /// The fully qualified names of the discovered nodes no owned run
    /// claims, in discovery order, without ROSM-2's observer.
    pub fn external_nodes(&self) -> Vec<String> {
        self.node_rows()
            .into_iter()
            .filter(|row| row.ownership == "external")
            .map(|row| row.node.fully_qualified())
            .collect()
    }
    /// The reset confirmation (#147), built when Reset world… opens it: the
    /// body with run numbers from state and the external nodes discovery
    /// reports at that moment. The window keeps this value while the dialog
    /// is open, so a node that appears later does not change it.
    pub fn reset_dialog(&self) -> ResetDialog {
        let number = self.owned_run_number();
        let stop = if self.live_run.is_some() {
            format!("Run {number} will stop. ")
        } else {
            String::new()
        };
        let kept = match number {
            0 => "source code is kept".to_owned(),
            1 => "source code and the logs of run 1 are kept".to_owned(),
            n => format!("source code and the logs of runs 1 to {n} are kept"),
        };
        ResetDialog {
            body: format!(
                "{stop}The world and simulation time return to 0.000 s and a new generation \
                 starts. Live samples are cleared; {kept}."
            ),
            external_nodes: self.external_nodes(),
        }
    }
    /// The sidebar's Connected system rows (#148): every discovered node but
    /// ROSM-2's observer, `owned, <state>` when the live run's registry
    /// claims it and `external` otherwise.
    pub fn node_rows(&self) -> Vec<NodeRow> {
        let step = match self.owned {
            OwnedRun::Starting => "starting",
            OwnedRun::Stopping(_) => "stopping",
            _ => "running",
        };
        self.graph
            .as_ref()
            .and_then(|graph| graph["nodes"].as_array())
            .into_iter()
            .flatten()
            .map(|node| SelectedNode {
                name: node["name"].as_str().unwrap_or("").to_owned(),
                namespace: node["namespace"].as_str().unwrap_or("/").to_owned(),
            })
            .filter(|node| !node.name.starts_with(OBSERVER_NODE_PREFIX))
            .map(|node| {
                let (ownership, tag, step) =
                    if self.node_ownership(&node.fully_qualified()) == EXTERNAL_OWNERSHIP {
                        ("external".to_owned(), OwnershipTag::External, None)
                    } else {
                        (format!("owned, {step}"), OwnershipTag::Owned, Some(step))
                    };
                NodeRow {
                    node,
                    ownership,
                    tag,
                    step,
                }
            })
            .collect()
    }
    /// The default selection (#166): the first owned node, otherwise the
    /// first discovered node, in discovery order.
    pub fn default_selection(&self) -> GraphSelection {
        let rows = self.node_rows();
        rows.iter()
            .find(|row| self.node_ownership(&row.node.fully_qualified()) != EXTERNAL_OWNERSHIP)
            .or(rows.first())
            .map_or(GraphSelection::None, |row| {
                GraphSelection::Node(row.node.clone())
            })
    }
    /// The selection the window shows (#166): the user's while discovery
    /// still reports it, otherwise the default.
    pub fn selected(&self) -> GraphSelection {
        let present = match &self.selection {
            GraphSelection::None => false,
            GraphSelection::Node(node) => self.node_rows().iter().any(|row| &row.node == node),
            GraphSelection::Topic(name) => self.topic(name).is_some(),
        };
        if present {
            self.selection.clone()
        } else {
            self.default_selection()
        }
    }
    /// A discovered topic by name.
    pub fn topic(&self, name: &str) -> Option<&Value> {
        self.graph
            .as_ref()?
            .get("topics")?
            .as_array()?
            .iter()
            .find(|topic| topic["name"] == name)
    }
    /// A topic's measured rate, when it has a measured `hz`: the selected
    /// topic's from its latest sample, which also has the preview rate
    /// (#157), otherwise the one the observer measured for every drawn
    /// topic with the graph (#170).
    fn measured_rate(&self, name: &Value) -> Option<&Value> {
        let sampled = self
            .sample
            .as_ref()
            .filter(|sample| sample["topic"] == *name)
            .map(|sample| &sample["rate"]);
        let drawn = || {
            let name = name.as_str()?;
            self.graph.as_ref()?.get("rates")?.get(name)
        };
        sampled
            .filter(|rate| rate["hz"].is_f64())
            .or_else(|| drawn().filter(|rate| rate["hz"].is_f64()))
    }
    /// The age of the selected Image topic's picture, the one the stale
    /// rule reads (#290).
    fn picture_age(&self, name: &str) -> Option<std::time::Duration> {
        self.preview_image
            .as_ref()
            .filter(|frame| frame.topic == name)
            .map(|frame| frame.received_at.elapsed())
    }
    /// The rate the sidebar, the Graph and a node's topic notes show as
    /// current (#297). With the Inspector's stale rule (#290): once the
    /// picture is `PICTURE_STALE_AFTER` old, the sample's rate is the one from
    /// before the frames stopped, so only the observer's drawn rate counts.
    /// The drawn rate is measured against the time of each graph request, so
    /// it has no rate for a stopped topic.
    // shortcut: only an Image sample has an age, so a stopped topic of another
    // type keeps its sample's rate; add a sample receive time when one needs it.
    fn current_rate(&self, name: &Value) -> Option<&Value> {
        let stale = name
            .as_str()
            .and_then(|name| self.picture_age(name))
            .is_some_and(|age| age >= PICTURE_STALE_AFTER);
        if !stale {
            return self.measured_rate(name);
        }
        self.graph.as_ref()?["rates"]
            .get(name.as_str()?)
            .filter(|rate| rate["hz"].is_f64())
    }
    /// A topic's word at the right of its sidebar row: the measured rate of
    /// the selected topic (`5 Hz`, or `5 Hz wall-clock` without `/clock`),
    /// otherwise its kind (#157, #159). A volatile topic without a rate
    /// reads `not measured`, never `events`; `/rosout` and
    /// `/parameter_events` read `on event` as their diagram box does (#175).
    pub fn topic_word(&self, topic: &Value) -> String {
        let infrastructure = topic["name"]
            .as_str()
            .is_some_and(|name| crate::views::INFRASTRUCTURE_TOPICS.contains(&name));
        let kind = match topic_kind(topic) {
            "events" if infrastructure => ON_EVENT,
            "events" => NOT_MEASURED,
            kind => kind,
        };
        self.current_rate(&topic["name"])
            .map_or(kind.to_owned(), |rate| {
                let hz = rate["hz"].as_f64().unwrap_or(0.);
                if rate["clock"] == "sim" {
                    format!("{hz:.0} Hz")
                } else {
                    format!("{hz:.0} Hz {WALL_CLOCK}")
                }
            })
    }
    /// The inspector of a discovered topic (#149): one status phrase, the
    /// endpoints, the publisher's QoS with `unknown` for what discovery does
    /// not report, the latest message and, when the owned run publishes it,
    /// the owned node's parameters. The workbench runs no command for a
    /// topic, so there is no command preview.
    pub fn topic_inspector(&self, topic: &Value) -> Inspector {
        let name = topic["name"].as_str().unwrap_or("").to_owned();
        let publishers: Vec<SelectedNode> = topic["publishers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|publisher| SelectedNode {
                name: publisher["node"].as_str().unwrap_or("").to_owned(),
                namespace: publisher["namespace"].as_str().unwrap_or("/").to_owned(),
            })
            .collect();
        let owned: Vec<&SelectedNode> = publishers
            .iter()
            .filter(|node| self.node_ownership(&node.fully_qualified()) != EXTERNAL_OWNERSHIP)
            .collect();
        let type_name = topic["types"][0].as_str().map(str::to_owned);
        let sample = self
            .sample
            .as_ref()
            .filter(|sample| sample["topic"] == name);
        let undecodable = self.diagnostic.as_ref().is_some_and(|d| {
            d.starts_with(&format!("Sample {name} (")) && d.contains("type_support_unavailable")
        });
        let too_large = self.diagnostic.as_ref().is_some_and(|d| {
            d.starts_with(&format!("Sample {name} (")) && d.contains("image_too_large")
        });
        let age = self.picture_age(&name);
        // A stopped publisher leaves its last frame and rate; neither is current (#290).
        let stale = age.filter(|age| *age >= PICTURE_STALE_AFTER);
        let (status, tone) = if undecodable {
            (TYPE_SUPPORT_UNAVAILABLE.to_owned(), Tone::Amber)
        } else if too_large {
            (IMAGE_TOO_LARGE.to_owned(), Tone::Amber)
        } else if name == "/rosout" {
            (LOG_STREAM.to_owned(), Tone::Muted)
        } else if name == "/parameter_events" {
            (EVENT_STREAM.to_owned(), Tone::Muted)
        } else if type_name.as_deref() == Some("rosgraph_msgs/msg/Clock") {
            (ADVANCING.to_owned(), Tone::Muted)
        } else if topic_kind(topic) == "retained" {
            (RETAINED_SNAPSHOT.to_owned(), Tone::Muted)
        } else if let Some(stale) = stale {
            (
                NO_NEW_FRAME.replace("{age}", &stale.as_secs().to_string()),
                Tone::Amber,
            )
        } else if sample.is_some() {
            let word = self.topic_word(topic);
            let phrase = if word.contains(" Hz") {
                LIVE_SAMPLE_AT.replace("{rate}", &word)
            } else {
                LIVE_SAMPLE.to_owned()
            };
            (phrase, Tone::Muted)
        } else {
            (WAITING_FOR_MESSAGE.replace("{topic}", &name), Tone::Amber)
        };
        let plural = if publishers.len() == 1 {
            "publisher"
        } else {
            "publishers"
        };
        let ownership = match (owned.len(), publishers.len() - owned.len()) {
            (0, 0) => "no publisher".to_owned(),
            (_, 0) => format!("owned {plural}"),
            (0, _) => format!("external {plural}"),
            _ => "owned and external publishers".to_owned(),
        };
        let publisher = listed(Some(
            publishers.iter().map(SelectedNode::display_name).collect(),
        ));
        let qos = &topic["publishers"][0]["qos"];
        let rate = self
            .measured_rate(&topic["name"])
            .map_or(UNKNOWN.to_owned(), |rate| {
                let mut text = measured(rate);
                if let Some(preview) = rate["preview_hz"].as_f64() {
                    text += &format!(", {preview:.0} Hz preview");
                }
                if stale.is_some() {
                    text += BEFORE_STOP;
                }
                text
            });
        let mut sections = vec![InspectorSection {
            heading: "Endpoints",
            aside: None,
            rows: vec![
                ("Ownership".into(), ownership),
                ("Publisher".into(), publisher),
                (
                    "Subscribers".into(),
                    listed(endpoint_names(&topic["subscribers"])),
                ),
                ("Rate".into(), rate),
            ],
        }];
        sections.push(InspectorSection {
            heading: "QoS of the publisher",
            aside: None,
            rows: vec![
                ("Reliability".into(), qos_word(&qos["reliability"])),
                ("Durability".into(), qos_word(&qos["durability"])),
                ("History".into(), qos_word(&qos["history"])),
                (
                    "Depth".into(),
                    qos["depth"]
                        .as_u64()
                        .map_or(UNKNOWN.to_owned(), |d| d.to_string()),
                ),
            ],
        });
        if let Some(sample) = sample {
            let value = &sample["value"];
            let stamp = &value["header"]["stamp"];
            let stamp = if stamp.is_object() {
                stamp
            } else {
                &value["clock"]
            };
            let clock = if self.simulation_open() {
                "sim"
            } else {
                "wall"
            };
            let aside = stamp["sec"].as_u64().map(|sec| {
                let nanosec = stamp["nanosec"].as_u64().unwrap_or(0);
                format!("{clock} {sec}.{:03} s", nanosec / 1_000_000)
            });
            let mut rows = Vec::new();
            message_rows("", value, &mut rows, 24);
            if sample["type"] == "sensor_msgs/msg/LaserScan"
                && let Some(ranges) = value["ranges"].as_array()
                && let Some(row) = rows.iter_mut().find(|(key, _)| key == "ranges")
            {
                row.1 = scan_summary(ranges);
            }
            sections.push(InspectorSection {
                heading: "Latest message",
                aside,
                rows,
            });
        }
        // An Image sample carries its frame's descriptor, not its bytes
        // (#227); a refused frame leaves no picture (#230).
        let image = sample
            .map(|sample| &sample["image"])
            .filter(|image| image.is_object() && !too_large);
        let encoding = image.map(|image| image["encoding"].as_str().unwrap_or(UNKNOWN));
        let size = image.map(|image| format!("{} × {}", image["shape"][1], image["shape"][0]));
        let picture = size.as_ref().zip(encoding).map(|(size, encoding)| {
            if let Some(age) = stale {
                return format!("{size} · {encoding} · frame {} s old", age.as_secs());
            }
            let rate = self
                .measured_rate(&topic["name"])
                .map_or(UNKNOWN.to_owned(), measured);
            format!("{size} · {encoding} · {rate}")
        });
        let not_previewed = encoding
            .filter(|encoding| !DRAWN_ENCODINGS.contains(encoding))
            .map(|encoding| format!("not previewed: {encoding}"));
        let picture_description = size.zip(encoding).zip(age).map(|((size, encoding), age)| {
            format!(
                "Camera picture of {name}, {size}, {encoding}, frame {} s old",
                age.as_secs()
            )
        });
        let owned_node = owned.first().map(|node| (*node).clone());
        if let Some(node) = &owned_node {
            let rows = if self.parameters.node.as_ref() == Some(node) {
                self.parameters
                    .rows
                    .iter()
                    .map(|row| {
                        let value = row
                            .value
                            .as_ref()
                            .map_or(row.type_name.clone(), |v| v.text.clone());
                        (row.name.clone(), value)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            sections.push(InspectorSection {
                heading: "Owned node parameters",
                aside: None,
                rows,
            });
        }
        Inspector {
            tag: None,
            kind: "topic",
            name,
            type_name,
            status,
            tone,
            command: None,
            sections,
            owned_node,
            node_actions: Vec::new(),
            external_note: None,
            picture,
            not_previewed,
            picture_description,
        }
    }
    /// The inspector of a discovered node (#149, #168): its ownership word,
    /// its Data flow, its other interfaces, the owned program's command
    /// preview when the owned run claims it, and for an external node what
    /// ROSM-2 may do to it. Its parameters are the existing parameter section.
    pub fn node_inspector(&self, node: &SelectedNode) -> Inspector {
        let name = node.fully_qualified();
        let external = self.node_ownership(&name) == EXTERNAL_OWNERSHIP;
        let simulation_owned = self.simulation_ownership(&name).is_some();
        let status = self
            .node_rows()
            .into_iter()
            .find(|row| &row.node == node)
            .map_or("external".to_owned(), |row| row.ownership);
        let status = if external {
            "external, not managed by ROSM-2".to_owned()
        } else {
            status
        };
        let graph = self.graph.as_ref();
        let topics = graph
            .and_then(|graph| graph["topics"].as_array())
            .cloned()
            .unwrap_or_default();
        let is_node = |endpoint: &Value| {
            endpoint["node"] == node.name.as_str()
                && endpoint["namespace"].as_str().unwrap_or("/") == node.namespace
        };
        let is_observer = |endpoint: &Value| {
            endpoint["node"]
                .as_str()
                .is_some_and(|n| n.starts_with(OBSERVER_NODE_PREFIX))
        };
        // The indices of `key`'s endpoints that are this node.
        let mine = |topic: &Value, key: &str| -> Vec<usize> {
            topic[key]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter(|(_, e)| is_node(e))
                .map(|(i, _)| i)
                .collect()
        };
        // The observer's verdict over the pairs `keep` picks, without the
        // observer's own subscription; none when no pair is picked.
        let verdict = |topic: &Value, keep: &dyn Fn(usize, usize) -> bool| -> String {
            let Some(pairs) = topic["pairs"].as_array() else {
                return ", compatibility unknown".into();
            };
            let verdicts: Vec<_> = pairs
                .iter()
                .filter(|pair| {
                    let (p, s) = (
                        pair["publisher"].as_u64().unwrap_or(u64::MAX) as usize,
                        pair["subscriber"].as_u64().unwrap_or(u64::MAX) as usize,
                    );
                    keep(p, s) && !is_observer(&topic["subscribers"][s])
                })
                .map(|pair| pair["verdict"].as_str().unwrap_or(UNKNOWN))
                .collect();
            if verdicts.is_empty() {
                String::new()
            } else if verdicts.contains(&"incompatible") {
                ", incompatible".into()
            } else if verdicts.iter().all(|v| *v == "compatible") {
                ", compatible".into()
            } else {
                ", compatibility unknown".into()
            }
        };
        let note = |topic: &Value, reliability: Vec<String>| {
            let short = topic["types"][0]
                .as_str()
                .and_then(|t| t.rsplit('/').next())
                .unwrap_or(UNKNOWN);
            let rate = self
                .current_rate(&topic["name"])
                .map_or("rate not measured".to_owned(), measured);
            let mut reliability = reliability;
            reliability.sort();
            reliability.dedup();
            format!("{short}, {rate}, {}", reliability.join(" and "))
        };
        let flow: Vec<&Value> = topics
            .iter()
            .filter(|t| !ROS_OWN_TOPICS.contains(&t["name"].as_str().unwrap_or("")))
            .collect();
        let inputs: Option<Vec<String>> = flow
            .iter()
            .map(|topic| {
                topic["subscribers"].as_array()?;
                let subscribed = mine(topic, "subscribers");
                if subscribed.is_empty() {
                    return Some(None);
                }
                let publishers = &topic["publishers"];
                let reliability = publishers
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| qos_word(&p["qos"]["reliability"]))
                    .collect();
                Some(Some(format!(
                    "{} from {}\n{}{}",
                    topic["name"].as_str().unwrap_or(""),
                    peers(endpoint_names(publishers), "no publisher", "publishers"),
                    note(topic, reliability),
                    verdict(topic, &|_, s| subscribed.contains(&s)),
                )))
            })
            .collect::<Option<Vec<_>>>()
            .map(|items| items.into_iter().flatten().collect());
        let outputs: Vec<String> = flow
            .iter()
            .filter_map(|topic| {
                let published = mine(topic, "publishers");
                let reliability = published
                    .iter()
                    .map(|&i| qos_word(&topic["publishers"][i]["qos"]["reliability"]))
                    .collect();
                (!published.is_empty()).then(|| {
                    format!(
                        "{} to {}\n{}{}",
                        topic["name"].as_str().unwrap_or(""),
                        peers(
                            endpoint_names(&topic["subscribers"]),
                            "no subscriber",
                            "subscribers"
                        ),
                        note(topic, reliability),
                        verdict(topic, &|p, _| published.contains(&p)),
                    )
                })
            })
            .collect();
        let mut data_flow = flow_rows("In", inputs);
        data_flow.extend(flow_rows("Out", Some(outputs)));
        let services = graph
            .and_then(|graph| graph["services"].as_array())
            .map(
                |services| match services.iter().filter(|s| is_node(s)).count() {
                    0 => "none".to_owned(),
                    1 => "1 service, callable".to_owned(),
                    n => format!("{n} services, callable"),
                },
            )
            .unwrap_or(UNKNOWN.to_owned());
        let discovered = graph
            .and_then(|graph| graph["nodes"].as_array())
            .and_then(|nodes| {
                nodes.iter().find(|n| {
                    n["name"] == node.name.as_str()
                        && n["namespace"].as_str().unwrap_or("/") == node.namespace
                })
            });
        let names = |key: &str, prefix: &str| -> Option<Vec<String>> {
            Some(
                discovered?[key]
                    .as_array()?
                    .iter()
                    .map(|item| format!("{prefix}{}", item["name"].as_str().unwrap_or("")))
                    .collect(),
            )
        };
        let actions = match (
            names("action_servers", "server "),
            names("action_clients", "client "),
        ) {
            (None, None) => None,
            (servers, clients) => Some(
                servers
                    .into_iter()
                    .chain(clients)
                    .flatten()
                    .collect::<Vec<_>>(),
            ),
        };
        let lifecycle = match (self.lifecycle.is_selected(node), self.lifecycle.managed) {
            (true, Some(false)) => "not a managed node".to_owned(),
            (true, Some(true)) => self
                .lifecycle
                .current
                .as_ref()
                .map_or(UNKNOWN.to_owned(), |current| current.label.clone()),
            _ => UNKNOWN.to_owned(),
        };
        let also: Vec<String> = topics
            .iter()
            .filter(|t| ROS_OWN_TOPICS.contains(&t["name"].as_str().unwrap_or("")))
            .filter(|t| !mine(t, "publishers").is_empty())
            .map(|t| t["name"].as_str().unwrap_or("").to_owned())
            .collect();
        Inspector {
            tag: Some(if external {
                OwnershipTag::External
            } else {
                OwnershipTag::Owned
            }),
            kind: "node",
            name,
            type_name: None,
            status,
            tone: Tone::Muted,
            command: if external || simulation_owned {
                None
            } else {
                self.program_command()
            },
            sections: vec![
                InspectorSection {
                    heading: "Data flow",
                    aside: None,
                    rows: data_flow,
                },
                InspectorSection {
                    heading: "Interfaces",
                    aside: None,
                    rows: vec![
                        ("Services".into(), services),
                        (
                            "Service clients".into(),
                            listed(names("service_clients", "")),
                        ),
                        ("Actions".into(), listed(actions)),
                        ("Lifecycle".into(), lifecycle),
                        ("Also publishes".into(), listed(Some(also))),
                    ],
                },
            ],
            owned_node: None,
            node_actions: vec![
                (SET_A_PARAMETER, None),
                (CALL_A_SERVICE, Some(CALL_A_SERVICE_UNAVAILABLE)),
            ],
            external_note: external.then_some(EXTERNAL_NODE_NOTE),
            picture: None,
            not_previewed: None,
            picture_description: None,
        }
    }
    /// The failure cases the observed facts show (#158), each with its owner.
    pub fn failures(&self) -> Vec<FailureCase> {
        let mut failures = self.no_subscription_failures();
        failures.extend(self.program_exit_failure());
        failures.extend(self.open_failure_case());
        failures
    }
    /// The simulation backend exited. Before any world observation, so with
    /// `/clock` never published, the open failed (#158).
    pub fn note_backend_exit(&mut self, run: &str, code: Option<i32>, at_unix_ns: u64) {
        let never_observed = matches!(
            self.world,
            World::Starting
                | World::Loading
                | World::Failed {
                    operation: WorldOperation::Start,
                    ..
                }
        );
        // The coordinator reports its stop before its process exits: the
        // exit then completes the failure the stop already recorded.
        if let Some((failed, failed_code, at)) = &mut self.open_failure
            && failed == run
        {
            *failed_code = code.or(*failed_code);
            *at = at_unix_ns;
        } else if never_observed && self.clock().is_none() {
            self.open_failure = Some((run.to_owned(), code, at_unix_ns));
        }
    }
    /// `Simulation failed to open`, owned by ROSM-2.
    fn open_failure_case(&self) -> Option<FailureCase> {
        let (run, code, at) = self.open_failure.as_ref()?;
        let code = code.map_or("status unknown".to_owned(), |code| format!("code {code}"));
        let at = crate::views::wall_time(*at);
        let program = match &self.live_run {
            Some(live) => format!("{} running", live.id),
            None => "program not started".to_owned(),
        };
        let stderr = self
            .log
            .iter()
            .filter(|line| {
                line.source == OutputSource::Simulation && line.run.as_deref() == Some(run)
            })
            .map(|line| line.text.clone())
            .collect();
        Some(FailureCase {
            owner: OWNER_ROSM2,
            title: "Simulation failed to open",
            evidence: vec![
                ("process", format!("backend exited, {code}, at wall {at}")),
                ("simulation", "/clock never published".into()),
                ("process", program),
                ("simulation", format!("Scene: {NO_SIMULATION_OPEN}")),
            ],
            verbatim: Some(("backend stderr, verbatim".into(), stderr)),
            actions: self
                .runs
                .iter()
                .find(|record| record["id"] == run.as_str())
                .and_then(|record| record["configuration"].as_str())
                .map(|path| FailureAction::RetryOpen(path.to_owned()))
                .into_iter()
                .chain([FailureAction::SimulationOutput])
                .collect(),
        })
    }
    /// `Program exited with an error`: the owned program ended with a
    /// nonzero exit the owner did not ask for. The time is its run record's,
    /// the text its stderr lines in the journal.
    fn program_exit_failure(&self) -> Option<FailureCase> {
        let OwnedRun::Finished {
            kind,
            exit: Some(code),
            stop_requested: false,
        } = &self.owned
        else {
            return None;
        };
        if *code == 0 || !matches!(kind.as_str(), "run" | rosm_workspace::LAUNCH_KIND) {
            return None;
        }
        let record = self.runs.iter().find(|run| run["kind"] == kind.as_str())?;
        let run = record["id"].as_str()?;
        let at = record["finished_at_unix_ns"]
            .as_u64()
            .map_or(String::new(), |ns| {
                format!(", at wall {}", crate::views::wall_time(ns))
            });
        let mut evidence = vec![("process", format!("{run} exited, code {code}{at}"))];
        let listed: Vec<String> = self
            .node_rows()
            .iter()
            .map(|row| row.node.fully_qualified())
            .collect();
        for node in &self.ended_run_nodes {
            if !listed.contains(node) {
                evidence.push(("discovery", format!("{node} gone from the graph")));
            }
        }
        let stderr: Vec<String> = self
            .log
            .iter()
            .filter(|line| line.source == OutputSource::Stderr && line.run.as_deref() == Some(run))
            .map(|line| line.text.clone())
            .collect();
        let actions = traceback_location(&stderr)
            .map(|(path, line)| FailureAction::OpenAt { path, line })
            .into_iter()
            .collect();
        Some(FailureCase {
            owner: OWNER_PROGRAM,
            title: "Program exited with an error",
            evidence,
            verbatim: Some((format!("program stderr, {run}, verbatim"), stderr)),
            actions,
        })
    }
    /// `Node has no subscriptions`: an owned node of the running program that
    /// discovery reports with no subscription, apart from ROS's own topics.
    /// An endpoint list the observer does not report is never read as 0.
    fn no_subscription_failures(&self) -> Vec<FailureCase> {
        if self.owned != OwnedRun::Running {
            return Vec::new();
        }
        let topics: Vec<&Value> = self
            .graph
            .as_ref()
            .and_then(|graph| graph["topics"].as_array())
            .into_iter()
            .flatten()
            .filter(|topic| !ROS_OWN_TOPICS.contains(&topic["name"].as_str().unwrap_or("")))
            .collect();
        let Some(endpoints) = topics
            .iter()
            .map(|topic| {
                Some((
                    topic["name"].as_str().unwrap_or("").to_owned(),
                    endpoint_names(&topic["publishers"])?,
                    endpoint_names(&topic["subscribers"])?,
                ))
            })
            .collect::<Option<Vec<_>>>()
        else {
            return Vec::new();
        };
        self.node_rows()
            .into_iter()
            .filter(|row| row.ownership != "external")
            .filter_map(|row| {
                let name = row.node.fully_qualified();
                let subscriptions = endpoints.iter().filter(|(_, _, s)| s.contains(&name));
                if subscriptions.count() > 0 {
                    return None;
                }
                let publishes = endpoints.iter().filter(|(_, p, _)| p.contains(&name));
                let mut evidence = vec![(
                    "discovery",
                    format!(
                        "{name}: 0 subscriptions, {}",
                        counted(publishes.clone().count(), "publisher")
                    ),
                )];
                // The topics it publishes, and the published topics nothing reads.
                for (topic, publishers, subscribers) in &endpoints {
                    if !publishers.contains(&name)
                        && (publishers.is_empty() || !subscribers.is_empty())
                    {
                        continue;
                    }
                    let external = publishers
                        .iter()
                        .filter(|p| self.node_ownership(p) == EXTERNAL_OWNERSHIP)
                        .count();
                    let owned = publishers.len() - external;
                    let mut counts = Vec::new();
                    if owned > 0 {
                        counts.push(counted(owned, "owned publisher"));
                    }
                    if external > 0 {
                        counts.push(counted(external, "external publisher"));
                    }
                    counts.push(counted(subscribers.len(), "subscriber"));
                    evidence.push(("discovery", format!("{topic}: {}", counts.join(", "))));
                }
                // rcl names a node's logger by its full name without the
                // first slash, dots for the other slashes.
                let logger = name.trim_start_matches('/').replace('/', ".");
                let quoted = self
                    .log
                    .iter()
                    .rev()
                    .find(|line| line.source == OutputSource::Rosout && line.node == logger)
                    .map_or(format!("no line from {name}"), |line| line.text.clone());
                evidence.push(("/rosout", quoted));
                Some(FailureCase {
                    owner: OWNER_PROGRAM,
                    title: "Node has no subscriptions",
                    evidence,
                    verbatim: None,
                    actions: vec![
                        FailureAction::OpenInEditor,
                        FailureAction::InspectNode(row.node),
                    ],
                })
            })
            .collect()
    }
    /// The owned program's command preview: the executable and the argument
    /// vector Start hands the supervisor, once a build resolved them.
    pub fn program_command(&self) -> Option<Vec<String>> {
        let command = &self.preview.as_ref()?["program"]["command"];
        let executable = command["executable"].as_str()?.to_owned();
        let args = command["args"].as_array()?.iter().filter_map(Value::as_str);
        Some(
            std::iter::once(executable)
                .chain(args.map(str::to_owned))
                .collect(),
        )
    }
    /// The sidebar's Environment profile row, or `None` with no runtime
    /// selected (#148). The issues are a missing prefix and every missing
    /// dependency line, blocking or exec, test and doc warning (#165).
    pub fn environment_row(&self) -> Option<EnvironmentRow> {
        self.selection_path.as_ref()?;
        let manifest = self.manifest_path.as_deref().map(Path::new);
        let issues: Vec<String> = self
            .environment
            .as_ref()
            .filter(|environment| !environment.installed)
            .map(|_| NOT_INSTALLED_YET.to_owned())
            .into_iter()
            .chain(
                self.missing_dependencies
                    .iter()
                    .flat_map(|missing| missing_dependency_rows(missing, manifest)),
            )
            .collect();
        let (status, tone) = match issues.len() {
            0 => ("Jazzy, pinned".to_owned(), Tone::Plain),
            1 => ("1 issue".to_owned(), Tone::Amber),
            n => (format!("{n} issues"), Tone::Amber),
        };
        Some(EnvironmentRow {
            name: self.environment_label(),
            status,
            tone,
            issues,
        })
    }
    /// The header's graph summary (#144): the observed domain and the
    /// number of discovered nodes no owned run claims.
    pub fn graph_summary(&self) -> Option<String> {
        let domain = &self.observation_selection.as_ref()?["domain"];
        let external = self.external_nodes().len();
        let noun = if external == 1 { "node" } else { "nodes" };
        Some(format!("domain {domain}, {external} external {noun}"))
    }
    /// What `Open in editor` hands to the editor command: the selected
    /// program file, else the workspace root (#144). A program under the
    /// workspace's `.rosm` folder is a build's installed copy: editing it
    /// changes the overlay the observer verifies, so the workspace root goes
    /// instead (#162 F2).
    pub fn editor_target(&self) -> Option<String> {
        let root = self
            .workspace
            .as_ref()
            .and_then(|w| w["root"].as_str())
            .map(str::to_owned);
        let generated = |path: &String| {
            root.as_ref()
                .is_some_and(|root| Path::new(path).starts_with(Path::new(root).join(".rosm")))
        };
        self.entrypoint.clone().filter(|p| !generated(p)).or(root)
    }
    /// The open workspace's name and path, for the header.
    pub fn workspace_identity(&self) -> Option<(String, String)> {
        let root = self.workspace.as_ref()?["root"].as_str()?;
        let name = Path::new(root).file_name()?.to_string_lossy().into_owned();
        // The home folder reads `~` (#163).
        let path = std::env::var("HOME")
            .ok()
            .filter(|home| !home.is_empty())
            .and_then(|home| Path::new(root).strip_prefix(home).ok())
            .map_or_else(|| root.to_owned(), |rest| format!("~/{}", rest.display()));
        Some((name, path))
    }
    /// The environment label of the header and the Environment row: the
    /// profile name of the selected prefix (#163), `pixi <environment>` for a
    /// pixi environment and the prefix folder otherwise. Before the backend
    /// prepares the environment, the runtime selection's name.
    pub fn environment_label(&self) -> String {
        if let Some(prefix) = self.environment.as_ref().map(|e| Path::new(&e.prefix)) {
            let name = prefix.file_name().map(|n| n.to_string_lossy());
            if let Some(name) = name {
                return if prefix.parent().is_some_and(|p| p.ends_with(".pixi/envs")) {
                    format!("pixi {name}")
                } else {
                    name.into_owned()
                };
            }
        }
        self.selection_path
            .as_deref()
            .and_then(|path| Path::new(path).file_stem())
            .map_or_else(
                || "No runtime selected".to_owned(),
                |stem| stem.to_string_lossy().into_owned(),
            )
    }
    /// The four status regions. This is the only source of the status labels
    /// the UI shows and announces, so the accessible label is the display
    /// string by construction (#78, #79, #81).
    pub fn status_nodes(&self) -> [StatusNode; 4] {
        [
            self.header_run_status(),
            self.simulation_phrase(),
            StatusNode {
                id: "parameter-status",
                label: self.parameters.state.display(),
                tone: self.parameters.state.tone(),
            },
            StatusNode {
                id: "lifecycle-status",
                label: self.lifecycle.state.display(),
                tone: self.lifecycle.state.tone(),
            },
        ]
    }
    pub fn begin_scene(&mut self, identity: Identity) {
        self.invalidate_scene();
        self.scene_diagnostics = Value::Null;
        self.camera = Camera::default();
        self.scene_identity = Some(identity);
    }
    pub fn invalidate_scene(&mut self) {
        self.scene_identity = None;
        self.entities = None;
        self.picked = None;
        self.frame = None;
        self.frame_descriptor = None;
        self.frame_received_at = None;
        self.frame_window.clear();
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
        let capture = frame.descriptor.capture_ns;
        self.frame_window
            .push_back((capture, frame.descriptor.sequence));
        while self.frame_window.len() > 240
            || self
                .frame_window
                .get(1)
                .is_some_and(|(at, _)| *at + SECOND_NS <= capture)
        {
            self.frame_window.pop_front();
        }
        self.frame_descriptor = Some(frame.descriptor.clone());
        self.frame = Some(std::sync::Arc::new(frame));
    }

    pub fn connect(&mut self, identity: Identity) {
        self.context = Some(identity);
        self.graph = None;
        self.sample = None;
        // A new connection forgets the old overlay feed (#354).
        self.forget_scene_feed();
        // The connection ends only its own "Connecting …" banner; an error
        // set since then (a failed start) stays shown (#261).
        if self
            .diagnostic
            .as_deref()
            .is_some_and(|d| d.starts_with("Connecting "))
        {
            self.diagnostic = None;
        }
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
        // A stale value is never read as current: the node selection, the
        // list, the lifecycle fields and every result go with the connection
        // (#79, #81).
        self.parameters = Parameters::default();
        self.lifecycle = Lifecycle::default();
        self.field_errors.remove(&InputField::ParameterValue);
        // The worker drops the scan, path and frames drawn from it (#349).
        self.forget_scene_feed();
        self.diagnostic = Some(diagnostic.into());
    }
    /// Forget the overlay feed and keep the overlays turned on; the
    /// revision changes, so the scene draws the empty layers.
    fn forget_scene_feed(&mut self) {
        let overlays = self.scene_overlays;
        self.set_scene_overlays([false; 3]);
        self.set_scene_overlays(overlays);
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
    /// Delete run record is enabled only when a historical record is selected,
    /// that record is not live, and it is not the build record the live
    /// program imports its overlay from (#80). The backend refuses again by
    /// the active operation, so this guard is the view's, not the only one.
    pub fn can_delete_record(&self, id: &str) -> bool {
        self.historical.as_deref() == Some(id)
            && self.live_build_record.as_deref() != Some(id)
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
                | World::Loading
                | World::Running
                | World::Paused
                | World::Pending(_)
                | World::Invalidated
                | World::Failed { .. }
        )
    }
    /// Stop acts on a build, a program or a live simulation lease, but not
    /// on a simulation that is open and not started: Close simulation does (#178).
    pub fn can_stop(&self) -> bool {
        self.historical.is_none()
            && !self.simulation_unstarted()
            && (matches!(
                self.owned,
                OwnedRun::Building | OwnedRun::Installing | OwnedRun::Starting | OwnedRun::Running
            ) || self.world_live())
    }
    /// Cmd-. stops a started run, also while a past run is selected, and
    /// never closes an unstarted simulation (#178).
    pub fn shortcut_stops(&self) -> bool {
        self.is_busy() && !self.simulation_unstarted()
    }
    /// Stop owned run shows while a build, an install or a program runs
    /// (#163, #178); the simulation then has Close simulation (#259).
    pub fn stop_owned_run_shown(&self) -> bool {
        self.owned.is_active()
    }
    /// Close simulation shows while a simulation is open and no build,
    /// install or program runs, started or not (#178, #259). A selected
    /// past run does not hide it: closing does not touch that run.
    pub fn can_close_simulation(&self) -> bool {
        self.simulation_open() && !self.owned.is_active()
    }
    /// An owned operation or a live simulation holds the workspace controls.
    pub fn is_busy(&self) -> bool {
        self.owned.is_active() || self.world_live()
    }
    /// The waiting line of the selected topic's preview: shown while no
    /// sample of that topic is held and no refusal of that topic's sample is
    /// in the banner (#138).
    pub fn preview_waiting(&self, topic: &str) -> Option<String> {
        let refused = self
            .diagnostic
            .as_ref()
            .is_some_and(|d| d.starts_with(&format!("Sample {topic} (")));
        (!refused && self.sample.as_ref().is_none_or(|s| s["topic"] != topic))
            .then(|| WAITING_FOR_MESSAGE.replace("{topic}", topic))
    }
    /// The delivery line under a sample: the QoS the preview subscription
    /// took from the topic's publishers (#138).
    pub fn preview_delivery(sample: &Value) -> String {
        let word = |name: &str| {
            sample["preview_qos"][name]
                .as_str()
                .unwrap_or("unknown")
                .replace('_', " ")
        };
        format!(
            "Preview delivery: {}, {}, latest sample, original publisher QoS shown above",
            word("reliability"),
            word("durability")
        )
    }
    /// The runtime line of the Packages view: the selection's prefix path
    /// and lock file name, so a workspace environment is visible by its path
    /// (#122). A missing prefix reads `NOT_INSTALLED_YET` instead of the
    /// lock (#141).
    pub fn runtime_line(&self) -> Option<String> {
        let environment = self.environment.as_ref()?;
        let state = if environment.installed {
            environment.lock.as_str()
        } else {
            NOT_INSTALLED_YET
        };
        Some(format!("{}, {state}", environment.prefix))
    }
    /// The Install packages button: none without a manifest beside the
    /// selection; disabled with the reason when pixi is not found. A live
    /// operation leaves it enabled; the backend refuses the click with
    /// `OWNED_OPERATION_ACTIVE` (#122).
    pub fn install_button(&self) -> Option<InstallButton> {
        let environment = self.environment.as_ref()?;
        environment.manifest.as_ref()?;
        Some(match environment.pixi {
            Some(_) => InstallButton {
                label: INSTALL_PACKAGES.into(),
                enabled: true,
            },
            None => InstallButton {
                label: format!("{INSTALL_PACKAGES}, {}", crate::console::PIXI_NOT_FOUND),
                enabled: false,
            },
        })
    }
    /// An entry point row is enabled when the entry point is selectable and
    /// no owned run holds the controls (#82); an open simulation does not
    /// (#193).
    pub fn can_select_entry_point(&self, entry: &EntryPoint) -> bool {
        entry.unselectable.is_none() && !self.owned.is_active()
    }
    /// Build needs a prepared preview and no owned run; it works beside an
    /// open simulation while no program is live (#193).
    pub fn can_build(&self) -> bool {
        self.preview.is_some() && !self.owned.is_active()
    }
    /// Why Build is disabled while the workspace is prepared, shown after
    /// the label as Start program shows its reason (#259).
    pub fn build_disabled_reason(&self) -> Option<&'static str> {
        (self.preparing && !self.owned.is_active()).then_some(PREPARING_WORKSPACE)
    }
    /// Start program needs a successful build, a selected program, free
    /// controls and an arguments text without an error (#89).
    pub fn can_start(&self) -> bool {
        self.build_ready
            && self.entrypoint.is_some()
            && !self.is_busy()
            && self.arguments.error.is_none()
    }
    /// The name the arguments field is labelled with: the entry point name,
    /// or the file name of a program chosen with the picker (#89).
    pub fn program_name(&self) -> Option<String> {
        if let Some(selected) = &self.selected_entry_point {
            return Some(selected.name.clone());
        }
        let path = self.entrypoint.as_deref()?;
        std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
    /// The identity of the selected program for the settings store (#91):
    /// the selected entry point by package and name, or the program path
    /// relative to the open workspace root. A program without a workspace,
    /// or outside its root, has no identity, so nothing is remembered for it.
    pub fn program_identity(&self) -> Option<ProgramIdentity> {
        if let Some(selected) = &self.selected_entry_point {
            return Some(ProgramIdentity::EntryPoint {
                package: selected.package.clone(),
                name: selected.name.clone(),
            });
        }
        let root = self.workspace.as_ref()?["root"].as_str()?;
        let relative = std::path::Path::new(self.entrypoint.as_deref()?)
            .strip_prefix(root)
            .ok()?;
        Some(ProgramIdentity::File {
            relative_path: relative.to_string_lossy().into_owned(),
        })
    }
    pub fn can_start_simulation(&self) -> bool {
        self.historical.is_none() && self.simulation_unstarted()
    }
    /// Start program beside an open simulation needs an observed world,
    /// running or paused, no owned run and the coordinator's programs stopped
    /// (spec #181 story 21): after Stop owned run the recording goes on and
    /// the next program joins it, no Reset between.
    pub fn can_start_beside_simulation(&self) -> bool {
        !self.owned.is_active() && self.start_beside_refusal().is_none()
    }
    /// Why the coordinator's conditions refuse Start program beside the
    /// open simulation, the owned run aside: the toolbar and the refusal
    /// name it, not "An owned operation is already active" (#259).
    pub fn start_beside_refusal(&self) -> Option<&'static str> {
        if self.historical.is_some() {
            return Some(PAST_RUN_SHOWN);
        }
        match self.world {
            World::Running | World::Paused => {}
            World::Pending(_) => return Some(WORLD_OPERATION_PENDING),
            _ => return Some(WORLD_NOT_READY),
        }
        (!self
            .scene
            .as_ref()
            .is_some_and(|scene| scene["programs_stopped"] == true))
        .then_some(PROGRAM_STILL_STOPPING)
    }
    /// The simulation is open, paused, and no program or recording has started.
    fn simulation_unstarted(&self) -> bool {
        self.world == World::Paused
            && !self.owned.is_active()
            && self.scene.as_ref().is_some_and(|scene| {
                scene["world"]["state"] == "paused"
                    && scene["programs_stopped"] == true
                    && scene["recording"]["active"] == false
            })
    }
    /// Program output of the live owned run (#153), one line per line.
    pub fn append_program(&mut self, source: OutputSource, text: &str) {
        let program = self.program_name().unwrap_or_else(|| "program".into());
        for (node, severity, line) in program_lines(source, &program, text) {
            self.push_line(source, node, severity, line);
        }
    }
    /// A `/rosout` message from the observer (#154), stamped on arrival
    /// like every other line. FATAL reads as an error and DEBUG as info.
    pub fn append_rosout(&mut self, log: &rosm_runtime::protocol::RosLog) {
        if log.dropped > 0 {
            self.append_workbench(
                "observer",
                Severity::Warn,
                format!(
                    "{} /rosout messages skipped, more than 100 a second",
                    log.dropped
                ),
            );
        }
        let severity = match log.severity.as_str() {
            "WARN" => Severity::Warn,
            "ERROR" | "FATAL" => Severity::Error,
            _ => Severity::Info,
        };
        self.push_line(
            OutputSource::Rosout,
            log.node.clone(),
            severity,
            log.text.clone(),
        );
    }
    /// ROSM-2's own lines (#153): `component` names the part that wrote
    /// them, such as `build`, `run` or `observer`.
    pub fn append_workbench(
        &mut self,
        component: &str,
        severity: Severity,
        value: impl Into<String>,
    ) {
        for line in value.into().lines() {
            self.push_line(
                OutputSource::Workbench,
                component.to_owned(),
                severity,
                line.to_owned(),
            );
        }
    }
    /// The simulator backend's stderr (#155), verbatim, kept under the
    /// simulation's run: the owned run may be absent. Gazebo's `[Err]` and
    /// `[Wrn]` prefixes set the severity; every other line is `INFO`.
    pub fn append_simulation(&mut self, run: &str, generation: Option<u64>, text: &str) {
        self.append_simulation_from(run, generation, "backend", text);
    }
    /// A Simulation line from a named process of the simulation run: the
    /// backend, or a helper's log under its label (#201), whose ROS level
    /// prefixes `[ERROR]` and `[WARN]` set the severity like Gazebo's.
    pub fn append_simulation_from(
        &mut self,
        run: &str,
        generation: Option<u64>,
        node: &str,
        text: &str,
    ) {
        for line in text.lines() {
            let severity = if line.starts_with("[Err]") || line.starts_with("[ERROR]") {
                Severity::Error
            } else if line.starts_with("[Wrn]") || line.starts_with("[WARN]") {
                Severity::Warn
            } else {
                Severity::Info
            };
            self.push_line(
                OutputSource::Simulation,
                node.to_owned(),
                severity,
                line.to_owned(),
            );
            if let Some(last) = self.log.back_mut() {
                last.run = Some(run.to_owned());
                last.generation = generation;
            }
        }
    }
    fn push_line(&mut self, source: OutputSource, node: String, severity: Severity, text: String) {
        let stamp = match self.clock() {
            Some((sim, _)) => sim,
            None => format!(
                "wall {}",
                crate::views::wall_time(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos() as u64)
                )
            ),
        };
        if self.log.len() == JOURNAL_CAPACITY {
            self.log.pop_front();
            self.log_dropped += 1;
        }
        self.log.push_back(LogLine {
            run: self.live_run.as_ref().map(|run| run.id.clone()),
            generation: self.live_run.as_ref().map(|run| run.generation),
            stamp,
            source,
            node,
            severity,
            text,
        });
    }
    /// The lines of one tab whose severity word, node or text contains the
    /// filter, ignoring case (#153): the selected earlier run's, or this
    /// session's.
    pub fn journal(&self, tab: crate::layout::OutputTab, filter: &str) -> Vec<&LogLine> {
        let filter = filter.trim().to_lowercase();
        let lines: Box<dyn Iterator<Item = &LogLine>> = match self.journal_run {
            Some(_) => Box::new(self.historical_journal.iter()),
            None => Box::new(self.log.iter()),
        };
        lines
            .filter(|line| line.source.tab() == tab)
            .filter(|line| {
                filter.is_empty()
                    || [line.severity.word(), &line.node, &line.text]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&filter))
            })
            .collect()
    }
    /// The run selector's choices (#153): this session's journal, named by
    /// the live run, then each earlier owned run, newest first, labelled
    /// historical.
    pub fn journal_runs(&self) -> Vec<(Option<String>, String)> {
        let current = match &self.live_run {
            Some(run) => format!(
                "Run {}, generation {}, current",
                self.owned_run_number(),
                run.generation
            ),
            None => "No owned run active".to_owned(),
        };
        std::iter::once((None, current))
            .chain(
                self.earlier_runs()
                    .map(|row| (Some(row.id.clone()), historical_run_label(row))),
            )
            .collect()
    }
    /// The label of the selected choice.
    pub fn journal_selector(&self) -> String {
        self.journal_runs()
            .into_iter()
            .find(|(id, _)| *id == self.journal_run)
            .map(|(_, label)| label)
            .unwrap_or_default()
    }
    /// The muted note beside the selector: `runs 1 and 2 historical`.
    pub fn journal_note(&self) -> Option<String> {
        let mut numbers: Vec<String> = self.earlier_runs().map(|row| row.run).collect();
        numbers.reverse();
        match numbers.as_slice() {
            [] => None,
            [one] => Some(format!("run {one} historical")),
            [first, second] => Some(format!("runs {first} and {second} historical")),
            [first, .., last] => Some(format!("runs {first} to {last} historical")),
        }
    }
    fn earlier_runs(&self) -> impl Iterator<Item = crate::views::RunRow> {
        self.run_rows()
            .into_iter()
            .filter(|row| !row.current && row.run.parse::<usize>().is_ok())
    }
    /// Show an earlier run's journal, read back from its record's stdout and
    /// stderr, or this session's with `None` (#153). The record holds no
    /// times, so its lines have no stamp.
    pub fn show_journal(&mut self, run: Option<String>, stdout: &str, stderr: &str) {
        let row = run
            .as_ref()
            .and_then(|id| self.earlier_runs().find(|row| row.id == *id));
        self.historical_journal = match &row {
            Some(row) => [
                (OutputSource::Stdout, stdout),
                (OutputSource::Stderr, stderr),
            ]
            .into_iter()
            .flat_map(|(source, text)| {
                program_lines(source, &row.program, text).map(move |(node, severity, text)| {
                    LogLine {
                        run: Some(row.id.clone()),
                        generation: row.generation,
                        stamp: String::new(),
                        source,
                        node,
                        severity,
                        text,
                    }
                })
            })
            .collect(),
            None => Vec::new(),
        };
        self.journal_run = row.map(|row| row.id);
    }
    /// The simulation phrase of the launch bar (#146, spec #142 story 36):
    /// one phrase and one tone per world state, read from the last observed
    /// world. Requested is never shown as done.
    pub fn simulation_phrase(&self) -> StatusNode {
        let world = self.scene.as_ref().map(|scene| &scene["world"]);
        let seconds = |field: &str| {
            world
                .and_then(|world| world[field].as_u64())
                .map(|ns| format!("{:.3} s", ns as f64 / 1e9))
        };
        let generation = self
            .scene
            .as_ref()
            .and_then(|scene| scene["identity"]["run"]["generation"].as_u64());
        let (label, tone) = match &self.world {
            World::NotConfigured => ("none".to_owned(), Tone::Muted),
            World::Loading => (rosm_runtime::warmup::LABEL.to_owned(), Tone::Muted),
            World::Starting => (
                format!(
                    "opening {}",
                    self.simulation_configuration()
                        .unwrap_or_else(|| "simulation".into())
                ),
                Tone::Muted,
            ),
            // shortcut: no producer reports a real-time factor yet, so the
            // phrase leaves out `×<factor> real time` until one does.
            World::Running => ("running".to_owned(), Tone::Plain),
            World::Pending(WorldOperation::Reset) => (
                match generation {
                    Some(g) => format!("resetting, generation {g} → {}", g + 1),
                    None => "resetting, requested".to_owned(),
                },
                Tone::Amber,
            ),
            World::Pending(operation) => (
                format!(
                    "{}, requested",
                    match operation {
                        WorldOperation::Pause => "pausing",
                        WorldOperation::Resume => "resuming",
                        _ => "starting",
                    }
                ),
                Tone::Amber,
            ),
            // A generation advances only through a reset, so a later
            // generation at time zero is a completed reset. The clock chip
            // shows the time and the Scene's chip the generation, so the
            // phrase fits at 1280 px (#350).
            World::Paused => (
                match (seconds("simulation_ns"), generation) {
                    (Some(time), Some(g)) if g > 1 && time == "0.000 s" => {
                        "reset, paused".to_owned()
                    }
                    (Some(time), _) => format!("paused at {time}, observed"),
                    (None, _) => "paused, observed".to_owned(),
                },
                Tone::Amber,
            ),
            World::Invalidated => (
                "invalidated, waiting for the next generation".to_owned(),
                Tone::Amber,
            ),
            World::Stopped => ("stopped".to_owned(), Tone::Muted),
            World::Failed { operation, .. } => (
                format!("{} failed, original diagnostic kept", operation.name()),
                Tone::Coral,
            ),
        };
        StatusNode {
            id: "world-status",
            label,
            tone,
        }
    }
    /// The file stem of the open simulation configuration, from the newest
    /// simulation record.
    pub fn simulation_configuration(&self) -> Option<String> {
        let record = self
            .runs
            .iter()
            .find(|record| record["kind"] == "simulation")?;
        rosm_runtime::simulation_v3::stem(std::path::Path::new(record["configuration"].as_str()?))
    }
    /// A simulation is open from its configuration until the coordinator
    /// stops (#146). The Start control, the clock and the Simulation group
    /// read this one predicate.
    pub fn simulation_open(&self) -> bool {
        self.world_live()
    }
    /// The sim and wall clock pair (#146): absent, not zero, when no
    /// simulation is open. Both values come from one world observation; the
    /// sim value then follows the observer's /clock while the world runs
    /// (`observe_clock`, #222).
    pub fn clock(&self) -> Option<(String, String)> {
        if !self.simulation_open() {
            return None;
        }
        let world = &self.scene.as_ref()?["world"];
        let seconds = |field: &str| {
            world[field]
                .as_u64()
                .map(|ns| format!("{:.3} s", ns as f64 / 1e9))
        };
        Some((
            seconds("simulation_ns")?,
            seconds("last_clock_observed_ns")?,
        ))
    }
    /// The observer's /clock stamp advances the launch bar's simulation time
    /// while the world runs (#222); a paused world keeps the completion's
    /// value. The wall value advances by the observer's own clock
    /// (`observed_ns`) from the first stamp after the last completion (#269).
    pub fn observe_clock(&mut self, simulation_ns: u64, observed_ns: u64) {
        if self.world != World::Running {
            return;
        }
        if let Some(scene) = &mut self.scene {
            let world = &mut scene["world"];
            world["simulation_ns"] = simulation_ns.into();
            // A completion replaces the whole scene, so the anchor goes with it.
            match (
                world["wall_anchor"][0].as_u64(),
                world["wall_anchor"][1].as_u64(),
            ) {
                // An earlier stamp is a restarted observer's clock: anchor
                // again from the last wall value shown.
                (Some(wall), Some(at)) if observed_ns >= at => {
                    world["last_clock_observed_ns"] =
                        (wall + observed_ns.saturating_sub(at)).into();
                }
                _ => {
                    if let Some(wall) = world["last_clock_observed_ns"].as_u64() {
                        world["wall_anchor"] = serde_json::json!([wall, observed_ns]);
                    }
                }
            }
        }
    }
    /// The one Start control (#142 comment on story 29, #192): with a
    /// simulation open it starts the selected built program beside it under
    /// the coordinator's conditions, or stays the disabled world start while
    /// no entry point is selected; with none it starts the program under the
    /// build conditions.
    pub fn start_program(&self) -> (StartOperation, bool) {
        if !self.simulation_open() {
            return (StartOperation::Program, self.can_start());
        }
        if self.entrypoint.is_none() {
            return (StartOperation::World, false);
        }
        (
            StartOperation::Program,
            self.start_disabled_reason().is_none()
                && self.can_start_beside_simulation()
                && self.build_ready
                && self.arguments.error.is_none(),
        )
    }
    /// The selected program changes (#91): the text of the program being
    /// left goes with it, and the use_sim_time fill is decided for the new
    /// one (#194); the window sends the new program's remembered text next.
    pub(crate) fn select_program(&mut self, program: String) {
        if self
            .entrypoint
            .as_ref()
            .is_some_and(|previous| *previous != program)
        {
            self.arguments = ProgramArguments::from_text("");
        }
        self.entrypoint = Some(program);
        self.prefill_sim_time();
    }
    /// Fill the empty arguments field with `USE_SIM_TIME_ARGUMENTS` once per
    /// selection while a simulation is open and the selected entry point is a
    /// script or a console script, not a launch file (#194). True when the
    /// field was filled. The decision is taken once per selection, on
    /// selection or on open, whichever is later: a field with text then is
    /// left alone, and a field cleared since is not filled (#89).
    pub fn prefill_sim_time(&mut self) -> bool {
        let Some(program) = &self.entrypoint else {
            return false;
        };
        if !self.simulation_open()
            || rosm_workspace::is_launch_file(std::path::Path::new(program))
            || self.sim_time_filled_for.as_deref() == Some(program)
        {
            return false;
        }
        self.sim_time_filled_for = Some(program.clone());
        if !self.arguments.text.is_empty() {
            return false;
        }
        self.arguments = ProgramArguments::from_text(USE_SIM_TIME_ARGUMENTS);
        true
    }
    /// Why Start program is disabled (#192), shown after the label as the
    /// Install packages button shows its reason: the program beside an open
    /// simulation, then the build, in the build status's words (#249).
    pub fn start_disabled_reason(&self) -> Option<&'static str> {
        if self.simulation_open() {
            match &self.entrypoint {
                None => return Some(SELECT_A_PROGRAM_IN_PACKAGES),
                Some(program) if rosm_workspace::is_launch_file(std::path::Path::new(program)) => {
                    return Some(LAUNCH_FILE_BESIDE_SIMULATION);
                }
                Some(_) => {}
            }
            // While a run is live, Stop owned run and the run status say why.
            if !self.owned.is_active()
                && let Some(reason) = self.start_beside_refusal()
            {
                return Some(reason);
            }
        }
        if self.build_ready {
            return None;
        }
        if self.build_loaded {
            return Some(PREPARING_NEXT_RUN);
        }
        // A build from before this window opened is not loaded: the label
        // says when it was built, the reason says to build again (#260).
        Some(match self.build_status(0).label.as_str() {
            "building" => "building",
            "build failed" => "build failed",
            label if label.starts_with("built ") => BUILD_AGAIN_IN_THIS_WINDOW,
            _ => "not built yet",
        })
    }
    /// The build status phrase of the Program group (#146): `built <n> s
    /// ago`, `not built yet` in amber or `build failed` in coral, read from
    /// the newest build record. `now_unix_ns` is the wall time of the frame.
    pub fn build_status(&self, now_unix_ns: u64) -> StatusNode {
        let last = self.runs.iter().find(|record| record["kind"] == "build");
        let (label, tone) = match (&self.owned, last) {
            (OwnedRun::Building, _) => ("building".to_owned(), Tone::Amber),
            (OwnedRun::Installing, _) => ("installing packages".to_owned(), Tone::Amber),
            // The record, not the loaded build, so a restart keeps it (F8, #153).
            (_, Some(record)) if record["status"] == "exited 0" => {
                let at = record["finished_at_unix_ns"]
                    .as_u64()
                    .or_else(|| record["started_at_unix_ns"].as_u64())
                    .unwrap_or(now_unix_ns);
                (
                    format!(
                        "built {} s ago",
                        now_unix_ns.saturating_sub(at) / 1_000_000_000
                    ),
                    Tone::Muted,
                )
            }
            (_, Some(record))
                if record["status"].as_str().is_some_and(|status| {
                    status != "exited 0"
                        && (status.starts_with("exited") || status.starts_with("ended"))
                }) =>
            {
                ("build failed".to_owned(), Tone::Coral)
            }
            _ => ("not built yet".to_owned(), Tone::Amber),
        };
        StatusNode {
            id: "build-status",
            label,
            tone,
        }
    }
}

/// The operation the one Start control sends (#146).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartOperation {
    /// The coordinator's world start: recording and the world's resume. The
    /// window sends it after the owned program starts beside the simulation
    /// (#192); alone it is the disabled control with no entry point selected.
    World,
    /// The owned program start after a successful build.
    Program,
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
    /// Drive the console session table in place, with the same quiet-poll
    /// rule as the owned-run table (#100).
    pub(crate) fn apply_console(&mut self, input: ConsoleInput) -> Result<(), &'static str> {
        match self.value.console.clone().apply(input) {
            Ok(next) => {
                if self.value.console != next {
                    std::ops::DerefMut::deref_mut(self).console = next;
                }
                Ok(())
            }
            Err(reason) => {
                std::ops::DerefMut::deref_mut(self).diagnostic = Some(reason.into());
                Err(reason)
            }
        }
    }
    /// Drive the parameter table in place. A rejection becomes the diagnostic
    /// and the error. A refused parse changes a row and is still an error.
    pub(crate) fn apply_parameters(&mut self, input: ParameterInput) -> Result<(), String> {
        let mut next = self.value.parameters.clone();
        let result = next.apply(input);
        if self.value.parameters != next {
            std::ops::DerefMut::deref_mut(self).parameters = next;
        }
        if let Err(reason) = &result {
            std::ops::DerefMut::deref_mut(self).diagnostic = Some(reason.clone());
        }
        result
    }
    /// Drive the lifecycle table in place. A rejection becomes the diagnostic
    /// and the error. The follow-up operation is returned for the backend to
    /// send.
    pub(crate) fn apply_lifecycle(
        &mut self,
        input: LifecycleInput,
    ) -> Result<Option<LifecycleOperation>, String> {
        let mut next = self.value.lifecycle.clone();
        let result = next.apply(input);
        if self.value.lifecycle != next {
            std::ops::DerefMut::deref_mut(self).lifecycle = next;
        }
        if let Err(reason) = &result {
            std::ops::DerefMut::deref_mut(self).diagnostic = Some(reason.clone());
        }
        result
    }
    /// Drive the world table in place and return the settled state.
    pub(crate) fn apply_world(&mut self, input: WorldInput) -> World {
        if input == WorldInput::Configured && self.value.open_failure.is_some() {
            std::ops::DerefMut::deref_mut(self).open_failure = None;
        }
        let next = self.value.world.clone().apply(input);
        if self.value.world != next {
            std::ops::DerefMut::deref_mut(self).world = next.clone();
        }
        // The use_sim_time fill is decided again for the next simulation (#194).
        if next == World::Stopped && self.value.sim_time_filled_for.is_some() {
            std::ops::DerefMut::deref_mut(self).sim_time_filled_for = None;
        }
        next
    }
}

/// What the Scene view shows (#152): the empty state when no simulation is
/// open, or the HUD over the visualization worker's frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneView {
    Empty {
        message: &'static str,
        action: &'static str,
    },
    Live(SceneHud),
}

/// The HUD over the scene frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneHud {
    /// The simulation configuration, the robot model and the selected frame.
    pub configuration: String,
    pub model: Option<String>,
    pub frame: Option<String>,
    pub generation: Option<u64>,
    /// The frame chip, `25/26 fps`, amber below 90 % (#352).
    pub frames: StatusNode,
    /// The full sentence the chip's tooltip and VoiceOver value read.
    pub status: String,
    /// What the worker shows approximately or not at all (#183), the list
    /// the `N not rendered` chip shows in the inspector.
    pub not_rendered: Vec<String>,
}

impl WorkbenchState {
    /// The Scene view model. `selected` is the entity the window selected.
    pub fn scene_view(&self, selected: Option<u64>) -> SceneView {
        if matches!(
            self.world,
            World::NotConfigured
                | World::Stopped
                | World::Failed {
                    operation: WorldOperation::Start,
                    ..
                }
        ) {
            return SceneView::Empty {
                message: NO_SIMULATION_OPEN,
                action: "Open simulation…",
            };
        }
        let entities = self
            .entities
            .as_ref()
            .and_then(|e| e["entities"].as_array())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let find = |id: u64| entities.iter().find(|e| e["id"].as_u64() == Some(id));
        let name = |e: &Value| e["name"].as_str().map(str::to_owned);
        // The model is the selected entity's top-level ancestor.
        let mut root = selected.and_then(find);
        while let Some(parent) = root
            .and_then(|e| e["parent"].as_u64())
            .filter(|p| *p != 0)
            .and_then(find)
        {
            root = Some(parent);
        }
        let frame = selected
            .and_then(find)
            .filter(|e| Some(*e) != root)
            .and_then(name);
        SceneView::Live(SceneHud {
            configuration: self
                .scene
                .as_ref()
                .and_then(|s| s["scene_connection"]["world"].as_str())
                .unwrap_or_default()
                .to_owned(),
            model: root.and_then(name),
            frame,
            generation: self
                .scene_identity
                .as_ref()
                .and_then(|i| i.run.as_ref())
                .map(|r| r.generation),
            frames: self.frame_chip(),
            status: self.frame_status(),
            not_rendered: self
                .entities
                .as_ref()
                .and_then(|e| e["diagnostics"].as_array())
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// Frames the window presented, of those the worker produced, in the
    /// second that ends at the newest frame's capture time. The worker
    /// numbers every frame it renders, so the sequence gap counts them.
    fn frame_counts(&self) -> (u64, u64) {
        match self.frame_window.back() {
            Some(&(newest, sequence)) => {
                let inside = |at: &u64| newest.saturating_sub(*at) < SECOND_NS;
                let mut window = self.frame_window.iter().filter(|(at, _)| inside(at));
                let first = window.next().map_or(sequence, |(_, s)| *s);
                let presented = 1 + window.count() as u64;
                // The newest frame before the window, or the one before the first.
                let base = self
                    .frame_window
                    .iter()
                    .rev()
                    .find(|(at, _)| !inside(at))
                    .map_or(first - 1, |(_, s)| *s);
                (presented, sequence - base)
            }
            None => (0, 0),
        }
    }
    fn frame_status(&self) -> String {
        let (presented, produced) = self.frame_counts();
        format!(
            "Frames from the visualization worker; presented {presented} of {produced} this second"
        )
    }
    /// `presented/produced fps`, amber when fewer than 90 % of the produced
    /// frames reached the window (#352).
    fn frame_chip(&self) -> StatusNode {
        let (presented, produced) = self.frame_counts();
        StatusNode {
            id: "scene-frames",
            label: format!("{presented}/{produced} fps"),
            tone: if presented * 10 < produced * 9 {
                Tone::Amber
            } else {
                Tone::Plain
            },
        }
    }
}

/// The pitch limits of the scene camera above the ground, in degrees (#352).
pub const CAMERA_PITCH: (f64, f64) = (5., 89.);
/// Degrees of orbit for one pixel of drag or one arrow-key step unit.
const ORBIT_DEGREES_PER_PIXEL: f64 = 0.5;

/// The scene camera's direction (#352): yaw about the world Z axis and pitch
/// down from the horizon, in radians, as the scene worker's `look` takes
/// them. The scene thread turns each orbit step into an absolute `look`, so
/// the window draws its axis gizmo from the direction it sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
}

impl Default for Camera {
    /// The worker's reset camera.
    fn default() -> Self {
        Self {
            yaw: 0.927,
            pitch: 0.42,
        }
    }
}

/// A world axis of the gizmo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];
    pub fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

impl Camera {
    /// This direction with the pitch kept between the limits.
    pub fn clamped(self) -> Self {
        let (low, high) = CAMERA_PITCH;
        Self {
            yaw: self.yaw,
            pitch: self.pitch.clamp(low.to_radians(), high.to_radians()),
        }
    }
    /// The direction after a drag of `x`, `y` pixels: right turns the view
    /// left around the target, down raises the camera.
    pub fn orbit(self, x: f64, y: f64) -> Self {
        Self {
            yaw: self.yaw - (x * ORBIT_DEGREES_PER_PIXEL).to_radians(),
            pitch: self.pitch + (y * ORBIT_DEGREES_PER_PIXEL).to_radians(),
        }
        .clamped()
    }
    /// Look along the axis from its positive side: X and Y from just above
    /// the ground, Z straight down as Top-down does.
    pub fn snap(self, axis: Axis) -> Self {
        let yaw = match axis {
            Axis::X => std::f64::consts::PI,
            Axis::Y => -std::f64::consts::FRAC_PI_2,
            Axis::Z => return self.top_down(),
        };
        Self { yaw, pitch: 0. }.clamped()
    }
    /// Straight down at the highest pitch, keeping the yaw.
    pub fn top_down(self) -> Self {
        Self {
            yaw: self.yaw,
            pitch: std::f64::consts::FRAC_PI_2,
        }
        .clamped()
    }
    /// Looking straight down, as Top-down leaves it, until an orbit lowers
    /// the pitch (#350).
    pub fn is_top_down(self) -> bool {
        self.pitch >= self.top_down().pitch - 1e-9
    }
    /// Top-down as a toggle (#350): on, it goes back to the reset camera's
    /// pitch and keeps the yaw, so the user can leave Top-down with a click.
    pub fn toggle_top_down(self) -> Self {
        if self.is_top_down() {
            Self {
                yaw: self.yaw,
                pitch: Self::default().pitch,
            }
        } else {
            self.top_down()
        }
    }
    /// The command that turns the scene worker's camera to this direction.
    pub fn look(self) -> rosm_scene::CameraCommand {
        rosm_scene::CameraCommand::Look {
            yaw: self.yaw,
            pitch: self.pitch,
        }
    }
    /// Each world axis as the gizmo draws it: the screen offset of its unit
    /// end from the centre, x to the right and y down.
    pub fn axes(self) -> [(f64, f64); 3] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let right = [sy, -cy, 0.];
        let up = [cy * sp, sy * sp, cp];
        [0, 1, 2].map(|i| (right[i], -up[i]))
    }
}

/// What a drag in the viewport sends (#352): the middle button and Shift
/// always pan, the left button does what the selected mode does.
pub fn drag_command(
    mode: CameraAction,
    middle: bool,
    shift: bool,
    x: f64,
    y: f64,
) -> rosm_scene::CameraCommand {
    use rosm_scene::CameraCommand;
    if middle || shift || mode == CameraAction::Pan {
        CameraCommand::Pan { x, y }
    } else {
        CameraCommand::Orbit { x, y }
    }
}

/// The tooltip and VoiceOver value of the Scene's `generation N` (#355),
/// from the glossary's run generation.
pub const GENERATION_TOOLTIP: &str =
    "A period of the run with one world and time. Reset world starts the next generation.";

/// The Scene view's camera toolbar (#152, #352). Orbit and Pan are the
/// left button's drag modes, one always selected; the others are each one
/// scene worker command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraAction {
    Orbit,
    Pan,
    TopDown,
    Follow,
    SelectRobot,
    ResetCamera,
}

impl CameraAction {
    pub const ALL: [Self; 6] = [
        Self::Orbit,
        Self::Pan,
        Self::TopDown,
        Self::Follow,
        Self::SelectRobot,
        Self::ResetCamera,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Orbit => "Orbit",
            Self::Pan => "Pan",
            Self::TopDown => "Top-down",
            Self::Follow => "Follow",
            Self::SelectRobot => "Select robot",
            Self::ResetCamera => "Reset camera",
        }
    }
    /// Orbit and Pan select a drag mode and send nothing.
    pub fn is_mode(self) -> bool {
        matches!(self, Self::Orbit | Self::Pan)
    }
}

impl WorkbenchState {
    /// The entity the scene worker's camera follows (#248).
    // shortcut: read from the once-a-second scene poll, so the label lags a click by up to 1 s; send the state with the frame if that shows.
    pub fn following(&self) -> Option<u64> {
        self.entities.as_ref()?["following"].as_u64()
    }
    /// The first model the simulation configuration spawns (#260), else the
    /// first model with two or more links under it: a robot has a body and
    /// wheels or joints; a ground plane has one link.
    fn robot(&self) -> Option<u64> {
        let entities = self.entities.as_ref()?["entities"].as_array()?;
        let model = |e: &&Value| e["kind"] == "model";
        if let Some(spawned) = entities.iter().filter(model).find(|e| {
            self.robot_models
                .iter()
                .any(|name| e["name"].as_str() == Some(name))
        }) {
            return spawned["id"].as_u64();
        }
        let parents: BTreeMap<u64, u64> = entities
            .iter()
            .filter_map(|e| Some((e["id"].as_u64()?, e["parent"].as_u64()?)))
            .collect();
        // Each link counts once for every model above it.
        let mut links = BTreeMap::<u64, usize>::new();
        for link in entities.iter().filter(|e| e["kind"] == "link") {
            let ancestors =
                std::iter::successors(link["parent"].as_u64(), |id| parents.get(id).copied());
            for id in ancestors.take(entities.len()) {
                *links.entry(id).or_default() += 1;
            }
        }
        entities
            .iter()
            .filter(model)
            .filter_map(|e| e["id"].as_u64())
            .find(|model| links.get(model).is_some_and(|&n| n >= 2))
    }
    /// Why Select robot is unavailable: nothing is selected and no robot is
    /// found (#260). Its tooltip and VoiceOver value (#355).
    pub fn camera_unavailable(
        &self,
        action: CameraAction,
        selected: Option<u64>,
    ) -> Option<&'static str> {
        (action == CameraAction::SelectRobot && selected.is_none() && self.robot().is_none())
            .then_some("No robot selected")
    }
    /// The label an action shows: Follow reads `Stop following` while on.
    pub fn camera_label(&self, action: CameraAction) -> &'static str {
        match action {
            CameraAction::Follow if self.following().is_some() => "Stop following",
            CameraAction::TopDown if self.camera.is_top_down() => "Exit top-down",
            action => action.label(),
        }
    }
    /// The command an action sends; a drag mode sends none. Top-down
    /// looks straight down. Select robot focuses, and Follow
    /// follows, the selected entity, or else the first model with two or
    /// more links, a robot rather than a ground plane or a circuit (#260);
    /// with neither it sends nothing. Follow while on stops following.
    pub fn camera_command(
        &self,
        action: CameraAction,
        selected: Option<u64>,
    ) -> Option<rosm_scene::CameraCommand> {
        use rosm_scene::CameraCommand;
        let target = || selected.or_else(|| self.robot());
        Some(match action {
            CameraAction::SelectRobot => CameraCommand::Focus { entity: target()? },
            CameraAction::Follow if self.following().is_some() => {
                CameraCommand::Follow { entity: None }
            }
            CameraAction::Follow => CameraCommand::Follow {
                entity: Some(target()?),
            },
            CameraAction::Orbit | CameraAction::Pan => return None,
            CameraAction::TopDown => self.camera.toggle_top_down().look(),
            CameraAction::ResetCamera => CameraCommand::ResetCamera,
        })
    }
}

const SECOND_NS: u64 = 1_000_000_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_down_holds_until_an_orbit_lowers_the_pitch() {
        let camera = Camera::default();
        assert!(!camera.is_top_down());
        let top = camera.top_down();
        assert!(top.is_top_down());
        assert!(
            top.orbit(40., 0.).is_top_down(),
            "a turn keeps looking down"
        );
        assert!(!top.orbit(0., -20.).is_top_down());
        assert!(camera.toggle_top_down().is_top_down());
        let back = top.toggle_top_down();
        assert!(!back.is_top_down(), "a second click leaves Top-down");
        assert_eq!(back.yaw, top.yaw);
    }

    /// Stop and reopen with the same program selected fills the empty field
    /// again: the fill is decided once per open simulation (audit 6).
    #[test]
    fn a_stopped_simulation_forgets_which_program_was_filled() {
        let mut state = PublishedState {
            value: WorkbenchState {
                world: World::Paused,
                entrypoint: Some("/ws/src/demo/demo.py".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(state.prefill_sim_time());
        state.arguments = ProgramArguments::from_text("");
        assert!(!state.prefill_sim_time(), "filled once per open simulation");
        state.apply_world(WorldInput::Stopped);
        state.apply_world(WorldInput::Configured);
        assert!(state.prefill_sim_time(), "filled again after reopen");
        assert_eq!(state.arguments.text, USE_SIM_TIME_ARGUMENTS);
    }
}
