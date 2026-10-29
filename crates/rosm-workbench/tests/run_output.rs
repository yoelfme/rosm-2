// The run output journal (#153, spec #142 user stories 88 to 99). Every
// row is read through the workbench state, the seam the window reads.
use rosm_runtime::protocol::{RosLog, RunIdentity};
use rosm_workbench::layout::OutputTab;
use rosm_workbench::state::{OutputSource, Severity, Tone, WorkbenchState};

/// The live owned run `drive`, run 1 at generation 2, with no simulation.
fn live() -> WorkbenchState {
    WorkbenchState {
        entrypoint: Some("/ws/src/demo/drive.py".into()),
        live_run: Some(RunIdentity {
            id: "run-300-3".into(),
            generation: 2,
        }),
        ..Default::default()
    }
}

/// The rows of a tab as (stamp prefix, source, node, severity, text).
fn rows(state: &WorkbenchState, tab: OutputTab, filter: &str) -> Vec<(String, String, String)> {
    state
        .journal(tab, filter)
        .into_iter()
        .map(|line| {
            (
                line.source.word().to_owned(),
                line.node.clone(),
                format!("{} {}", line.severity.word(), line.text),
            )
        })
        .collect()
}

#[test]
fn a_stdout_line_and_a_workbench_line_each_land_in_their_tab() {
    let mut state = live();
    state.append_program(OutputSource::Stdout, "hello from drive\n");
    state.append_workbench(
        "build",
        Severity::Info,
        "Build evidence: /ws/.rosm/runs/build-1",
    );

    assert_eq!(
        rows(&state, OutputTab::Program, ""),
        [(
            "stdout".into(),
            "drive.py".into(),
            "out hello from drive".into()
        )]
    );
    assert_eq!(
        rows(&state, OutputTab::Workbench, ""),
        [(
            "workbench".into(),
            "build".into(),
            "INFO Build evidence: /ws/.rosm/runs/build-1".into()
        )]
    );
    assert!(state.journal(OutputTab::Rosout, "").is_empty());
    assert!(state.journal(OutputTab::Simulation, "").is_empty());
    // Each line is kept under the live run, with a wall stamp when no
    // simulation is open.
    for line in state.journal(OutputTab::Program, "") {
        assert_eq!(line.run.as_deref(), Some("run-300-3"));
        assert_eq!(line.generation, Some(2));
        assert!(line.stamp.starts_with("wall "), "{}", line.stamp);
    }
}

#[test]
fn stderr_severity_follows_the_ros_level_and_is_an_error_otherwise() {
    let mut state = live();
    state.append_program(
        OutputSource::Stderr,
        "[INFO] [1.0] [drive]: ready\n[WARN] [2.0] [drive]: slow\nTraceback (most recent call last):\n",
    );
    let severities: Vec<(Severity, Tone)> = state
        .journal(OutputTab::Program, "")
        .into_iter()
        .map(|line| (line.severity, line.severity.tone()))
        .collect();
    assert_eq!(
        severities,
        [
            (Severity::Info, Tone::Muted),
            (Severity::Warn, Tone::Amber),
            (Severity::Error, Tone::Coral),
        ]
    );
    assert_eq!(
        state.journal(OutputTab::Program, "")[0].source.word(),
        "stderr"
    );
}

#[test]
fn a_launch_line_names_its_process() {
    let mut state = live();
    state.append_program(
        OutputSource::Stdout,
        "[talker-1] [INFO] [1.0] [talker]: hi\n",
    );
    let line = &state.journal(OutputTab::Program, "")[0];
    assert_eq!(line.node, "talker");
    assert_eq!(line.text, "[talker-1] [INFO] [1.0] [talker]: hi");
}

#[test]
fn the_filter_matches_severity_node_and_text() {
    let mut state = live();
    state.append_program(
        OutputSource::Stdout,
        "[talker-1] chatter\n[listener-1] heard\n",
    );
    state.append_program(OutputSource::Stderr, "[WARN] [1.0] [drive]: slow\n");
    let texts = |filter: &str| -> Vec<String> {
        state
            .journal(OutputTab::Program, filter)
            .into_iter()
            .map(|line| line.text.clone())
            .collect()
    };
    assert_eq!(texts("warn"), ["[WARN] [1.0] [drive]: slow"]);
    assert_eq!(texts("listener"), ["[listener-1] heard"]);
    assert_eq!(texts("CHATTER"), ["[talker-1] chatter"]);
    assert_eq!(texts("").len(), 3);
    assert!(texts("absent").is_empty());
}

#[test]
fn original_text_is_kept_verbatim() {
    let mut state = live();
    let long = format!("  tabs\tand trailing   {}", "x".repeat(5000));
    state.append_program(OutputSource::Stderr, &format!("{long}\n"));
    state.append_workbench("observer", Severity::Error, "Error: — “quoted” ·");
    assert_eq!(state.journal(OutputTab::Program, "")[0].text, long);
    assert_eq!(
        state.journal(OutputTab::Workbench, "")[0].text,
        "Error: — “quoted” ·"
    );
}

#[test]
fn a_line_written_while_a_simulation_is_open_has_the_sim_stamp() {
    let mut state = WorkbenchState {
        world: rosm_workbench::state::World::Running,
        scene: Some(serde_json::json!({
            "world": {"state": "running", "simulation_ns": 12_300_000_000u64, "last_clock_observed_ns": 12_400_000_000u64},
        })),
        ..live()
    };
    state.append_workbench("scene", Severity::Info, "attached");
    assert_eq!(state.journal(OutputTab::Workbench, "")[0].stamp, "12.300 s");
}

/// Two earlier owned runs and a build, newest first like the records.
fn with_earlier_runs() -> WorkbenchState {
    let record = |id: &str, kind: &str, generation: u64| {
        serde_json::json!({"id": id, "kind": kind, "status": "exited 0",
            "identity": {"run": {"id": id, "generation": generation}}})
    };
    WorkbenchState {
        runs: vec![
            record("run-300-3", "run", 2),
            record("run-200-2", "run", 1),
            record("build-150-1", "build", 1),
            record("run-100-1", "run", 1),
        ],
        ..live()
    }
}

#[test]
fn the_run_selector_names_the_current_run_and_the_earlier_ones_historical() {
    let state = with_earlier_runs();
    assert_eq!(state.journal_selector(), "Run 3, generation 2, current");
    assert_eq!(
        state.journal_note().as_deref(),
        Some("runs 1 and 2 historical")
    );
    let labels: Vec<(Option<String>, String)> = state.journal_runs();
    assert_eq!(
        labels,
        [
            (None, "Run 3, generation 2, current".to_owned()),
            (
                Some("run-200-2".to_owned()),
                "Run 2, generation 1, historical".to_owned()
            ),
            (
                Some("run-100-1".to_owned()),
                "Run 1, generation 1, historical".to_owned()
            ),
        ]
    );
    let idle = WorkbenchState {
        live_run: None,
        runs: state.runs[1..].to_vec(),
        ..Default::default()
    };
    assert_eq!(idle.journal_selector(), "No owned run active");
    assert_eq!(
        idle.journal_note().as_deref(),
        Some("runs 1 and 2 historical")
    );
}

/// Source, severity, text, run id and generation of one line.
type Row<'a> = (&'a str, &'a str, &'a str, Option<&'a str>, Option<u64>);

#[test]
fn selecting_an_earlier_run_shows_its_journal_from_its_record_labelled_historical() {
    let mut state = with_earlier_runs();
    state.append_program(OutputSource::Stdout, "live line\n");
    // The backend reads the record's stdout and stderr and hands them over.
    state.show_journal(
        Some("run-200-2".into()),
        "old out\n",
        "[ERROR] [1.0] [drive]: old failure\n",
    );
    assert_eq!(state.journal_selector(), "Run 2, generation 1, historical");
    let lines = state.journal(OutputTab::Program, "");
    let rows: Vec<Row> = lines
        .iter()
        .map(|line| {
            (
                line.source.word(),
                line.severity.word(),
                line.text.as_str(),
                line.run.as_deref(),
                line.generation,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("stdout", "out", "old out", Some("run-200-2"), Some(1)),
            (
                "stderr",
                "ERROR",
                "[ERROR] [1.0] [drive]: old failure",
                Some("run-200-2"),
                Some(1)
            ),
        ]
    );
    // Back to the current run: the session journal again.
    state.show_journal(None, "", "");
    assert_eq!(state.journal_selector(), "Run 3, generation 2, current");
    assert_eq!(state.journal(OutputTab::Program, "")[0].text, "live line");
}

#[test]
fn after_a_restart_the_build_status_comes_from_the_last_build_record() {
    // F8 (#150): the window restarted, so no build is loaded, but the last
    // build record says it succeeded 12 s ago.
    let now = 1_000_000_000_000u64;
    let state = WorkbenchState {
        build_ready: false,
        runs: vec![
            serde_json::json!({"id":"build-1","kind":"build","status":"exited 0",
            "finished_at_unix_ns": now - 12_000_000_000}),
        ],
        ..Default::default()
    };
    assert_eq!(state.build_status(now).label, "built 12 s ago");
}

/// A helper's log lines (#201) are Simulation lines under the helper's
/// label, severity from a leading ROS level; the journal row of
/// `docs/development/workbench.md` states that rule.
#[test]
fn a_helper_log_line_takes_its_severity_from_the_ros_level_as_the_document_states() {
    let mut state = WorkbenchState::default();
    state.append_simulation_from(
        "simulation-500-4",
        Some(1),
        "rsp-g1",
        "[ERROR] no urdf\n[WARN] slow\nready\n",
    );
    let rows: Vec<_> = state
        .journal(OutputTab::Simulation, "")
        .into_iter()
        .map(|line| (line.node.clone(), line.severity.word(), line.text.clone()))
        .collect();
    assert_eq!(
        rows,
        [
            ("rsp-g1".to_owned(), "ERROR", "[ERROR] no urdf".to_owned()),
            ("rsp-g1".to_owned(), "WARN", "[WARN] slow".to_owned()),
            ("rsp-g1".to_owned(), "INFO", "ready".to_owned()),
        ]
    );
    let document = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md"),
    )
    .unwrap();
    let row = document
        .lines()
        .find(|line| line.starts_with("| simulation | Simulation |"))
        .expect("the Simulation journal row");
    assert!(row.contains("`coordinator/processes/{name}-g{generation}/`"));
    assert!(row.contains(
        "severity `ERROR` for a leading `[ERROR]`, `WARN` for `[WARN]`, `INFO` otherwise"
    ));
}

#[test]
fn a_backend_stderr_line_reaches_the_simulation_tab_verbatim_under_the_simulation_run() {
    // #155: the simulator backend's stderr is a Simulation line kept under
    // the simulation's run, whether or not an owned program runs.
    let mut state = WorkbenchState::default();
    state.append_simulation(
        "simulation-500-4",
        Some(3),
        "[Err] [Server.cc:12] render engine failed to initialize\n[Wrn] slow\n[Msg] shutting down, 0 iterations\n",
    );
    let rows: Vec<_> = state
        .journal(OutputTab::Simulation, "")
        .into_iter()
        .map(|line| {
            (
                line.source.word(),
                line.node.as_str(),
                line.severity.word(),
                line.text.as_str(),
                line.run.as_deref(),
                line.generation,
            )
        })
        .collect();
    let run = Some("simulation-500-4");
    assert_eq!(
        rows,
        [
            (
                "simulation",
                "backend",
                "ERROR",
                "[Err] [Server.cc:12] render engine failed to initialize",
                run,
                Some(3)
            ),
            ("simulation", "backend", "WARN", "[Wrn] slow", run, Some(3)),
            (
                "simulation",
                "backend",
                "INFO",
                "[Msg] shutting down, 0 iterations",
                run,
                Some(3)
            ),
        ]
    );
    assert!(state.journal(OutputTab::Program, "").is_empty());
    assert!(state.journal(OutputTab::Workbench, "").is_empty());
}

/// A `/rosout` message from the observer (#154).
fn rosout(node: &str, severity: &str, text: &str) -> RosLog {
    RosLog {
        stamp_ns: 12_300_000_000,
        node: node.into(),
        severity: severity.into(),
        text: text.into(),
        dropped: 0,
    }
}

#[test]
fn a_rosout_line_lands_in_the_rosout_tab_under_the_live_run() {
    let mut state = live();
    state.append_rosout(&rosout("turtlesim", "WARN", "Oh no! I hit the wall!"));
    state.append_rosout(&rosout("drive", "FATAL", "lost the turtle"));
    state.append_rosout(&rosout("drive", "DEBUG", "tick"));

    assert_eq!(
        rows(&state, OutputTab::Rosout, ""),
        [
            (
                "rosout".into(),
                "turtlesim".into(),
                "WARN Oh no! I hit the wall!".into()
            ),
            (
                "rosout".into(),
                "drive".into(),
                "ERROR lost the turtle".into()
            ),
            ("rosout".into(), "drive".into(), "INFO tick".into()),
        ]
    );
    assert!(state.journal(OutputTab::Program, "").is_empty());
    let line = &state.journal(OutputTab::Rosout, "")[0];
    assert_eq!(line.run.as_deref(), Some("run-300-3"));
    assert_eq!(line.generation, Some(2));
}

#[test]
fn skipped_rosout_messages_are_counted_in_the_workbench_tab() {
    let mut state = live();
    state.append_rosout(&RosLog {
        dropped: 50,
        ..rosout("talker", "INFO", "hello")
    });
    assert_eq!(rows(&state, OutputTab::Rosout, "").len(), 1);
    assert_eq!(
        rows(&state, OutputTab::Workbench, ""),
        [(
            "workbench".into(),
            "observer".into(),
            "WARN 50 /rosout messages skipped, more than 100 a second".into()
        )]
    );
}
