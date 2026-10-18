use rosm_runtime::protocol::Identity;
use rosm_workbench::state::{View, WorkbenchState};
use serde_json::json;

#[test]
fn disconnected_and_historical_contexts_cannot_present_live_graph() {
    let mut state = WorkbenchState::default();
    let id = Identity {
        context_id: "actual-context".into(),
        context_generation: 2,
        run: None,
    };
    state.connect(id.clone());
    state.observe(&id, json!({"nodes":[{"name":"external"}]}));
    assert!(state.graph.is_some());
    let mut stale = id.clone();
    stale.context_generation = 1;
    state.observe(&stale, json!({"nodes":[{"name":"obsolete"}]}));
    assert_eq!(
        state.graph.as_ref().unwrap()["nodes"][0]["name"],
        "external"
    );
    state.disconnect("worker exited");
    assert!(state.graph.is_none());
    state.observe(&id, json!({"nodes":[]}));
    assert!(state.graph.is_none());
    state.show_history("run-previous");
    assert_eq!(state.view, View::Runs);
    assert_eq!(state.historical.as_deref(), Some("run-previous"));
    assert!(!state.can_stop());
}
