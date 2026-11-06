//! The rows of the Packages, Graph, Runs and Recordings views (#151), built
//! from the workbench state so the tests and the window read one source.
use crate::state::{
    GraphSelection, OBSERVER_NODE_PREFIX, OwnershipTag, SelectedNode, WorkbenchState, topic_kind,
};
use crate::tokens;
use serde_json::Value;

/// The storage note at the right of the Runs heading.
pub const RUNS_NOTE: &str = "kept under .rosm/runs, no automatic pruning yet";
/// The line under the Runs heading when the history holds more records than
/// the view lists (`LISTED_RECORDS`).
pub fn older_records(count: usize) -> String {
    format!("{count} older records not listed")
}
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

/// The paragraph under the Graph view's diagram while no simulation is open
/// (artboard `V2NoSimulation`, #159).
pub const GRAPH_NO_SIMULATION: &str = "Without a simulation there is no simulation time, so nothing here is measured against it. Rates in this state are wall-clock and say so. The Scene view says \"No simulation open\" and offers Open simulation.";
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
                    "simulation" => record["configuration"].as_str().and_then(|path| {
                        rosm_runtime::simulation_v3::stem(std::path::Path::new(path))
                    }),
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

    /// The Graph heading's note: `domain <n>, wiring from discovery, flow
    /// from measured rates, live` (#167).
    pub fn graph_note(&self) -> Option<String> {
        let domain = &self.observation_selection.as_ref()?["domain"];
        Some(format!(
            "domain {domain}, wiring from discovery, flow from measured rates, live"
        ))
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

/// What the Graph diagram draws (#167): around the selection (the default)
/// or every topic of the domain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    AroundSelection,
    AllTopics,
}

/// The topics every node has. *Around the selection* never draws them.
pub const INFRASTRUCTURE_TOPICS: [&str; 2] = ["/rosout", "/parameter_events"];
/// A node box is wide when its name is longer than this many characters.
const LONG_NODE_NAME: usize = 19;
/// A topic box is wide when its second line, after the type, is longer
/// than this many characters (#175).
const LONG_TOPIC_DETAIL: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKind {
    OwnedNode,
    ExternalNode,
    Topic,
}

/// One box of the diagram: a button that selects `selection`. Position and
/// size are in pixels at the diagram's zoom, from its top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramBox {
    /// The first line: the full node name or the topic name.
    pub name: String,
    pub selection: GraphSelection,
    pub kind: BoxKind,
    /// The ownership tag of a node box, before the detail on the second line.
    pub tag: Option<OwnershipTag>,
    /// A topic box's short type (`Twist`), the start of its second line;
    /// the only part of that line that truncates (#173).
    pub short_type: Option<String>,
    /// The second line, or the rest of it after a topic's short type.
    pub detail: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub selected: bool,
    pub dimmed: bool,
}

/// One edge, `from` publisher to topic or topic to subscriber, as indices
/// into the boxes. `points` is the route at the diagram's zoom. A forward
/// edge runs level from the publisher's right side, past the columns
/// between (along a row gap when a box is in the way), and its last stretch
/// crosses the gap before the subscriber's column into its left side; the
/// window draws a stretch that is not level or upright as a curve. Edges
/// that fan out from one point across one gap turn in their own upright
/// lanes there instead of curving (#175). A return
/// path has six points through the column gaps and along the lower row,
/// right to left. No route crosses a box that is not one of its ends
/// (#173). The arrowhead is at the last point.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramEdge {
    pub from: usize,
    pub to: usize,
    pub points: Vec<(f32, f32)>,
    pub highlighted: bool,
    pub dimmed: bool,
    pub return_path: bool,
}

/// The Graph view's wiring diagram (#167): boxes, edges under them, the
/// note naming the topics not drawn, or the empty-state text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    pub boxes: Vec<DiagramBox>,
    pub edges: Vec<DiagramEdge>,
    /// The drawing's extent at the zoom, for the scrolling frame.
    pub width: f32,
    pub height: f32,
    /// `6 topics not drawn: /odom /tf ...`.
    pub not_drawn: Option<String>,
    /// `No nodes discovered in domain <n>`.
    pub empty: Option<String>,
    /// The zoom factor the diagram is drawn at, clamped to 25%..200%; the
    /// window multiplies the boxes' text, padding and tags by it.
    pub zoom: f32,
}

/// The Graph diagram's zoom (#169), fitted to the frame whenever the
/// selection, the scope or the frame size changes (#174).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphZoom {
    pub zoom: f32,
    fitted: Option<(GraphSelection, Scope, (f32, f32))>,
}

impl Default for GraphZoom {
    fn default() -> Self {
        Self {
            zoom: tokens::ZOOM_DEFAULT,
            fitted: None,
        }
    }
}

impl GraphZoom {
    /// Fits when the selection, the scope or the frame size is not the one
    /// last fitted and
    /// the frame is laid out; true when it fitted, so the window scrolls
    /// the frame to its top-left.
    pub fn follow(&mut self, state: &WorkbenchState, scope: Scope, frame: (f32, f32)) -> bool {
        let key = Some((state.selected(), scope, frame));
        if self.fitted == key || frame.0 <= 0. || frame.1 <= 0. {
            return false;
        }
        self.fit(state, scope, frame);
        self.fitted = key;
        true
    }

    /// `Fit`: the largest zoom from 75% to 100% that shows the whole drawing.
    pub fn fit(&mut self, state: &WorkbenchState, scope: Scope, frame: (f32, f32)) {
        self.zoom = state.diagram(scope, 1.).fit_zoom(frame);
    }
}

/// The zoom `steps` 25% steps from `zoom`, clamped to 25%..200%. A zoom
/// between steps (from the Cmd-wheel) moves to the next step that way.
pub fn step_zoom(zoom: f32, steps: i32) -> f32 {
    let at = zoom / tokens::ZOOM_STEP;
    let from = if steps > 0 {
        (at + 1e-3).floor()
    } else {
        (at - 1e-3).ceil()
    };
    ((from + steps as f32) * tokens::ZOOM_STEP).clamp(tokens::ZOOM_MIN, tokens::ZOOM_MAX)
}

/// Cmd-wheel zoom (#169) by `delta` wheel pixels, from `zoom` with the
/// frame's scroll `offset` (zero or less, as the scroll handle keeps it),
/// clamped to 25%..200%. The new offset keeps the diagram point under
/// `pointer` (in the frame) fixed (#175).
pub fn wheel_zoom(
    zoom: f32,
    offset: (f32, f32),
    pointer: (f32, f32),
    delta: f32,
) -> (f32, (f32, f32)) {
    let to = (zoom * (1. + delta * 0.01)).clamp(tokens::ZOOM_MIN, tokens::ZOOM_MAX);
    let keep = |offset: f32, pointer: f32| (pointer - (pointer - offset) * to / zoom).min(0.);
    (to, (keep(offset.0, pointer.0), keep(offset.1, pointer.1)))
}

/// The drawing's size in a `frame` (its inside) scrolled to `offset`
/// (#175): its own size, grown so the scroll range reaches the offset. The
/// scroll handle clamps the offset on every frame to the drawing less the
/// frame's outer size, hairline border included, so without this a
/// Cmd-wheel zoom on an axis where the drawing fits loses the anchor.
pub fn zoom_extent(drawing: (f32, f32), frame: (f32, f32), offset: (f32, f32)) -> (f32, f32) {
    let border = 2. * tokens::HAIRLINE;
    (
        drawing.0.max(frame.0 + border - offset.0),
        drawing.1.max(frame.1 + border - offset.1),
    )
}

/// The percentage between `−` and `+`.
pub fn zoom_label(zoom: f32) -> String {
    format!("{:.0}%", zoom * 100.)
}

/// The legend popover under the `i` button: exactly these five lines.
pub const GRAPH_LEGEND: [&str; 5] = [
    "Reading the graph",
    "Tagged boxes are nodes. Plain boxes are topics.",
    "Arrows point the way data moves.",
    "Dashed border: external node.",
    "Click a box to see what it is wired to.",
];

/// Hops from every box to `from` (`upstream`) or from `from` to every box,
/// along the edges; `None` when there is no path.
fn hops(count: usize, edges: &[(usize, usize)], from: usize, upstream: bool) -> Vec<Option<usize>> {
    let mut hops = vec![None; count];
    hops[from] = Some(0);
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(v) = queue.pop_front() {
        for &(a, b) in edges {
            let (near, far) = if upstream { (b, a) } else { (a, b) };
            if near == v && hops[far].is_none() {
                hops[far] = hops[v].map(|h| h + 1);
                queue.push_back(far);
            }
        }
    }
    hops
}

/// Longest-path layers of a directed graph, laid out by data direction
/// around `first`, the selected box (#173): a box nearer upstream of it than
/// downstream is an input and goes left of it, the others are outputs and
/// go right. An edge from the selection's side into its inputs, or from an
/// output back, closes a cycle: it is left out of the layering and returned
/// as `true`. A box as near on both sides goes to the side that leaves fewer
/// such edges, the input side on a tie. Cycles left among the inputs or
/// among the outputs are broken where a depth-first walk finds them.
fn layers(count: usize, edges: &[(usize, usize)], first: Option<usize>) -> (Vec<usize>, Vec<bool>) {
    fn visit(
        v: usize,
        edges: &[(usize, usize)],
        state: &mut [u8],
        back: &mut [bool],
        order: &mut Vec<usize>,
    ) {
        state[v] = 1;
        for (i, &(from, to)) in edges.iter().enumerate() {
            if from != v || back[i] {
                continue;
            }
            match state[to] {
                0 => visit(to, edges, state, back, order),
                1 => back[i] = true,
                _ => {}
            }
        }
        state[v] = 2;
        order.push(v);
    }
    let mut back = vec![false; edges.len()];
    if let Some(chosen) = first {
        let (up, down) = (
            hops(count, edges, chosen, true),
            hops(count, edges, chosen, false),
        );
        let closing = |tie: i8| -> Vec<bool> {
            let side = |v: usize| match (up[v], down[v]) {
                _ if v == chosen => Some(0),
                (Some(u), Some(d)) => Some(match u.cmp(&d) {
                    std::cmp::Ordering::Less => -1,
                    std::cmp::Ordering::Greater => 1,
                    std::cmp::Ordering::Equal => tie,
                }),
                (Some(_), None) => Some(-1),
                (None, Some(_)) => Some(1),
                (None, None) => None,
            };
            edges
                .iter()
                .map(|&(a, b)| matches!((side(a), side(b)), (Some(x), Some(y)) if x > y))
                .collect()
        };
        let (left, right) = (closing(-1), closing(1));
        let count_of = |v: &[bool]| v.iter().filter(|&&b| b).count();
        back = if count_of(&right) < count_of(&left) {
            right
        } else {
            left
        };
    }
    let mut state = vec![0u8; count];
    let mut order = Vec::new();
    for v in first.into_iter().chain(0..count) {
        if state[v] == 0 {
            visit(v, edges, &mut state, &mut back, &mut order);
        }
    }
    // Reverse postorder is a topological order of the forward edges.
    let mut layer = vec![0; count];
    for &v in order.iter().rev() {
        for (i, &(from, to)) in edges.iter().enumerate() {
            if from == v && !back[i] {
                layer[to] = layer[to].max(layer[v] + 1);
            }
        }
    }
    (layer, back)
}

impl WorkbenchState {
    /// The topics drawn around the selection with their types, as the
    /// graph request names them so the observer measures each rate (#170).
    pub fn drawn_topics(&self) -> Value {
        self.diagram(Scope::AroundSelection, 1.)
            .boxes
            .iter()
            .filter(|b| b.kind == BoxKind::Topic)
            .filter_map(|b| {
                let kind = self.topic(&b.name)?["types"][0].as_str()?;
                Some(serde_json::json!({"topic": b.name, "type": kind}))
            })
            .collect()
    }

    /// The Graph view's wiring diagram (#167, spec #164). Boxes and edges
    /// come from discovery; edge direction comes only from the endpoints,
    /// publisher to topic and topic to subscriber.
    ///
    /// *Around the selection* draws the selected node (or the selected
    /// topic's publishers and subscribers), their topics and those topics'
    /// other endpoints, without `/rosout` and `/parameter_events`; the
    /// selected topic is always drawn. *All topics* draws the domain and
    /// stops at 60 boxes, always with the selected node. The note counts
    /// the nodes and names the topics not drawn.
    pub fn diagram(&self, scope: Scope, zoom: f32) -> Diagram {
        let Some(graph) = &self.graph else {
            return Diagram {
                zoom: tokens::ZOOM_DEFAULT,
                ..Default::default()
            };
        };
        let rows = self.node_rows();
        if rows.is_empty() {
            let domain = self
                .observation_selection
                .as_ref()
                .and_then(|s| s["domain"].as_u64())
                .map_or("unknown".to_owned(), |d| d.to_string());
            return Diagram {
                empty: Some(format!("No nodes discovered in domain {domain}")),
                zoom: tokens::ZOOM_DEFAULT,
                ..Default::default()
            };
        }
        let topics: Vec<&Value> = graph["topics"].as_array().into_iter().flatten().collect();
        let name_of = |topic: &Value| topic["name"].as_str().unwrap_or("").to_owned();
        let touches = |topic: &Value, node: &str| {
            endpoints(topic, "publishers")
                .chain(endpoints(topic, "subscribers"))
                .any(|n| n == node)
        };
        let selected = self.selected();
        let (mut drawn_nodes, mut drawn_topics): (Vec<usize>, Vec<usize>) = match scope {
            Scope::AllTopics => ((0..rows.len()).collect(), (0..topics.len()).collect()),
            Scope::AroundSelection => {
                let centre: Vec<String> = match &selected {
                    GraphSelection::Node(node) => vec![node.fully_qualified()],
                    GraphSelection::Topic(name) => topics
                        .iter()
                        .filter(|t| t["name"] == name.as_str())
                        .flat_map(|t| endpoints(t, "publishers").chain(endpoints(t, "subscribers")))
                        .collect(),
                    GraphSelection::None => Vec::new(),
                };
                // A selected topic draws only itself and its endpoints (#173).
                let topic_selected = matches!(selected, GraphSelection::Topic(_));
                let drawn: Vec<usize> = (0..topics.len())
                    .filter(|&i| {
                        let name = name_of(topics[i]);
                        selected == GraphSelection::Topic(name.clone())
                            || !topic_selected
                                && !INFRASTRUCTURE_TOPICS.contains(&name.as_str())
                                && centre.iter().any(|node| touches(topics[i], node))
                    })
                    .collect();
                let nodes = (0..rows.len())
                    .filter(|&i| {
                        let node = rows[i].node.fully_qualified();
                        centre.contains(&node) || drawn.iter().any(|&t| touches(topics[t], &node))
                    })
                    .collect();
                (nodes, drawn)
            }
        };
        if scope == Scope::AllTopics {
            drawn_nodes.truncate(tokens::GRAPH_BOX_LIMIT);
            // The selected node is always drawn, in place of the last one.
            if let GraphSelection::Node(node) = &selected
                && let Some(i) = rows.iter().position(|row| &row.node == node)
                && !drawn_nodes.contains(&i)
            {
                drawn_nodes.pop();
                drawn_nodes.push(i);
            }
            drawn_topics.truncate(tokens::GRAPH_BOX_LIMIT - drawn_nodes.len());
        }
        let missing_nodes = match scope {
            Scope::AllTopics => rows.len() - drawn_nodes.len(),
            Scope::AroundSelection => 0,
        };
        let missing: Vec<String> = (0..topics.len())
            .filter(|i| !drawn_topics.contains(i))
            .map(|i| name_of(topics[i]))
            .filter(|name| {
                scope == Scope::AllTopics || !INFRASTRUCTURE_TOPICS.contains(&name.as_str())
            })
            .collect();
        let counts: Vec<String> = [(missing_nodes, "node"), (missing.len(), "topic")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, noun)| plural(n, noun))
            .collect();
        let not_drawn = (!counts.is_empty()).then(|| {
            let names = if missing.is_empty() {
                String::new()
            } else {
                format!(": {}", missing.join(" "))
            };
            format!("{} not drawn{names}", counts.join(" and "))
        });

        // Boxes: the drawn nodes, then the drawn topics.
        let live_run = self.run_rows().into_iter().find(|row| row.current);
        let mut boxes: Vec<DiagramBox> = Vec::new();
        for &i in &drawn_nodes {
            let row = &rows[i];
            let name = row.node.fully_qualified();
            let owned = row.tag == OwnershipTag::Owned;
            let count = |key| {
                topics
                    .iter()
                    .filter(|t| endpoints(t, key).any(|n| n == name))
                    .count()
            };
            let detail = if !drawn_topics.iter().any(|&t| touches(topics[t], &name)) {
                "no topics drawn".to_owned()
            } else if owned {
                let step = row.step.unwrap_or_default();
                live_run
                    .as_ref()
                    .map_or(step.to_owned(), |run| format!("run {}, {step}", run.run))
            } else {
                let facts: Vec<String> =
                    [("publishes", "publishers"), ("subscribes", "subscribers")]
                        .into_iter()
                        .map(|(verb, key)| (verb, count(key)))
                        .filter(|(_, n)| *n > 0)
                        .map(|(verb, n)| format!("{verb} {n}"))
                        .collect();
                facts.join(", ")
            };
            boxes.push(DiagramBox {
                width: if name.chars().count() > LONG_NODE_NAME {
                    tokens::NODE_BOX_WIDTH_LONG
                } else {
                    tokens::NODE_BOX_WIDTH
                },
                selected: selected == GraphSelection::Node(row.node.clone()),
                selection: GraphSelection::Node(row.node.clone()),
                name,
                kind: if owned {
                    BoxKind::OwnedNode
                } else {
                    BoxKind::ExternalNode
                },
                tag: Some(row.tag),
                short_type: None,
                detail,
                x: 0.,
                y: 0.,
                height: tokens::BOX_HEIGHT,
                dimmed: false,
            });
        }
        let mut wiring: Vec<(usize, usize)> = Vec::new();
        for &t in &drawn_topics {
            let topic = topics[t];
            let name = name_of(topic);
            let index = boxes.len();
            let node_box = |node: &str| boxes.iter().position(|b| b.name == node);
            for publisher in endpoints(topic, "publishers") {
                if let Some(from) = node_box(&publisher)
                    && !wiring.contains(&(from, index))
                {
                    wiring.push((from, index));
                }
            }
            for subscriber in endpoints(topic, "subscribers") {
                if let Some(to) = node_box(&subscriber)
                    && !wiring.contains(&(index, to))
                {
                    wiring.push((index, to));
                }
            }
            let (short_type, detail) = self.topic_detail(topic);
            let wide = detail.chars().count() > LONG_TOPIC_DETAIL;
            boxes.push(DiagramBox {
                short_type,
                detail,
                selected: selected == GraphSelection::Topic(name.clone()),
                selection: GraphSelection::Topic(name.clone()),
                name,
                kind: BoxKind::Topic,
                tag: None,
                x: 0.,
                y: 0.,
                width: if wide {
                    tokens::TOPIC_BOX_WIDTH_LONG
                } else {
                    tokens::TOPIC_BOX_WIDTH
                },
                height: tokens::BOX_HEIGHT,
                dimmed: false,
            });
        }

        // Layout: longest-path layers left to right, rows top to bottom.
        let first = boxes.iter().position(|b| b.selected);
        let (layer, back) = layers(boxes.len(), &wiring, first);
        let columns = layer.iter().max().map_or(0, |l| l + 1);
        // A return path climbs in the gaps beside its columns, so the
        // drawing keeps half a gap free at both sides when it has one.
        let gutter = tokens::GRAPH_COLUMN_GAP / 2.;
        let returns = back.contains(&true);
        let mut column_x = Vec::with_capacity(columns);
        let mut column_right = Vec::with_capacity(columns);
        let mut x = tokens::GRAPH_MARGIN + if returns { gutter } else { 0. };
        for l in 0..columns {
            column_x.push(x);
            let width = (0..boxes.len())
                .filter(|&b| layer[b] == l)
                .map(|b| boxes[b].width)
                .fold(0., f32::max);
            column_right.push(x + width);
            x += width + tokens::GRAPH_COLUMN_GAP;
        }
        let pitch = tokens::BOX_HEIGHT + tokens::GRAPH_ROW_GAP;
        let mut rows_in = vec![0usize; columns];
        for (b, item) in boxes.iter_mut().enumerate() {
            item.x = column_x[layer[b]];
            item.y = tokens::GRAPH_MARGIN + rows_in[layer[b]] as f32 * pitch;
            rows_in[layer[b]] += 1;
        }
        let bottom = tokens::GRAPH_MARGIN
            + rows_in.iter().max().copied().unwrap_or(0) as f32 * pitch
            - tokens::GRAPH_ROW_GAP;
        // The lower row the return paths run along, right to left.
        let lane = bottom + tokens::GRAPH_ROW_GAP / 2.;
        let mut edges: Vec<DiagramEdge> = wiring
            .iter()
            .zip(&back)
            .map(|(&(from, to), &return_path)| {
                let (a, b) = (&boxes[from], &boxes[to]);
                let points = if return_path {
                    // Out of the right side, down the gap after its column,
                    // right to left along the lane, up the gap before the
                    // subscriber's column and into its left side.
                    let (ay, by) = (a.y + a.height / 2., b.y + b.height / 2.);
                    let down = column_right[layer[from]] + gutter;
                    let up = column_x[layer[to]] - gutter;
                    vec![
                        (a.x + a.width, ay),
                        (down, ay),
                        (down, lane),
                        (up, lane),
                        (up, by),
                        (b.x, by),
                    ]
                } else {
                    // Out of the right side, level past every column between
                    // (on the row gap under the publisher when a box is in
                    // the way), then across the gap before the subscriber's
                    // column into its left side (#173).
                    let (ay, by) = (a.y + a.height / 2., b.y + b.height / 2.);
                    let last = column_right[layer[to] - 1];
                    let blocked = boxes.iter().enumerate().any(|(i, c)| {
                        layer[i] > layer[from]
                            && layer[i] < layer[to]
                            && c.y < ay
                            && ay < c.y + c.height
                    });
                    let mut route = vec![(a.x + a.width, ay)];
                    if blocked {
                        let gap = column_right[layer[from]] + gutter;
                        let row = a.y + a.height + tokens::GRAPH_ROW_GAP / 2.;
                        route.extend([(gap, ay), (gap, row), (last, row)]);
                    } else if last > a.x + a.width {
                        route.push((last, ay));
                    }
                    route.push((b.x, by));
                    route
                };
                DiagramEdge {
                    from,
                    to,
                    points,
                    highlighted: false,
                    dimmed: false,
                    return_path,
                }
            })
            .collect();
        // Fan-out lanes (#175): edges from one point that cross the same
        // gap at different heights each turn in their own upright lane
        // there, the farthest target first so no turn crosses another
        // edge's level stretch. An even slot count keeps every lane off
        // the gap's middle, where return paths and blocked routes climb.
        for target in 1..columns {
            let curve = |e: &DiagramEdge| {
                let n = e.points.len();
                let (p, q) = (e.points[n - 2], e.points[n - 1]);
                (!e.return_path && layer[e.to] == target && p.1 != q.1).then_some((p, q))
            };
            let mut fan: Vec<usize> = (0..edges.len())
                .filter(|&i| {
                    curve(&edges[i]).is_some_and(|(p, _)| {
                        edges.iter().enumerate().any(|(j, other)| {
                            j != i
                                && other.from == edges[i].from
                                && curve(other).is_some_and(|(o, _)| o == p)
                        })
                    })
                })
                .collect();
            let reach = |i: usize| curve(&edges[i]).map_or(0., |(p, q)| (q.1 - p.1).abs());
            fan.sort_by(|&a, &b| reach(b).total_cmp(&reach(a)));
            let slots = fan.len() + fan.len() % 2;
            let left = column_right[target - 1];
            let gap = column_x[target] - left;
            for (k, &i) in fan.iter().enumerate() {
                let lane = left + gap * (k + 1) as f32 / (slots + 1) as f32;
                let q = edges[i].points.pop().unwrap_or_default();
                let p = edges[i].points[edges[i].points.len() - 1];
                edges[i].points.extend([(lane, p.1), (lane, q.1), q]);
            }
        }
        let width =
            x - tokens::GRAPH_COLUMN_GAP + tokens::GRAPH_MARGIN + if returns { gutter } else { 0. };
        // The lowest route (the lane, or a row gap under the bottom row).
        let height = edges
            .iter()
            .flat_map(|e| &e.points)
            .map(|p| p.1)
            .fold(bottom, f32::max)
            + tokens::GRAPH_MARGIN;

        // The highlight rule: the selected box's edges are amber, the boxes
        // at their other ends stay, everything else fades.
        if let Some(chosen) = first {
            let mut near = vec![chosen];
            for edge in &mut edges {
                edge.highlighted = edge.from == chosen || edge.to == chosen;
                edge.dimmed = !edge.highlighted;
                if edge.highlighted {
                    near.extend([edge.from, edge.to]);
                }
            }
            for (i, item) in boxes.iter_mut().enumerate() {
                item.dimmed = !near.contains(&i);
            }
        }
        let mut diagram = Diagram {
            boxes,
            edges,
            width,
            height,
            not_drawn,
            empty: None,
            zoom: zoom.clamp(tokens::ZOOM_MIN, tokens::ZOOM_MAX),
        };
        diagram.scale(diagram.zoom);
        diagram
    }

    /// The second line of a topic box: the short type (`Twist`, as the
    /// Inspector names it), then the measured rate, `retained`,
    /// `on event, quiet` or `rate not measured`, then `no subscriber` when
    /// nothing but ROSM-2's observer receives it. An unknown type is left
    /// out (#174).
    fn topic_detail(&self, topic: &Value) -> (Option<String>, String) {
        let name = topic["name"].as_str().unwrap_or("");
        let short = topic["types"][0]
            .as_str()
            .and_then(|t| t.rsplit('/').next())
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        let word = self.topic_word(topic);
        let flow = if word.contains(" Hz") {
            word
        } else if topic_kind(topic) == "retained" {
            "retained".to_owned()
        } else if INFRASTRUCTURE_TOPICS.contains(&name) {
            format!("{}, quiet", crate::state::ON_EVENT)
        } else {
            "rate not measured".to_owned()
        };
        let received = topic["subscribers"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|s| {
                !s["node"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with(OBSERVER_NODE_PREFIX)
            });
        if received {
            (short, flow)
        } else {
            (short, format!("{flow}, no subscriber"))
        }
    }
}

impl Diagram {
    /// The largest zoom from 75% to 100% at which this drawing, made at
    /// 100%, fits a frame of `frame` (width, height) inside (#174). Below
    /// 75% the node names are too small to read, so the drawing scrolls (#358).
    pub fn fit_zoom(&self, frame: (f32, f32)) -> f32 {
        if self.width <= 0. || self.height <= 0. {
            return tokens::ZOOM_DEFAULT;
        }
        let fit = (frame.0 / self.width).min(frame.1 / self.height);
        // A whole percent, so the readout names the factor in use.
        ((fit * 100.).floor() / 100.).clamp(tokens::ZOOM_FIT_MIN, tokens::ZOOM_DEFAULT)
    }

    /// Positions, sizes and routes multiplied by the zoom factor.
    fn scale(&mut self, zoom: f32) {
        for b in &mut self.boxes {
            b.x *= zoom;
            b.y *= zoom;
            b.width *= zoom;
            b.height *= zoom;
        }
        for e in &mut self.edges {
            for p in &mut e.points {
                *p = (p.0 * zoom, p.1 * zoom);
            }
        }
        self.width *= zoom;
        self.height *= zoom;
    }
}
