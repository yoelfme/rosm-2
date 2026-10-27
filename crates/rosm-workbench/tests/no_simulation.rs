//! No-simulation state end to end (#159): without a simulation the clock is
//! absent and every rate the window shows says it is wall-clock.
// Each test sets the few state fields a worker would have published.
#![allow(clippy::field_reassign_with_default)]
use rosm_workbench::state::WorkbenchState;
use serde_json::json;

#[test]
fn with_no_simulation_the_clock_is_absent_and_every_rate_is_labelled_wall_clock() {
    let mut state = WorkbenchState::default();
    let pose = json!({"name": "/turtle1/pose", "types": ["turtlesim/msg/Pose"],
        "publishers": [{"node": "turtlesim", "namespace": "/",
            "type": "turtlesim/msg/Pose",
            "qos": {"reliability": "RELIABLE", "durability": "VOLATILE"}}]});
    state.graph =
        Some(json!({"nodes": [{"name": "turtlesim", "namespace": "/"}], "topics": [pose.clone()]}));
    // Without a simulation nothing publishes `/clock`, so the observer
    // measures against wall time.
    state.sample = Some(
        json!({"topic": "/turtle1/pose", "type": "turtlesim/msg/Pose",
        "value": {"x": 5.5}, "rate": {"hz": 62.0, "clock": "wall", "preview_hz": 31.0}}),
    );
    assert!(!state.simulation_open());
    assert_eq!(state.clock(), None);

    assert_eq!(state.topic_word(&pose), "62 Hz wall-clock");
    let inspector = state.topic_inspector(&pose);
    assert_eq!(
        inspector.status,
        "Publishing at 62 Hz wall-clock, live sample"
    );
    let rate = inspector
        .sections
        .iter()
        .flat_map(|section| &section.rows)
        .find(|(key, _)| key == "Rate")
        .map(|(_, value)| value.as_str());
    assert_eq!(rate, Some("62.0 Hz measured wall-clock, 31 Hz preview"));
    // The topic box of the Graph diagram (#167).
    let detail = state
        .diagram(rosm_workbench::views::Scope::AllTopics, 1.)
        .boxes
        .into_iter()
        .find(|b| b.name == "/turtle1/pose")
        .map(|b| (b.short_type, b.detail));
    // The short type apart from the whole rate (#173).
    assert_eq!(
        detail,
        Some((
            Some("Pose".to_owned()),
            "62 Hz wall-clock, no subscriber".to_owned()
        ))
    );
}
