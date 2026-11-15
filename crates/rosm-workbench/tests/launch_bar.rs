// The launch bar, the clock and the lifecycle phrases (#146, spec #142
// user stories 25 to 42). Every phrase and tone is read through the
// workbench state, the seam the window reads.
use rosm_runtime::protocol::RunIdentity;
use rosm_workbench::state::{
    EXTERNAL_OWNERSHIP, LAUNCH_FILE_BESIDE_SIMULATION, OWNED_BY_PROGRAM, OwnedFailure, OwnedRun,
    PAST_RUN_SHOWN, PREPARING_NEXT_RUN, PREPARING_WORKSPACE, PROGRAM_STILL_STOPPING,
    ProgramArguments, SELECT_A_PROGRAM_IN_PACKAGES, StartOperation, StatusNode, StopPhase, Tone,
    WORLD_NOT_READY, WORLD_OPERATION_PENDING, WorkbenchState, World, WorldInput, WorldOperation,
};
use serde_json::json;

/// A simulation open from `worlds/obstacles.json`, observed at generation
/// `generation` with the world at `sim_ns` and the last `/clock` seen at
/// `wall_ns` of the simulator's own time.
fn simulation(world: World, generation: u64, sim_ns: u64, wall_ns: u64) -> WorkbenchState {
    WorkbenchState {
        world,
        runs: vec![
            json!({"id":"simulation-120-1","kind":"simulation","configuration":"/ws/worlds/obstacles.json"}),
        ],
        scene: Some(json!({
            "identity": {"run": {"id": "simulation-120-1", "generation": generation}},
            "world": {"state": "paused", "simulation_ns": sim_ns, "last_clock_observed_ns": wall_ns},
            "programs_stopped": true,
            "recording": {"active": false},
        })),
        ..Default::default()
    }
}

fn phrase(state: &WorkbenchState) -> (String, Tone) {
    let StatusNode { label, tone, .. } = state.simulation_phrase();
    (label, tone)
}

/// Two earlier owned runs and the live owned run at generation 2.
fn live(owned: OwnedRun) -> WorkbenchState {
    WorkbenchState {
        owned,
        live_run: Some(RunIdentity {
            id: "run-300-3".into(),
            generation: 2,
        }),
        runs: vec![
            json!({"id":"launch-200-2","kind":"launch"}),
            json!({"id":"run-100-1","kind":"run"}),
        ],
        ..Default::default()
    }
}

/// Every world and owned-run state the tables hold, with the phrase and tone
/// the window shows for it.
fn every_world_phrase() -> Vec<(WorkbenchState, &'static str, Tone)> {
    let failed = |operation| World::Failed {
        operation,
        reason: "TimedOut: {}".into(),
    };
    vec![
        (WorkbenchState::default(), "none", Tone::Muted),
        (
            simulation(World::Starting, 1, 0, 0),
            "opening obstacles",
            Tone::Muted,
        ),
        (
            simulation(World::Running, 1, 12_400_000_000, 12_650_000_000),
            "running",
            Tone::Plain,
        ),
        (
            simulation(World::Pending(WorldOperation::Pause), 1, 0, 0),
            "pausing, requested",
            Tone::Amber,
        ),
        (
            simulation(World::Pending(WorldOperation::Resume), 1, 0, 0),
            "resuming, requested",
            Tone::Amber,
        ),
        (
            simulation(World::Pending(WorldOperation::Start), 1, 0, 0),
            "starting, requested",
            Tone::Amber,
        ),
        (
            simulation(World::Pending(WorldOperation::Reset), 2, 0, 0),
            "resetting, generation 2 → 3",
            Tone::Amber,
        ),
        (
            simulation(World::Paused, 1, 12_400_000_000, 12_650_000_000),
            "paused",
            Tone::Amber,
        ),
        (
            simulation(World::Paused, 3, 0, 200_000_000),
            "reset, paused",
            Tone::Amber,
        ),
        (
            simulation(failed(WorldOperation::Reset), 2, 0, 0),
            "reset failed, original diagnostic kept",
            Tone::Coral,
        ),
        (
            simulation(failed(WorldOperation::Pause), 2, 0, 0),
            "pause failed, original diagnostic kept",
            Tone::Coral,
        ),
        (
            simulation(World::Invalidated, 2, 0, 0),
            "invalidated, waiting for the next generation",
            Tone::Amber,
        ),
        (simulation(World::Stopped, 2, 0, 0), "stopped", Tone::Muted),
    ]
}

fn every_owned_phrase() -> Vec<(WorkbenchState, &'static str, Tone)> {
    let finished = |exit, stop_requested| {
        let mut state = live(OwnedRun::Finished {
            kind: "run".into(),
            exit,
            stop_requested,
        });
        // The finished run is a record now and no run is live.
        state.live_run = None;
        state.runs.insert(0, json!({"id":"run-300-3","kind":"run"}));
        state
    };
    vec![
        (
            WorkbenchState::default(),
            "No owned run active",
            Tone::Muted,
        ),
        (live(OwnedRun::Building), "No owned run active", Tone::Muted),
        (
            live(OwnedRun::Installing),
            "No owned run active",
            Tone::Muted,
        ),
        (live(OwnedRun::Starting), "Starting run 3", Tone::Muted),
        (
            live(OwnedRun::Running),
            "Owned run 3, generation 2, running",
            Tone::Plain,
        ),
        (
            live(OwnedRun::Stopping(StopPhase::Graceful)),
            "Stopping run 3",
            Tone::Amber,
        ),
        (
            live(OwnedRun::Stopping(StopPhase::Terminate)),
            "Stop escalated, terminate sent, run 3",
            Tone::Amber,
        ),
        (
            live(OwnedRun::Stopping(StopPhase::Kill)),
            "Stop escalated, kill sent, run 3",
            Tone::Amber,
        ),
        (
            live(OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill)),
            "Stop escalated, owned processes unresolved",
            Tone::Coral,
        ),
        (
            live(OwnedRun::Failed(OwnedFailure::CleanupRequested)),
            "Connection lost, owned cleanup requested",
            Tone::Coral,
        ),
        (finished(Some(0), false), "No owned run active", Tone::Muted),
        // A failed build or install reads in the build status, not as a run.
        (
            WorkbenchState {
                owned: OwnedRun::Finished {
                    kind: rosm_workspace::INSTALL_KIND.into(),
                    exit: Some(1),
                    stop_requested: false,
                },
                ..Default::default()
            },
            "No owned run active",
            Tone::Muted,
        ),
        (
            finished(Some(-15), true),
            "No owned run active",
            Tone::Muted,
        ),
        (finished(Some(1), false), "Run 3 exited 1", Tone::Coral),
        (
            finished(Some(-9), false),
            "Run 3 ended by signal 9",
            Tone::Coral,
        ),
        (
            finished(None, false),
            "Run 3 exited; status unknown",
            Tone::Coral,
        ),
    ]
}

#[test]
fn each_world_state_maps_to_exactly_one_phrase_and_tone() {
    for (state, label, tone) in every_world_phrase() {
        assert_eq!(
            phrase(&state),
            (label.to_owned(), tone),
            "{:?}",
            state.world
        );
        let [_, world, _, _] = state.status_nodes();
        assert_eq!(world, state.simulation_phrase(), "{:?}", state.world);
        assert_eq!(world.id, "world-status");
    }
}

#[test]
fn each_owned_run_state_maps_to_exactly_one_phrase_and_tone() {
    for (state, label, tone) in every_owned_phrase() {
        let node = state.header_run_status();
        assert_eq!(
            (node.label.as_str(), node.tone),
            (label, tone),
            "{:?}",
            state.owned
        );
        let [owned, _, _, _] = state.status_nodes();
        assert_eq!(owned, node, "{:?}", state.owned);
    }
}

#[test]
fn no_phrase_contains_an_em_dash_or_a_middle_dot() {
    let mut labels: Vec<String> = every_world_phrase()
        .into_iter()
        .map(|(state, ..)| state.simulation_phrase().label)
        .chain(
            every_owned_phrase()
                .into_iter()
                .map(|(state, ..)| state.header_run_status().label),
        )
        .collect();
    labels.extend(
        build_states()
            .into_iter()
            .map(|(state, ..)| state.build_status(NOW).label),
    );
    // The rows and inspector lines read as sentences too (#142 story 12).
    use rosm_workbench::{run_record, state};
    use rosm_workspace::{EntryPoint, EntryPointKind, LaunchArgument, MissingDependencies};
    labels.push(
        state::entry_point_row(&EntryPoint {
            kind: EntryPointKind::ConsoleScript,
            name: "talker".into(),
            path: "/ws/talker".into(),
            arguments: Vec::new(),
            unselectable: None,
            note: None,
        })
        .label,
    );
    labels.push(state::launch_argument_row(&LaunchArgument {
        name: "rate".into(),
        default: Some("10".into()),
        description: Some("Publish rate".into()),
        choices: Vec::new(),
    }));
    labels.extend(state::missing_dependency_rows(
        &MissingDependencies {
            package: "demo".into(),
            blocking: vec!["turtlesim".into()],
            warning: Vec::new(),
        },
        None,
    ));
    labels.push(state::argument_row(1, "--ros-args"));
    labels.push(run_record::arguments_line(&["--ros-args".into()]));
    labels.push(run_record::run_row(
        &json!({"id":"run-1","kind":"launch","status":"exited","exit":0}),
    ));
    labels.push(
        state::Endpoint {
            node: "/alpha".into(),
            service: "/alpha/describe_parameters".into(),
            observed_ns: 1,
        }
        .display(),
    );
    labels.push(WorkbenchState::preview_delivery(&json!({})));
    labels.extend(
        [
            state::OWNED_BY_LAUNCH_RUN,
            state::NODE_NAME_AT_RUNTIME,
            run_record::PROCESS_EXIT,
            run_record::PROCESS_NO_EXIT,
        ]
        .map(str::to_owned),
    );
    labels.extend(
        state::CAPABILITIES
            .iter()
            .map(|(name, ..)| name.to_string()),
    );
    for label in labels {
        assert!(
            !label.contains('—') && !label.contains('–') && !label.contains('·'),
            "{label:?} contains a dash or a middle dot"
        );
    }
}

#[test]
fn a_pause_reads_requested_until_simulation_time_is_observed_stopped() {
    let pending = simulation(World::Paused, 1, 4_000_000_000, 4_100_000_000);
    let mut state = WorkbenchState {
        world: World::Running.apply(WorldInput::Requested(WorldOperation::Pause)),
        ..pending
    };
    assert_eq!(phrase(&state).0, "pausing, requested");
    // A running observation while the pause is pending is not the result.
    state.world = state
        .world
        .clone()
        .apply(WorldInput::Observed { paused: false });
    assert_eq!(phrase(&state), ("pausing, requested".into(), Tone::Amber));
    state.world = state
        .world
        .clone()
        .apply(WorldInput::Observed { paused: true });
    assert_eq!(phrase(&state), ("paused".into(), Tone::Amber));
}

#[test]
fn the_clock_is_absent_when_no_simulation_is_open() {
    assert_eq!(WorkbenchState::default().clock(), None);
    assert_eq!(simulation(World::Stopped, 1, 5, 5).clock(), None);
    assert_eq!(
        simulation(World::Running, 1, 12_400_000_000, 12_650_000_000).clock(),
        Some(("12.400 s".into(), "12.650 s".into()))
    );
}

/// The observer's /clock stamp advances the launch bar's simulation time
/// while the world runs; a paused world keeps the completion's value (#222).
/// The wall value advances by the observer's clock from its first stamp
/// after the completion (#269).
#[test]
fn a_clock_sample_advances_the_simulation_time_while_running_not_while_paused() {
    let mut running = simulation(World::Running, 1, 12_400_000_000, 12_650_000_000);
    running.observe_clock(106_800_000_000, 5_000_000_000);
    assert_eq!(
        running.clock(),
        Some(("106.800 s".into(), "12.650 s".into()))
    );
    running.observe_clock(107_800_000_000, 6_000_000_000);
    assert_eq!(
        running.clock(),
        Some(("107.800 s".into(), "13.650 s".into()))
    );
    // A restarted observer's earlier stamp anchors again at the shown value.
    let mut restarted = running.clone();
    restarted.observe_clock(108_000_000_000, 1_000_000_000);
    restarted.observe_clock(108_500_000_000, 1_500_000_000);
    assert_eq!(
        restarted.clock(),
        Some(("108.500 s".into(), "14.150 s".into()))
    );
    // A completion replaces the scene, and the next stamp anchors again.
    let mut completed = running.clone();
    completed.scene = simulation(World::Running, 1, 110_000_000_000, 20_000_000_000).scene;
    completed.observe_clock(110_500_000_000, 9_000_000_000);
    assert_eq!(
        completed.clock(),
        Some(("110.500 s".into(), "20.000 s".into()))
    );
    let mut paused = simulation(World::Paused, 1, 12_400_000_000, 12_650_000_000);
    paused.observe_clock(106_800_000_000, 5_000_000_000);
    assert_eq!(paused.clock(), Some(("12.400 s".into(), "12.650 s".into())));
}

/// A ready program: built, selected, no argument error.
fn built() -> WorkbenchState {
    WorkbenchState {
        build_ready: true,
        entrypoint: Some("/ws/src/demo/demo.py".into()),
        ..Default::default()
    }
}

#[test]
fn start_program_is_unavailable_before_a_successful_build_without_a_simulation() {
    let unbuilt = WorkbenchState {
        build_ready: false,
        ..built()
    };
    assert_eq!(unbuilt.start_program(), (StartOperation::Program, false));
    assert_eq!(built().start_program(), (StartOperation::Program, true));
}

/// With a simulation open, Start program starts the Packages-selected built
/// entry point beside it (#192, spec #181) under the coordinator's
/// conditions: world running or paused, programs stopped, no owned run, no
/// historical run selected; the recording may be live, since Stop owned run
/// then Start program needs no Reset (story 21).
#[test]
fn with_a_simulation_open_start_program_starts_the_built_entry_point_under_the_coordinator_conditions()
 {
    let built_with_world = WorkbenchState {
        build_ready: true,
        entrypoint: Some("/ws/src/demo/demo.py".into()),
        ..simulation(World::Paused, 1, 0, 0)
    };
    assert_eq!(
        built_with_world.start_program(),
        (StartOperation::Program, true)
    );
    assert_eq!(built_with_world.start_disabled_reason(), None);
    let unbuilt = WorkbenchState {
        build_ready: false,
        ..built_with_world.clone()
    };
    assert_eq!(unbuilt.start_program(), (StartOperation::Program, false));
    assert_eq!(unbuilt.start_disabled_reason(), Some("not built yet"));
    // After a relaunch the label shows the earlier build, and the reason
    // agrees with it: that build is not loaded (#260).
    let relaunched = WorkbenchState {
        runs: vec![json!({"id":"build-1","kind":"build","status":"exited 0",
                          "finished_at_unix_ns": NOW - 999_000_000_000})],
        ..unbuilt.clone()
    };
    assert_eq!(relaunched.build_status(NOW).label, "built 999 s ago");
    assert_eq!(
        relaunched.start_disabled_reason(),
        Some("built before this window opened, build again")
    );
    let running = WorkbenchState {
        world: World::Running,
        ..built_with_world.clone()
    };
    assert_eq!(running.start_program(), (StartOperation::Program, true));
    let pending = WorkbenchState {
        world: World::Pending(WorldOperation::Resume),
        ..built_with_world.clone()
    };
    assert_eq!(pending.start_program(), (StartOperation::Program, false));
    // The toolbar names the condition, not the owned run (#259).
    assert_eq!(
        pending.start_disabled_reason(),
        Some(WORLD_OPERATION_PENDING)
    );
    let starting = WorkbenchState {
        world: World::Starting,
        ..built_with_world.clone()
    };
    assert_eq!(starting.start_disabled_reason(), Some(WORLD_NOT_READY));
    let mut live_program = built_with_world.clone();
    live_program.scene.as_mut().unwrap()["programs_stopped"] = json!(false);
    assert_eq!(
        live_program.start_program(),
        (StartOperation::Program, false)
    );
    assert_eq!(
        live_program.start_disabled_reason(),
        Some(PROGRAM_STILL_STOPPING)
    );
    // Just after a run ends this window's build stays loaded while the next
    // command is resolved: not "built before this window opened" (#260).
    let between_runs = WorkbenchState {
        build_ready: false,
        build_loaded: true,
        ..relaunched.clone()
    };
    assert_eq!(
        between_runs.start_disabled_reason(),
        Some(PREPARING_NEXT_RUN)
    );
    let owned = WorkbenchState {
        owned: OwnedRun::Running,
        ..built_with_world.clone()
    };
    assert_eq!(owned.start_program(), (StartOperation::Program, false));
    assert_eq!(owned.start_disabled_reason(), None);
    let historical = WorkbenchState {
        historical: Some("run-100-1".into()),
        ..built_with_world.clone()
    };
    assert_eq!(historical.start_program(), (StartOperation::Program, false));
    assert_eq!(historical.start_disabled_reason(), Some(PAST_RUN_SHOWN));
    let mut recording = built_with_world.clone();
    recording.scene.as_mut().unwrap()["recording"]["active"] = json!(true);
    assert_eq!(recording.start_program(), (StartOperation::Program, true));
    let unbalanced = WorkbenchState {
        arguments: ProgramArguments::from_text("--name 'open"),
        ..built_with_world.clone()
    };
    assert_eq!(unbalanced.start_program(), (StartOperation::Program, false));
    // No entry point selected: the world operation, disabled, with the reason.
    let unselected = simulation(World::Paused, 1, 0, 0);
    assert_eq!(unselected.start_program(), (StartOperation::World, false));
    assert_eq!(
        unselected.start_disabled_reason(),
        Some(SELECT_A_PROGRAM_IN_PACKAGES)
    );
    // A launch file is refused beside a simulation in this increment.
    let launch = WorkbenchState {
        entrypoint: Some("/ws/src/demo/launch/demo.launch.py".into()),
        ..built_with_world.clone()
    };
    assert_eq!(launch.start_program(), (StartOperation::Program, false));
    assert_eq!(
        launch.start_disabled_reason(),
        Some(LAUNCH_FILE_BESIDE_SIMULATION)
    );
    // Build says it waits while the workspace is prepared (#259).
    let preparing = WorkbenchState {
        preparing: true,
        ..Default::default()
    };
    assert_eq!(preparing.build_disabled_reason(), Some(PREPARING_WORKSPACE));
    assert_eq!(built().build_disabled_reason(), None);
    // Without a simulation only the build disables it for a reason (#249).
    assert_eq!(built().start_disabled_reason(), None);
    assert_eq!(
        WorkbenchState::default().start_disabled_reason(),
        Some("not built yet")
    );
}

/// The program beside a simulation owns the nodes its process reports, as
/// it does without one (#192): the Graph marks them owned by its run.
#[test]
fn the_program_beside_a_simulation_owns_its_reported_nodes_in_the_graph() {
    let state = WorkbenchState {
        live_run: Some(RunIdentity {
            id: "run-130-2".into(),
            generation: 1,
        }),
        owned: OwnedRun::Running,
        program_nodes: vec!["/turtle_driver".into()],
        graph: Some(json!({"nodes": [
            {"name": "turtlesim", "namespace": "/"},
            {"name": "turtle_driver", "namespace": "/"},
        ], "topics": []})),
        ..simulation(World::Running, 1, 0, 0)
    };
    assert!(state.simulation_open());
    assert_eq!(state.node_ownership("/turtle_driver"), OWNED_BY_PROGRAM);
    assert_eq!(state.node_ownership("/turtlesim"), EXTERNAL_OWNERSHIP);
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
}

/// The strings of the Start control with a simulation open are rows of the
/// Packages section of the development document (#192).
#[test]
fn the_start_program_strings_with_a_simulation_open_are_in_the_packages_section() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development/workbench.md");
    let document =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let section = document
        .split("## Packages view and entry points")
        .nth(1)
        .expect("section \"Packages view and entry points\"")
        .split("\n## ")
        .next()
        .unwrap()
        .to_owned();
    for phrase in [
        format!("| Start program, {SELECT_A_PROGRAM_IN_PACKAGES} |"),
        format!("| Start program, {LAUNCH_FILE_BESIDE_SIMULATION} |"),
        "### Start program with a simulation open".to_owned(),
        "`WorkbenchState::start_program`".to_owned(),
        "`WorkbenchState::start_disabled_reason`".to_owned(),
        "`AMENT_PREFIX_PATH`".to_owned(),
        // The lifecycle beside the simulation (#193).
        "`program_stopped`".to_owned(),
        "`pending_reset`".to_owned(),
        "Pause and Resume leave the program alone".to_owned(),
    ] {
        assert!(section.contains(&phrase), "the section names {phrase}");
    }
}

const NOW: u64 = 1_000_000_000_000;

fn build_states() -> Vec<(WorkbenchState, &'static str, Tone)> {
    let record = |status: &str, finished_ago_s: u64| {
        json!({"id":"build-1","kind":"build","status":status,
               "finished_at_unix_ns": NOW - finished_ago_s * 1_000_000_000})
    };
    vec![
        (WorkbenchState::default(), "not built yet", Tone::Amber),
        (
            WorkbenchState {
                build_ready: true,
                runs: vec![json!({"id":"run-2","kind":"run"}), record("exited 0", 12)],
                ..Default::default()
            },
            "built 12 s ago",
            Tone::Muted,
        ),
        (
            WorkbenchState {
                runs: vec![record("exited 2", 3)],
                ..Default::default()
            },
            "build failed",
            Tone::Coral,
        ),
        (
            WorkbenchState {
                owned: OwnedRun::Building,
                ..Default::default()
            },
            "building",
            Tone::Amber,
        ),
        (
            WorkbenchState {
                owned: OwnedRun::Installing,
                ..Default::default()
            },
            "installing packages",
            Tone::Amber,
        ),
    ]
}

#[test]
fn the_build_status_reads_built_not_built_yet_or_build_failed() {
    for (state, label, tone) in build_states() {
        let node = state.build_status(NOW);
        assert_eq!((node.label.as_str(), node.tone), (label, tone), "{label}");
    }
}

/// Which stop control the launch bar shows, and whether Cmd-. acts (#178):
/// `(Stop owned run shown, Close simulation shown, Cmd-. stops)`.
fn stop_controls(state: &WorkbenchState) -> (bool, bool, bool) {
    (
        state.stop_owned_run_shown(),
        state.can_close_simulation(),
        state.shortcut_stops(),
    )
}

#[test]
fn stop_owned_run_is_for_an_owned_operation_and_close_simulation_for_an_open_simulation() {
    // No simulation and no run: neither control, and Cmd-. does nothing.
    assert_eq!(
        stop_controls(&WorkbenchState::default()),
        (false, false, false)
    );
    // Right after Open simulation…: Close simulation only.
    let opened = simulation(World::Paused, 1, 0, 0);
    assert_eq!(stop_controls(&opened), (false, true, false));
    // The configured run started and no program is owned: Close
    // simulation stays, and Cmd-. still closes the started run (#259).
    let mut started = simulation(World::Running, 1, 5, 5);
    started.scene.as_mut().unwrap()["world"]["state"] = json!("running");
    started.scene.as_mut().unwrap()["programs_stopped"] = json!(false);
    assert_eq!(stop_controls(&started), (false, true, true));
    // A program beside it: Stop owned run stops the program alone.
    let beside = WorkbenchState {
        owned: OwnedRun::Running,
        ..started.clone()
    };
    assert_eq!(stop_controls(&beside), (true, false, true));
    // After Reset world…: paused at time zero with its programs stopped,
    // the simulation is open and not started again.
    let mut reset = simulation(
        World::Running
            .apply(WorldInput::Requested(WorldOperation::Reset))
            .apply(WorldInput::Completed {
                operation: WorldOperation::Reset,
                paused: true,
                time_zero: true,
                generation_advanced: true,
            }),
        2,
        0,
        0,
    );
    assert_eq!(reset.world, World::Paused);
    assert_eq!(stop_controls(&reset), (false, true, false));
    // A recording keeps the simulation started: Cmd-. closes it.
    reset.scene.as_mut().unwrap()["recording"]["active"] = json!(true);
    assert_eq!(stop_controls(&reset), (false, true, true));
    // A program run without a simulation: Stop owned run only.
    assert_eq!(stop_controls(&live(OwnedRun::Running)), (true, false, true));
}

#[test]
fn cmd_period_stops_a_started_run_while_a_past_run_is_selected() {
    let past = Some("run-1".to_owned());
    let mut started = simulation(World::Running, 1, 5, 5);
    started.scene.as_mut().unwrap()["world"]["state"] = json!("running");
    started.scene.as_mut().unwrap()["programs_stopped"] = json!(false);
    started.historical = past.clone();
    assert!(started.shortcut_stops());
    // An unstarted simulation stays open, past run selected or not.
    let mut opened = simulation(World::Paused, 1, 0, 0);
    opened.historical = past;
    assert!(!opened.shortcut_stops());
    // A selected past run keeps Close simulation and hides Stop owned run.
    assert_eq!(stop_controls(&opened), (false, true, false));
}

/// A v3 `obstacles.sim.yaml` reads `obstacles` like v2 `obstacles.json`, in
/// the window phrase and the Runs table, not `obstacles.sim` (#367).
#[test]
fn a_sim_yaml_configuration_reads_like_its_json_twin() {
    for path in ["/ws/worlds/obstacles.json", "/ws/worlds/obstacles.sim.yaml"] {
        let mut state = simulation(World::Starting, 1, 0, 0);
        state.runs[0]["configuration"] = json!(path);
        assert_eq!(phrase(&state).0, "opening obstacles", "{path}");
        assert_eq!(state.run_rows()[0].program, "obstacles", "{path}");
    }
}
