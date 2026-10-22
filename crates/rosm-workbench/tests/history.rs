use rosm_workbench::{
    backend::{Controller, Startup},
    state::{JOURNAL_CAPACITY, Severity, WorkbenchState},
};
use serde_json::json;
use std::{
    fs, thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[test]
fn reopening_interrupted_run_never_recovers_live_authority() {
    let root = std::env::temp_dir().join(format!(
        "rosm-history-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/example")).unwrap();
    fs::write(root.join("src/example/package.xml"),"<package format=\"3\"><name>example</name><version>0.1.0</version><export><build_type>ament_cmake</build_type></export></package>").unwrap();
    fs::create_dir_all(root.join(".rosm/runs/run-1")).unwrap();
    fs::write(
        root.join(".rosm/runs/run-1/workbench-run.json"),
        json!({"id":"run-1","status":"starting","historical":false}).to_string(),
    )
    .unwrap();
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = controller.snapshot();
        if !state.runs.is_empty() {
            assert_eq!(state.runs[0]["status"], "interrupted or outcome unknown");
            assert_eq!(state.runs[0]["historical"], true);
            assert!(!state.can_stop());
            assert!(state.context.is_none());
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn log_preview_is_bounded_without_claiming_full_output() {
    let mut state = WorkbenchState::default();
    let total = JOURNAL_CAPACITY + 500;
    for index in 0..total {
        state.append_workbench(
            "build",
            Severity::Info,
            format!("{index}:{}", "x".repeat(3000)),
        );
    }
    assert_eq!(state.log.len(), JOURNAL_CAPACITY);
    assert_eq!(state.log_dropped, 500);
    // The kept lines are the newest ones, verbatim.
    assert_eq!(
        state.log.back().unwrap().text,
        format!("{}:{}", total - 1, "x".repeat(3000))
    );
}

#[test]
fn reopened_history_is_chronological_across_kinds_and_deterministic_for_unknown_times() {
    let root = std::env::temp_dir().join(format!(
        "rosm-history-order-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/example")).unwrap();
    fs::write(
        root.join("src/example/package.xml"),
        "<package><name>example</name><version>0.1.0</version></package>",
    )
    .unwrap();
    let ids = [
        "run-200-1",
        "simulation-100-1",
        "build-300-1",
        "legacy-z",
        "legacy-a",
        "explicit-old-id",
        "tie-300-2",
    ];
    for id in ids {
        let path = root.join(".rosm/runs").join(id);
        fs::create_dir_all(&path).unwrap();
        let mut record = json!({"id":id,"status":"stopped","historical":true});
        if id == "explicit-old-id" {
            record["started_at_unix_ns"] = json!(400);
        }
        fs::write(path.join("workbench-run.json"), record.to_string()).unwrap();
    }
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let state = controller.snapshot();
        if state.runs.len() == ids.len() {
            let actual: Vec<_> = state
                .runs
                .iter()
                .map(|r| r["id"].as_str().unwrap())
                .collect();
            assert_eq!(
                actual,
                [
                    "explicit-old-id",
                    "build-300-1",
                    "tie-300-2",
                    "run-200-1",
                    "simulation-100-1",
                    "legacy-a",
                    "legacy-z"
                ]
            );
            break;
        }
        assert!(Instant::now() < deadline, "{:?}", state.diagnostic);
        thread::sleep(Duration::from_millis(10));
    }
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "manual bounded snapshot allocation/timing measurement"]
fn snapshot_clone_measurement() {
    let root = std::env::temp_dir().join(format!(
        "rosm-snapshot-measurement-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/example")).unwrap();
    fs::write(
        root.join("src/example/package.xml"),
        "<package><name>example</name><version>0.1.0</version></package>",
    )
    .unwrap();
    for index in 0..100 {
        let path = root.join(".rosm/runs").join(format!("run-{index}-1"));
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("workbench-run.json"),
            json!({"id":format!("run-{index}-1"),"payload":"x".repeat(12000),"status":"stopped"})
                .to_string(),
        )
        .unwrap();
    }
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.snapshot().runs.len() != 100 {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    let started = Instant::now();
    for _ in 0..1200 {
        std::hint::black_box(controller.snapshot());
    }
    println!(
        "full_snapshot: iterations=1200 history_rows=100 payload_bytes=1200000 elapsed_ms={:.3}",
        started.elapsed().as_secs_f64() * 1000.
    );
    let mut cursor = rosm_workbench::backend::StateRevision::default();
    assert!(controller.snapshot_if_changed(&mut cursor).is_some());
    let started = Instant::now();
    let mut copies = 0;
    for _ in 0..1200 {
        if std::hint::black_box(controller.snapshot_if_changed(&mut cursor)).is_some() {
            copies += 1;
        }
    }
    println!(
        "revision_snapshot: iterations=1200 history_rows=100 payload_bytes=1200000 copied_states={copies} elapsed_ms={:.3}",
        started.elapsed().as_secs_f64() * 1000.
    );
    assert_eq!(copies, 0, "an unchanged tick copied presentation state");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}
