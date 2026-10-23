//! The rows of the Packages, Graph, Runs and Recordings views (#151), built
//! from the workbench state so the tests and the window read one source.
use crate::state::{EXTERNAL_OWNERSHIP, OBSERVER_NODE_PREFIX, SelectedNode, WorkbenchState};
use serde_json::Value;

/// The storage note at the right of the Runs heading.
pub const RUNS_NOTE: &str = "kept under .rosm/runs, no automatic pruning yet";
/// The paragraph under the Runs table.
pub const RUNS_PARAGRAPH: &str = "Reset world advances the generation. Runs from earlier generations are labelled historical; their logs stay, their live samples do not.";
/// The Output cell of the live run.
pub const RUN_OUTPUT_HERE: &str = "in the Run output panel";

/// One row of the Runs table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRow {
    /// The record id, for `Open` and Delete.
    pub id: String,
    /// The run number of an owned program or launch run, else the record kind.
    pub run: String,
    pub generation: Option<u64>,
    pub program: String,
    /// Local wall time `HH:MM:SS`, or empty when the record has no start.
    pub started: String,
    /// #136's words, then `, historical` for an earlier generation.
    pub result: String,
    /// The live owned run: raised, its output in the Run output panel.
    pub current: bool,
    pub historical: bool,
}

/// The legend under the Graph view's node boxes.
pub const GRAPH_LEGEND: &str =
    "Solid border: owned. Dashed border: external. Select a name to inspect it.";
/// The paragraph under the Graph view's table while no simulation is open
/// (artboard `V2NoSimulation`, #159).
pub const GRAPH_NO_SIMULATION: &str = "Without a simulation there is no simulation time, so nothing here is measured against it. Rates in this state are wall-clock and say so. The Scene view says \"No simulation open\" and offers Open simulation.";
/// The box shown while no discovered node is owned.
pub const NO_OWNED_NODE: [&str; 2] = [
    "No owned node",
    "Build, then Start program. It will appear here with a solid border.",
];

/// One row of the Graph view's Name, Kind, Ownership, Observation table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    pub name: String,
    /// `topic`, `service` or `lifecycle service`.
    pub kind: &'static str,
    pub ownership: String,
    pub observation: String,
    /// The topic as the observer reported it, for selection; `None` for a
    /// service.
    pub topic: Option<Value>,
}

/// One node box of the Graph view: solid border when owned, dashed when not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeBox {
    pub name: String,
    pub node: SelectedNode,
    pub owned: bool,
    pub summary: String,
}

/// The paragraph under the Packages table.
pub const PACKAGES_PARAGRAPH: &str = "A program is a console script or a Python file. Select program sets the one the launch bar starts. Build runs the workspace build system explicitly; Start program needs a successful build.";
/// The words after a launch file ROSM-2 does not run.
pub const DEFERRED_LAUNCH_FILE: &str = "deferred, not run by ROSM-2";

/// A program or launch file cell of the Packages table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageEntry {
    pub package: String,
    pub name: String,
    /// A launch file ROSM-2 does not run: listed, never selectable.
    pub deferred: bool,
    /// The sidebar's word (#163): `program` when selected or not a launch
    /// file, `deferred` when it cannot be selected, none for a launch file.
    pub role: &'static str,
    pub entry: rosm_workspace::EntryPoint,
}

/// One row of the Packages table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageRow {
    pub name: String,
    pub build_type: String,
    pub programs: Vec<PackageEntry>,
    pub launch_files: Vec<PackageEntry>,
    /// The last build: `ok, <n> s ago`, `failed`, `building` or `not built yet`.
    pub build: String,
    /// The readability notes, one line each (#165): `<entry>: <reason>` for
    /// an unselectable program, `<entry>: <note>`, `No entry points
    /// declared`, then the package notes.
    pub notes: Vec<String>,
}

/// The paragraph under the Recordings table.
pub const RECORDINGS_PARAGRAPH: &str = "Replay publishes the recorded topics into the live graph and is shown as an owned run of kind replay. Nothing is recorded unless you ask.";

/// One row of the Recordings table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordingRow {
    pub name: String,
    pub path: std::path::PathBuf,
    pub topics: String,
    /// `unknown` until a recording reports its simulation duration.
    pub duration: String,
    /// The record id, then `, historical` for an earlier generation.
    pub run: String,
}

fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn selected_node(endpoint: &Value, name_key: &str) -> SelectedNode {
    SelectedNode {
        name: endpoint[name_key].as_str().unwrap_or("").to_owned(),
        namespace: endpoint["namespace"].as_str().unwrap_or("/").to_owned(),
    }
}

fn endpoints<'a>(topic: &'a Value, key: &str) -> impl Iterator<Item = String> + 'a {
    topic[key.to_owned()]
        .as_array()
        .into_iter()
        .flatten()
        .map(|endpoint| selected_node(endpoint, "node").fully_qualified())
}

fn generation(record: &Value) -> Option<u64> {
    record["identity"]["run"]["generation"].as_u64()
}

fn is_owned_run(record: &Value) -> bool {
    matches!(
        record["kind"].as_str(),
        Some("run" | rosm_workspace::LAUNCH_KIND)
    )
}

fn file_stem(path: &Value) -> Option<String> {
    std::path::Path::new(path.as_str()?)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
}

/// Local wall time of a Unix nanosecond stamp as `HH:MM:SS`.
pub fn wall_time(unix_ns: u64) -> String {
    let seconds = (unix_ns / 1_000_000_000) as libc::time_t;
    // SAFETY: `localtime_r` writes only into the zeroed `tm` it is given.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut tm) }.is_null() {
        return String::new();
    }
    format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
}

impl WorkbenchState {
    /// The current generation: the open simulation's, else the newest one
    /// any record or the live run carries. `historical` is read from it,
    /// never from a record's age (spec #142 story 73).
    pub fn current_generation(&self) -> Option<u64> {
        self.scene
            .as_ref()
            .and_then(|scene| scene["identity"]["generation"].as_u64())
            .or_else(|| {
                self.runs
                    .iter()
                    .filter_map(generation)
                    .chain(self.live_run.as_ref().map(|run| run.generation))
                    .max()
            })
    }

    /// The Runs table, newest first like the records.
    pub fn run_rows(&self) -> Vec<RunRow> {
        let current = self.current_generation();
        let mut number = self.runs.iter().filter(|r| is_owned_run(r)).count();
        self.runs
            .iter()
            .map(|record| {
                let id = record["id"].as_str().unwrap_or("unknown").to_owned();
                let kind = record["kind"].as_str().unwrap_or("run");
                let run = if is_owned_run(record) {
                    number -= 1;
                    (number + 1).to_string()
                } else {
                    kind.to_owned()
                };
                let generation = generation(record);
                let historical = matches!((generation, current), (Some(g), Some(c)) if g < c);
                let live = self.live_run.as_ref().is_some_and(|run| run.id == id);
                let program = match kind {
                    "run" => file_stem(
                        &record["command"]["args"][rosm_workspace::PROGRAM_ARGUMENTS_START - 1],
                    ),
                    "simulation" => file_stem(&record["configuration"]),
                    _ => None,
                }
                .unwrap_or_else(|| kind.to_owned());
                let result = if live {
                    "running, current".to_owned()
                } else {
                    let status = crate::run_record::run_status(record);
                    if historical {
                        format!("{status}, historical")
                    } else {
                        status
                    }
                };
                RunRow {
                    id,
                    run,
                    generation,
                    program,
                    started: record["started_at_unix_ns"]
                        .as_u64()
                        .map(wall_time)
                        .unwrap_or_default(),
                    result,
                    current: live,
                    historical,
                }
            })
            .collect()
    }

    /// True when an owned run claims the node, by its full name. Graph
    /// presence alone never makes a node owned.
    fn owns(&self, node: &str) -> bool {
        self.node_ownership(node) != EXTERNAL_OWNERSHIP
    }

    /// The Graph heading's note: `domain <n>, discovered names and
    /// endpoints, live`.
    pub fn graph_note(&self) -> Option<String> {
        let domain = &self.observation_selection.as_ref()?["domain"];
        Some(format!(
            "domain {domain}, discovered names and endpoints, live"
        ))
    }

    /// The Graph table: every discovered topic, then every service, each
    /// observation built from discovery counts only.
    pub fn graph_rows(&self) -> Vec<GraphRow> {
        let Some(graph) = &self.graph else {
            return Vec::new();
        };
        let topics = graph["topics"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|topic| {
                let publishers: Vec<_> = endpoints(topic, "publishers").collect();
                let owned_subscribers = endpoints(topic, "subscribers")
                    .filter(|node| self.owns(node))
                    .count();
                let ownership = if publishers.is_empty() {
                    "none"
                } else if publishers.iter().any(|node| self.owns(node)) {
                    "owned publisher"
                } else {
                    "external publisher"
                };
                // The selected topic's measured rate joins `publishing` (#157).
                let word = self.topic_word(topic);
                let mut observation = if publishers.is_empty() {
                    "no publisher".to_owned()
                } else if word.contains(" Hz") {
                    format!("publishing at {word}")
                } else {
                    "publishing".to_owned()
                };
                if owned_subscribers > 0 {
                    observation += &format!(", {}", plural(owned_subscribers, "owned subscriber"));
                }
                GraphRow {
                    name: topic["name"].as_str().unwrap_or("unknown").to_owned(),
                    kind: "topic",
                    ownership: ownership.to_owned(),
                    observation,
                    topic: Some(topic.clone()),
                }
            });
        let services = graph["services"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|service| {
                !service["node"]
                    .as_str()
                    .is_some_and(|node| node.starts_with(OBSERVER_NODE_PREFIX))
            })
            .map(|service| {
                let lifecycle = service["types"][0]
                    .as_str()
                    .is_some_and(|kind| kind.starts_with("lifecycle_msgs/"));
                let owned = self.owns(&selected_node(service, "node").fully_qualified());
                GraphRow {
                    name: service["name"].as_str().unwrap_or("unknown").to_owned(),
                    kind: if lifecycle {
                        "lifecycle service"
                    } else {
                        "service"
                    },
                    ownership: if owned { "owned" } else { "external" }.to_owned(),
                    observation: "available, callable".to_owned(),
                    topic: None,
                }
            });
        topics.chain(services).collect()
    }

    /// The Graph view's node boxes, one per discovered node.
    pub fn node_boxes(&self) -> Vec<NodeBox> {
        let Some(graph) = &self.graph else {
            return Vec::new();
        };
        let topics = graph["topics"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        // The sidebar's rows: owned or external, ROSM-2's observer left out (#148).
        self.node_rows()
            .into_iter()
            .map(|row| {
                let node = row.node;
                let name = node.fully_qualified();
                let owned = row.ownership != "external";
                // One short line (#163): the topics every node has are left
                // out, and more than three names read as a count.
                let names = |key: &str| {
                    let names: Vec<_> = topics
                        .iter()
                        .filter(|topic| endpoints(topic, key).any(|n| n == name))
                        .filter_map(|topic| topic["name"].as_str())
                        .filter(|topic| !matches!(*topic, "/rosout" | "/parameter_events"))
                        .collect();
                    if names.len() > 3 {
                        plural(names.len(), "topic")
                    } else {
                        names.join(", ")
                    }
                };
                let mut facts = Vec::new();
                for (verb, key) in [("publishes", "publishers"), ("subscribes", "subscribers")] {
                    let list = names(key);
                    if !list.is_empty() {
                        facts.push(format!("{verb} {list}"));
                    }
                }
                let mut summary = row.ownership;
                if !facts.is_empty() {
                    let facts = facts.join(", ");
                    summary += &format!(". {}{}", facts[..1].to_uppercase(), &facts[1..]);
                }
                NodeBox {
                    name,
                    node,
                    owned,
                    summary,
                }
            })
            .collect()
    }

    /// The last workspace build in the words of the Packages table,
    /// from the launch bar's build status.
    fn last_build(&self, now_unix_ns: u64) -> String {
        let status = self.build_status(now_unix_ns).label;
        match status.strip_prefix("built ") {
            Some(ago) => format!("ok, {ago}"),
            None if status == "build failed" => "failed".to_owned(),
            None => status,
        }
    }

    /// The Packages heading and its note: `Packages in <workspace>` and
    /// `<n> packages, last build ok, 12 s ago`.
    pub fn packages_heading(&self, now_unix_ns: u64) -> Option<(String, String)> {
        let (name, _) = self.workspace_identity()?;
        let count = self.workspace.as_ref()?["packages"]
            .as_array()
            .map_or(0, Vec::len);
        let build = match self.last_build(now_unix_ns) {
            status if !status.starts_with("ok") && status != "failed" => status,
            status => format!("last build {status}"),
        };
        Some((
            format!("Packages in {name}"),
            format!("{}, {build}", plural(count, "package")),
        ))
    }

    /// The Packages table, one row per discovered package.
    pub fn package_rows(&self, now_unix_ns: u64) -> Vec<PackageRow> {
        let build = self.last_build(now_unix_ns);
        let Some(packages) = self
            .workspace
            .as_ref()
            .and_then(|workspace| workspace["packages"].as_array())
        else {
            return Vec::new();
        };
        packages
            .iter()
            .map(|package| {
                let entries: Vec<rosm_workspace::EntryPoint> =
                    serde_json::from_value(package["entry_points"].clone()).unwrap_or_default();
                let mut notes: Vec<String> = entries
                    .iter()
                    .flat_map(|entry| {
                        let row = crate::state::entry_point_row(entry);
                        // A deferred launch file says why in its own cell.
                        let deferred = entry.kind == rosm_workspace::EntryPointKind::LaunchFile;
                        [(!deferred).then_some(row.reason).flatten(), row.note]
                            .into_iter()
                            .flatten()
                            .map(|text| format!("{}: {text}", entry.name))
                    })
                    .collect();
                if entries.is_empty() {
                    notes.push(crate::state::NO_ENTRY_POINTS.to_owned());
                }
                notes.extend(
                    package["notes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|note| note.as_str().map(str::to_owned)),
                );
                let (launch_files, programs) = entries
                    .into_iter()
                    .map(|entry| {
                        let package = package["name"].as_str().unwrap_or("Package").to_owned();
                        let launch_file = entry.kind == rosm_workspace::EntryPointKind::LaunchFile;
                        let selected = self
                            .selected_entry_point
                            .as_ref()
                            .is_some_and(|s| s.package == package && s.name == entry.name);
                        PackageEntry {
                            name: entry.name.clone(),
                            deferred: launch_file && entry.unselectable.is_some(),
                            role: if selected {
                                "program"
                            } else if entry.unselectable.is_some() {
                                "deferred"
                            } else if launch_file {
                                ""
                            } else {
                                "program"
                            },
                            package,
                            entry,
                        }
                    })
                    .partition(|e| e.entry.kind == rosm_workspace::EntryPointKind::LaunchFile);
                PackageRow {
                    name: package["name"].as_str().unwrap_or("Package").to_owned(),
                    build_type: package["build_type"].as_str().unwrap_or("").to_owned(),
                    programs,
                    launch_files,
                    build: build.clone(),
                    notes,
                }
            })
            .collect()
    }

    /// The Recordings table: every bag a retained record references.
    pub fn recording_rows(&self) -> Vec<RecordingRow> {
        let historical: std::collections::HashMap<_, _> = self
            .run_rows()
            .into_iter()
            .map(|row| (row.id, row.historical))
            .collect();
        self.runs
            .iter()
            .flat_map(|record| {
                let id = record["id"].as_str().unwrap_or("unknown");
                let run = if historical.get(id) == Some(&true) {
                    format!("{id}, historical")
                } else {
                    id.to_owned()
                };
                let topics = record["bags"]["last_observed"]["topics"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ");
                crate::run_record::bag_references(record)
                    .into_iter()
                    .map(move |path| RecordingRow {
                        name: path.file_name().map_or_else(
                            || path.display().to_string(),
                            |name| name.to_string_lossy().into_owned(),
                        ),
                        path,
                        topics: topics.clone(),
                        duration: "unknown".to_owned(),
                        run: run.clone(),
                    })
            })
            .collect()
    }
}
