use rosm_workbench::{
    backend::{Controller, Startup},
    state::WorkbenchState,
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
    for index in 0..1000 {
        state.append_log(format!("{index}:{}", "x".repeat(3000)));
    }
    assert_eq!(state.log.len(), 240);
    assert_eq!(state.log_dropped, 760);
    assert!(state.log.iter().all(|line| line.chars().count() <= 2000));
}
