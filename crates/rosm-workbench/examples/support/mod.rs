use rosm_workbench::{
    backend::{Command, Controller},
    state::WorkbenchState,
};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// Graph is an explicit observation, so a validation wait must keep requesting it.
/// The receipt distinguishes native discovery delay from a cached UI snapshot.
pub fn wait_for_graph(
    controller: &Controller,
    output: &Path,
    name: &str,
    budget: Duration,
    check: impl Fn(&WorkbenchState) -> bool,
) -> WorkbenchState {
    let started = Instant::now();
    let mut requests_submitted = 0;
    loop {
        controller.send(Command::Graph);
        requests_submitted += 1;
        thread::sleep(Duration::from_millis(250));
        let snapshot = controller.snapshot();
        let matched = check(&snapshot);
        if matched || started.elapsed() >= budget {
            fs::write(output.join(format!("{name}-discovery.json")), serde_json::to_vec_pretty(
                &serde_json::json!({"matched": matched, "elapsed_ms": started.elapsed().as_millis(),
                    "budget_ms": budget.as_millis(), "requests_submitted": requests_submitted,
                    "snapshot": snapshot})
            ).unwrap()).unwrap();
            assert!(
                matched,
                "{name}: native discovery exceeded the recorded validation budget: {:?}",
                snapshot.diagnostic
            );
            return snapshot;
        }
    }
}
