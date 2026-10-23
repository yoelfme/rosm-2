//! Failure owners (#158, spec #142 user stories 103 to 109). Each case is
//! read through the workbench state from discovery, process state and the
//! program's or backend's own text. No test writes a source file, so no
//! case can come from one.
use rosm_runtime::protocol::{RosLog, RunIdentity};
use rosm_workbench::state::{FailureCase, OwnedRun, WorkbenchState};
use serde_json::{Value, json};

fn endpoint(node: &str) -> Value {
    json!({"node": node, "namespace": "/"})
}

/// The live owned run `drive`, its node `/drive` and the graph discovery
/// reported: `/drive` publishes only ROS's own topics, and `/scan` has an
/// external publisher and no subscriber.
fn running(drive_subscribes: bool) -> WorkbenchState {
    let drive_subs = if drive_subscribes {
        vec![endpoint("drive")]
    } else {
        vec![]
    };
    WorkbenchState {
        owned: OwnedRun::Running,
        live_run: Some(RunIdentity {
            id: "run-300-3".into(),
            generation: 2,
        }),
        program_nodes: vec!["/drive".into()],
        graph: Some(json!({
            "nodes": [
                {"name": "drive", "namespace": "/"},
                {"name": "lidar", "namespace": "/"}
            ],
            "topics": [
                {"name": "/rosout", "types": ["rcl_interfaces/msg/Log"],
                 "publishers": [endpoint("drive"), endpoint("lidar")], "subscribers": []},
                {"name": "/parameter_events", "types": ["rcl_interfaces/msg/ParameterEvent"],
                 "publishers": [endpoint("drive")], "subscribers": []},
                {"name": "/scan", "types": ["sensor_msgs/msg/LaserScan"],
                 "publishers": [endpoint("lidar")], "subscribers": drive_subs}
            ]
        })),
        ..Default::default()
    }
}

fn rosout(node: &str, text: &str) -> RosLog {
    RosLog {
        stamp_ns: 1,
        node: node.into(),
        severity: "INFO".into(),
        text: text.into(),
        dropped: 0,
    }
}

fn evidence(case: &FailureCase) -> Vec<(&str, &str)> {
    case.evidence
        .iter()
        .map(|(source, text)| (*source, text.as_str()))
        .collect()
}

fn actions(case: &FailureCase) -> Vec<String> {
    case.actions.iter().map(|action| action.label()).collect()
}

#[test]
fn node_has_no_subscriptions_comes_from_discovery_counts_and_a_rosout_line() {
    let mut state = running(false);
    state.append_rosout(&rosout("lidar", "scanning"));
    state.append_rosout(&rosout("drive", "ready, waiting for first /scan message"));
    let failures = state.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    let case = &failures[0];
    assert_eq!(case.owner, "Owner: the program");
    assert_eq!(case.title, "Node has no subscriptions");
    assert_eq!(
        evidence(case),
        [
            ("discovery", "/drive: 0 subscriptions, 0 publishers"),
            ("discovery", "/scan: 1 external publisher, 0 subscribers"),
            ("/rosout", "ready, waiting for first /scan message"),
        ]
    );
    assert_eq!(actions(case), ["Open in editor", "Inspect node"]);
}

#[test]
fn a_node_with_a_subscription_or_unreported_endpoints_is_no_failure() {
    assert!(running(true).failures().is_empty());
    let mut unreported = running(false);
    unreported.graph.as_mut().unwrap()["topics"][2]
        .as_object_mut()
        .unwrap()
        .remove("subscribers");
    assert!(unreported.failures().is_empty(), "a missing list is not 0");
    let mut starting = running(false);
    starting.owned = OwnedRun::Starting;
    assert!(starting.failures().is_empty());
}

const TRACEBACK: &str = "Traceback (most recent call last):
  File \"/ws/src/demo/demo/drive.py\", line 182, in _publish_velocity
    self.publisher.publish(twist)
AttributeError: 'ellipsis' object has no attribute 'publish'
";

/// Run `run-300-3` printed `stderr` and exited with `exit` while `/drive`
/// was its node; discovery no longer lists `/drive`.
fn exited(exit: i32, stop_requested: bool, stderr: &str) -> WorkbenchState {
    let mut state = running(false);
    state.append_program(rosm_workbench::state::OutputSource::Stdout, "started\n");
    state.append_program(rosm_workbench::state::OutputSource::Stderr, stderr);
    // What the backend does when the run ends.
    state.live_run = None;
    state.ended_run_nodes = std::mem::take(&mut state.program_nodes);
    state.runs.insert(
        0,
        json!({"id": "run-300-3", "kind": "run", "finished_at_unix_ns": FINISHED_NS}),
    );
    state.owned = OwnedRun::Finished {
        kind: "run".into(),
        exit: Some(exit),
        stop_requested,
    };
    state.graph = Some(json!({
        "nodes": [{"name": "lidar", "namespace": "/"}],
        "topics": []
    }));
    state
}
const FINISHED_NS: u64 = 1_700_000_000_000_000_000;

#[test]
fn program_exited_with_an_error_comes_from_the_exit_status_and_stderr() {
    let state = exited(1, false, TRACEBACK);
    let failures = state.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    let case = &failures[0];
    assert_eq!(case.owner, "Owner: the program");
    assert_eq!(case.title, "Program exited with an error");
    let at = rosm_workbench::views::wall_time(FINISHED_NS);
    assert_eq!(
        evidence(case),
        [
            (
                "process",
                format!("run-300-3 exited, code 1, at wall {at}").as_str()
            ),
            ("discovery", "/drive gone from the graph"),
        ]
    );
    let (heading, lines) = case.verbatim.clone().unwrap();
    assert_eq!(heading, "program stderr, run-300-3, verbatim");
    assert_eq!(lines.join("\n") + "\n", TRACEBACK);
    assert_eq!(actions(case), ["Open drive.py:182 in editor"]);
    assert_eq!(
        case.actions[0],
        rosm_workbench::state::FailureAction::OpenAt {
            path: "/ws/src/demo/demo/drive.py".into(),
            line: 182
        }
    );
}

#[test]
fn open_file_and_line_appears_only_when_the_traceback_names_them() {
    let state = exited(1, false, "Segmentation fault: drive.py line 182 maybe\n");
    let failures = state.failures();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].actions.is_empty(), "{:?}", failures[0].actions);
}

#[test]
fn a_crash_and_a_missing_subscription_never_merge() {
    let crash = exited(1, false, TRACEBACK);
    let case = &crash.failures()[0];
    assert!(
        case.evidence
            .iter()
            .all(|(source, text)| *source != "/rosout" && !text.contains("subscriptions"))
    );
    let silent = &running(false).failures()[0];
    assert!(
        silent
            .evidence
            .iter()
            .all(|(source, _)| *source != "process")
    );
    assert!(silent.verbatim.is_none());
    // A clean exit or a stop the owner asked for is no failure.
    assert!(exited(0, false, "").failures().is_empty());
    assert!(exited(1, true, TRACEBACK).failures().is_empty());
}

/// A simulation whose backend printed two stderr lines and exited 1 before
/// any world observation, so `/clock` was never published.
fn open_failed(state: &mut WorkbenchState) {
    state.world = rosm_workbench::state::World::Starting;
    state.append_simulation(
        "simulation-9",
        None,
        "[Err] render engine failed to initialize: no display\n[Msg] shutting down, 0 iterations\n",
    );
    state.note_backend_exit("simulation-9", Some(1), FINISHED_NS);
    state.world = rosm_workbench::state::World::Stopped;
    state
        .runs
        .push(json!({"id": "simulation-9", "kind": "simulation", "configuration": "/ws/sim.json"}));
}

#[test]
fn simulation_failed_to_open_comes_from_the_backend_exit_and_no_clock() {
    let mut state = WorkbenchState::default();
    open_failed(&mut state);
    let failures = state.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    let case = &failures[0];
    assert_eq!(case.owner, "Owner: ROSM-2");
    assert_eq!(case.title, "Simulation failed to open");
    let at = rosm_workbench::views::wall_time(FINISHED_NS);
    assert_eq!(
        evidence(case),
        [
            (
                "process",
                format!("backend exited, code 1, at wall {at}").as_str()
            ),
            ("simulation", "/clock never published"),
            ("process", "program not started"),
            ("simulation", "Scene: No simulation open"),
        ]
    );
    assert_eq!(
        case.verbatim,
        Some((
            "backend stderr, verbatim".into(),
            vec![
                "[Err] render engine failed to initialize: no display".into(),
                "[Msg] shutting down, 0 iterations".into()
            ]
        ))
    );
    assert_eq!(actions(case), ["Retry open", "Simulation output"]);
    assert_eq!(
        case.actions[0],
        rosm_workbench::state::FailureAction::RetryOpen("/ws/sim.json".into())
    );
}

#[test]
fn a_backend_that_exits_after_the_world_was_observed_did_not_fail_to_open() {
    let mut state = WorkbenchState {
        world: rosm_workbench::state::World::Running,
        ..Default::default()
    };
    state.note_backend_exit("simulation-9", Some(1), FINISHED_NS);
    assert!(state.failures().is_empty());
}

#[test]
fn a_runtime_error_and_a_backend_failure_show_two_owner_lines() {
    let mut state = exited(1, false, TRACEBACK);
    open_failed(&mut state);
    let owners: Vec<_> = state.failures().iter().map(|case| case.owner).collect();
    assert_eq!(owners, ["Owner: the program", "Owner: ROSM-2"]);
}

#[test]
fn a_backend_that_reports_its_stop_before_it_exits_still_failed_to_open() {
    // The coordinator sends invalidated and stopped, then its process exits.
    let mut state = WorkbenchState {
        world: rosm_workbench::state::World::Starting,
        ..Default::default()
    };
    state.note_backend_exit("simulation-9", None, FINISHED_NS);
    state.world = rosm_workbench::state::World::Stopped;
    state.note_backend_exit("simulation-9", Some(1), FINISHED_NS);
    let failures = state.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].evidence[0]
            .1
            .starts_with("backend exited, code 1, at wall "),
        "{:?}",
        failures[0].evidence
    );
}
