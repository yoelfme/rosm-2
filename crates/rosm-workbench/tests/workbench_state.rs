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

#[test]
fn a_reset_invalidates_pixels_and_rejects_late_producer_frames() {
    use rosm_runtime::protocol::RunIdentity;
    use rosm_scene::{FrameDescriptor, OwnedFrame};
    let frame = |generation, sequence| OwnedFrame {
        descriptor: FrameDescriptor {
            version: 1,
            slot: 0,
            lease: 1,
            sequence,
            run_generation: generation,
            size_generation: 1,
            width: 1,
            height: 1,
            stride: 4,
            length: 4,
            format: "BGRA8".into(),
            color_space: "sRGB".into(),
            alpha: "opaque".into(),
            capture_ns: 1,
            dropped: 0,
        },
        pixels: vec![0, 0, 0, 255],
    };
    let mut old = Identity {
        context_id: "scene-context".into(),
        context_generation: 1,
        run: Some(RunIdentity {
            id: "simulation".into(),
            generation: 1,
        }),
    };
    let mut state = WorkbenchState::default();
    state.begin_scene(old.clone());
    state.accept_frame(&old, frame(1, 9));
    assert!(state.frame.is_some());
    state.invalidate_scene();
    state.accept_frame(&old, frame(1, 10));
    assert!(state.frame.is_none());
    let previous = old.clone();
    old.run.as_mut().unwrap().generation = 2;
    state.begin_scene(old.clone());
    state.accept_frame(&previous, frame(1, 11));
    assert!(state.frame.is_none());
    state.accept_frame(&old, frame(2, 1));
    assert_eq!(state.frame_descriptor.as_ref().unwrap().sequence, 1);
    state.accept_frame(&old, frame(2, 1));
    assert_eq!(state.frame_descriptor.as_ref().unwrap().sequence, 1);
}

#[test]
fn confirmed_native_reset_enables_explicit_restart_without_a_recorder_stopped_field() {
    // Relevant public fields from workbench-simulation-final-03/reset.json.
    // The coordinator's Reset result declares recording.active, unlike Observe's
    // additional recorder_stopped field. No frame or graph establishes ownership.
    let state = WorkbenchState {
        owned_active: true,
        world_state: "paused".into(),
        scene: Some(json!({
            "programs_stopped": true,
            "world": {"state": "paused", "simulation_ns": 0},
            "recording": {"active": false, "generation": 2, "bag": null,
                "historical_bag": {"generation": 1, "historical": true}, "topics": ["/clock"]}
        })),
        ..Default::default()
    };
    assert!(state.can_start_simulation());
}

#[test]
fn restart_stays_disabled_without_confirmed_owned_stopped_execution() {
    let paused = WorkbenchState {
        owned_active: true,
        world_state: "paused".into(),
        scene: Some(
            json!({"programs_stopped": true, "world": {"state": "paused"},
            "recording": {"active": false}}),
        ),
        ..Default::default()
    };
    assert!(paused.can_start_simulation());
    let mut state = paused.clone();
    state.owned_active = false;
    assert!(!state.can_start_simulation());
    let mut state = paused.clone();
    state.show_history("prior-run");
    assert!(!state.can_start_simulation());
    for status in [
        "running",
        "unknown",
        "start requested; awaiting observed completion",
    ] {
        let mut state = paused.clone();
        state.world_state = status.into();
        assert!(!state.can_start_simulation(), "{status}");
    }
    for scene in [
        None,
        Some(json!({})),
        Some(
            json!({"programs_stopped": true, "world": {"state": "unknown"}, "recording": {"active": false}}),
        ),
        Some(
            json!({"programs_stopped": false, "world": {"state": "paused"}, "recording": {"active": false}}),
        ),
        Some(
            json!({"programs_stopped": true, "world": {"state": "paused"}, "recording": {"active": true}}),
        ),
        Some(
            json!({"programs_stopped": true, "recorder_stopped": true, "world": {"state": "paused"}}),
        ),
    ] {
        let mut state = paused.clone();
        state.scene = scene;
        assert!(!state.can_start_simulation(), "{:?}", state.scene);
    }
}
