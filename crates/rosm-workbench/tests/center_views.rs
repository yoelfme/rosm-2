// The Packages, Graph, Runs and Recordings views (#151, spec #142 user
// stories 63 to 75). Every row and phrase is read through the workbench
// state, the seam the window reads.
use rosm_workbench::state::WorkbenchState;
use rosm_workbench::views::{BoxKind, Scope};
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
    let kinds: Vec<_> = state
        .diagram(Scope::AllTopics, 1.)
        .boxes
        .into_iter()
        .map(|b| (b.name, b.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("/turtlesim".to_owned(), BoxKind::ExternalNode),
            ("/turtle_driver".to_owned(), BoxKind::OwnedNode)
        ]
    );
    assert_eq!(state.external_nodes(), ["/turtlesim"]);
}
