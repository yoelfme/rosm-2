// The Packages, Graph, Runs and Recordings views (#151, spec #142 user
// stories 63 to 75). Every row and phrase is read through the workbench
// state, the seam the window reads.
use rosm_workbench::state::WorkbenchState;
use serde_json::{Value, json};

fn record(id: &str, status: &str, generation: u64, started_ns: u64) -> Value {
    json!({
        "id": id,
        "kind": "run",
        "status": status,
        "started_at_unix_ns": started_ns,
        "identity": {"run": {"id": id, "generation": generation}},
    })
}

#[test]
fn historical_comes_from_generation_not_age() {
    // Newest first, as the backend lists them. The newer run is of the
    // earlier generation; the older run is of the current one.
    let state = WorkbenchState {
        runs: vec![
            record("run-200-2", "exited 1", 1, 200),
            record("run-100-1", "stopped", 2, 100),
        ],
        scene: Some(json!({"identity": {"generation": 2}})),
        ..Default::default()
    };
    let rows = state.run_rows();
    let result = |id: &str| {
        let row = rows.iter().find(|row| row.id == id).unwrap();
        (row.result.clone(), row.historical)
    };
    assert_eq!(result("run-200-2"), ("exited 1, historical".into(), true));
    assert_eq!(result("run-100-1"), ("stopped".into(), false));
}

/// One owned node (the live launch run expects `/fsm_demo_node`) and one
/// external node, as the observer reports them.
fn graph_state() -> WorkbenchState {
    let endpoint = |node: &str| json!({"node": node, "namespace": "/"});
    WorkbenchState {
        launch_nodes: vec![("fsm_demo".into(), Some("/fsm_demo_node".into()))],
        graph: Some(json!({
            "nodes": [
                {"name": "fsm_demo_node", "namespace": "/"},
                {"name": "ros_gz_bridge", "namespace": "/"},
                {"name": "rosm_observer_ded4cc615872", "namespace": "/"},
            ],
            "topics": [
                {"name": "/scan", "types": ["sensor_msgs/msg/LaserScan"],
                 "publishers": [endpoint("ros_gz_bridge")],
                 "subscribers": [endpoint("fsm_demo_node")]},
                {"name": "/cmd_vel", "types": ["geometry_msgs/msg/Twist"],
                 "publishers": [endpoint("fsm_demo_node")],
                 "subscribers": [endpoint("ros_gz_bridge")]},
                {"name": "/odom", "types": ["nav_msgs/msg/Odometry"],
                 "publishers": [],
                 "subscribers": [endpoint("fsm_demo_node"), endpoint("ros_gz_bridge")]},
            ],
            "services": [
                {"name": "/rosm_observer_ded4cc615872/get_parameters",
                 "types": ["rcl_interfaces/srv/GetParameters"],
                 "node": "rosm_observer_ded4cc615872", "namespace": "/"},
                {"name": "/fsm_demo_node/describe_parameters",
                 "types": ["rcl_interfaces/srv/DescribeParameters"],
                 "node": "fsm_demo_node", "namespace": "/"},
                {"name": "/ros_gz_bridge/change_state",
                 "types": ["lifecycle_msgs/srv/ChangeState"],
                 "node": "ros_gz_bridge", "namespace": "/"},
            ],
        })),
        ..Default::default()
    }
}

#[test]
fn graph_observations_come_from_discovery_counts() {
    let rows: Vec<_> = graph_state()
        .graph_rows()
        .into_iter()
        .map(|row| (row.name, row.kind, row.ownership, row.observation))
        .collect();
    fn row(
        name: &str,
        kind: &'static str,
        ownership: &str,
        observation: &str,
    ) -> (String, &'static str, String, String) {
        (name.into(), kind, ownership.into(), observation.into())
    }
    assert_eq!(
        rows,
        vec![
            row(
                "/scan",
                "topic",
                "external publisher",
                "publishing, 1 owned subscriber"
            ),
            row("/cmd_vel", "topic", "owned publisher", "publishing"),
            row("/odom", "topic", "none", "no publisher, 1 owned subscriber"),
            row(
                "/fsm_demo_node/describe_parameters",
                "service",
                "owned",
                "available, callable"
            ),
            row(
                "/ros_gz_bridge/change_state",
                "lifecycle service",
                "external",
                "available, callable"
            ),
        ]
    );
}

#[test]
fn node_boxes_carry_ownership_from_the_run_registry() {
    let boxes: Vec<_> = graph_state()
        .node_boxes()
        .into_iter()
        .map(|b| (b.name, b.owned, b.summary))
        .collect();
    assert_eq!(
        boxes,
        vec![
            (
                "/fsm_demo_node".to_owned(),
                true,
                "owned, running. Publishes /cmd_vel, subscribes /scan, /odom".to_owned()
            ),
            (
                "/ros_gz_bridge".to_owned(),
                false,
                "external. Publishes /scan, subscribes /cmd_vel, /odom".to_owned()
            ),
        ]
    );
}

#[test]
fn a_node_box_summary_is_one_short_line() {
    // turtlesim as the #150 review saw it: the topics every node has are
    // left out, and more than three names read as a count (#163).
    let endpoint = json!([{"node": "turtlesim", "namespace": "/"}]);
    let topic = |name: &str, key: &str| json!({"name": name, key: endpoint});
    let state = WorkbenchState {
        graph: Some(json!({
            "nodes": [{"name": "turtlesim", "namespace": "/"}],
            "topics": [
                topic("/parameter_events", "publishers"),
                topic("/rosout", "publishers"),
                topic("/turtle1/color_sensor", "publishers"),
                topic("/turtle1/pose", "publishers"),
                topic("/turtle1/rotate_absolute/_action/feedback", "publishers"),
                topic("/turtle1/rotate_absolute/_action/status", "publishers"),
                topic("/turtle1/cmd_vel", "subscribers"),
            ],
        })),
        ..Default::default()
    };
    let summaries: Vec<_> = state.node_boxes().into_iter().map(|b| b.summary).collect();
    assert_eq!(
        summaries,
        ["external. Publishes 4 topics, subscribes /turtle1/cmd_vel"]
    );
}

#[test]
fn packages_table_reads_programs_launch_files_and_the_last_build() {
    let entry = |kind: &str, name: &str, unselectable: Option<&str>| {
        json!({"kind": kind, "name": name, "path": format!("/ws/src/fsm_demo/{name}"),
               "unselectable": unselectable})
    };
    let state = WorkbenchState {
        workspace: Some(json!({"root": "/home/u/ros2_ws", "packages": [{
            "name": "fsm_demo", "build_type": "ament_python", "path": "/ws/src/fsm_demo",
            "entry_points": [
                entry("console_script", "fsm_demo_node", None),
                entry("launch_file", "sim.launch.py", Some("Python launch files are not run")),
                entry("launch_file", "demo.launch.xml", None),
            ],
        }]})),
        runs: vec![
            json!({"id": "build-1", "kind": "build", "status": "exited 0",
                          "finished_at_unix_ns": 8_000_000_000u64}),
        ],
        build_ready: true,
        ..Default::default()
    };
    let now = 20_000_000_000;
    assert_eq!(
        state.packages_heading(now),
        Some((
            "Packages in ros2_ws".to_owned(),
            "1 package, last build ok, 12 s ago".to_owned()
        ))
    );
    let rows = state.package_rows(now);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        (
            row.name.as_str(),
            row.build_type.as_str(),
            row.build.as_str()
        ),
        ("fsm_demo", "ament_python", "ok, 12 s ago")
    );
    // The role word is the one the sidebar's Workspace section shows (#163).
    let names = |entries: &[rosm_workbench::views::PackageEntry]| {
        entries
            .iter()
            .map(|e| (e.name.clone(), e.deferred, e.role))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&row.programs),
        vec![("fsm_demo_node".into(), false, "program")]
    );
    assert_eq!(
        names(&row.launch_files),
        vec![
            ("sim.launch.py".into(), true, "deferred"),
            ("demo.launch.xml".into(), false, "")
        ]
    );
    // A selected launch file is the program.
    let state = WorkbenchState {
        selected_entry_point: Some(rosm_workbench::state::SelectedEntryPoint {
            package: "fsm_demo".into(),
            name: "demo.launch.xml".into(),
        }),
        ..state
    };
    let rows = state.package_rows(now);
    assert_eq!(rows[0].launch_files[1].role, "program");
}

// The Packages view is the table and one paragraph (#165): the readability
// notes that sat under the table are lines of their package's row.
#[test]
fn a_package_row_carries_its_readability_notes() {
    let state = WorkbenchState {
        workspace: Some(json!({"root": "/ws", "packages": [
            {"name": "listener", "build_type": "ament_python", "path": "/ws/src/listener",
             "notes": ["Entry points not readable without running setup.py"],
             "entry_points": [
                {"kind": "console_script", "name": "listen", "path": "/ws/src/listener/l.py",
                 "unselectable": "Module file not found: listener/l.py"},
                {"kind": "launch_file", "name": "dyn.launch.py", "path": "/ws/src/listener/launch/dyn.launch.py",
                 "unselectable": "Python launch files are not run",
                 "note": "Arguments not readable without running the launch file"},
             ]},
            {"name": "empty", "build_type": "ament_cmake", "path": "/ws/src/empty"},
        ]})),
        ..Default::default()
    };
    let notes: Vec<_> = state.package_rows(0).into_iter().map(|r| r.notes).collect();
    assert_eq!(
        notes,
        vec![
            vec![
                "listen: Module file not found: listener/l.py".to_owned(),
                "dyn.launch.py: Arguments not readable without running the launch file".into(),
                "Entry points not readable without running setup.py".into(),
            ],
            vec!["No entry points declared".into()],
        ]
    );
}

#[test]
fn recordings_list_each_bag_with_its_topics_and_run() {
    let state = WorkbenchState {
        runs: vec![json!({
            "id": "simulation-100-1", "kind": "simulation", "status": "stopped",
            "identity": {"run": {"id": "simulation-100-1", "generation": 1}},
            "bags": {"last_observed": {"bag": "/ws/.rosm/runs/simulation-100-1/bag-g1",
                                        "topics": ["/clock", "/bridge/pose"]}},
        })],
        scene: Some(json!({"identity": {"generation": 2}})),
        ..Default::default()
    };
    let rows: Vec<_> = state
        .recording_rows()
        .into_iter()
        .map(|r| (r.name, r.topics, r.duration, r.run))
        .collect();
    assert_eq!(
        rows,
        vec![(
            "bag-g1".to_owned(),
            "/clock /bridge/pose".to_owned(),
            "unknown".to_owned(),
            "simulation-100-1, historical".to_owned()
        )]
    );
}

/// A script or console script program reports the nodes its own process
/// created, so they are owned like a launch run's (#162 F1).
#[test]
fn the_nodes_a_program_reports_are_owned() {
    let state = WorkbenchState {
        live_run: Some(rosm_runtime::protocol::RunIdentity {
            id: "run-1-4".into(),
            generation: 1,
        }),
        owned: rosm_workbench::state::OwnedRun::Running,
        program_nodes: vec!["/turtle_driver".into()],
        graph: Some(json!({"nodes": [
            {"name": "turtlesim", "namespace": "/"},
            {"name": "turtle_driver", "namespace": "/"},
        ], "topics": []})),
        ..Default::default()
    };
    let rows: Vec<_> = state
        .node_rows()
        .into_iter()
        .map(|row| (row.node.fully_qualified(), row.ownership))
        .collect();
    assert_eq!(
        rows,
        [
            ("/turtlesim".to_owned(), "external".to_owned()),
            ("/turtle_driver".to_owned(), "owned, running".to_owned()),
        ]
    );
    let owned: Vec<_> = state
        .node_boxes()
        .into_iter()
        .map(|b| (b.name, b.owned))
        .collect();
    assert_eq!(
        owned,
        [
            ("/turtlesim".to_owned(), false),
            ("/turtle_driver".to_owned(), true)
        ]
    );
    assert_eq!(state.external_nodes(), ["/turtlesim"]);
}

/// The selected topic's measured rate joins its Graph observation (#157).
#[test]
fn the_selected_topic_publishes_at_its_measured_rate() {
    let mut state = graph_state();
    state.sample = Some(
        json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
        "value": {}, "rate": {"hz": 5.0, "clock": "sim", "preview_hz": 5.0}}),
    );
    let rows = state.graph_rows();
    assert_eq!(
        rows[0].observation,
        "publishing at 5 Hz, 1 owned subscriber"
    );
    assert_eq!(rows[1].observation, "publishing");
}
