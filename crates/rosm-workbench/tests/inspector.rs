//! Inspector v2 (#149): the inspector content is a view model built from
//! state, so what the user reads is tested without the window.
// Each test sets the few state fields a worker would have published.
#![allow(clippy::field_reassign_with_default)]
use rosm_workbench::state::{Inspector, WorkbenchState};
use serde_json::{Value, json};

fn topic(name: &str, kind: &str, durability: &str) -> Value {
    json!({"name": name, "types": [kind], "publishers": [{
        "node": "talker", "namespace": "/", "type": kind,
        "qos": {"reliability": "BEST_EFFORT", "durability": durability}
    }]})
}

fn rows<'a>(inspector: &'a Inspector, heading: &str) -> Vec<(&'a str, &'a str)> {
    inspector
        .sections
        .iter()
        .find(|section| section.heading == heading)
        .unwrap_or_else(|| panic!("no section {heading}"))
        .rows
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect()
}

#[test]
fn qos_fields_the_observer_does_not_report_read_unknown() {
    let state = WorkbenchState::default();
    let inspector = state.topic_inspector(&topic("/chatter", "std_msgs/msg/String", "VOLATILE"));
    assert_eq!(
        rows(&inspector, "QoS of the publisher"),
        [
            ("Reliability", "best effort"),
            ("Durability", "volatile"),
            ("History", "unknown"),
            ("Depth", "unknown"),
        ]
    );
}

#[test]
fn a_topic_without_type_support_reads_listed_not_decoded() {
    let mut state = WorkbenchState::default();
    state.diagnostic = Some(
        "Sample /my_robot/status (my_robot_msgs/msg/Status): failure: \
         {\"diagnostic\":\"type_support_unavailable: my_robot_msgs\"}"
            .into(),
    );
    let inspector = state.topic_inspector(&topic(
        "/my_robot/status",
        "my_robot_msgs/msg/Status",
        "VOLATILE",
    ));
    assert_eq!(
        inspector.status,
        "Type support unavailable, listed, not decoded"
    );
    assert_eq!(inspector.tone, rosm_workbench::state::Tone::Amber);
}

#[test]
fn retained_log_clock_and_live_topics_read_their_phrases() {
    let mut state = WorkbenchState::default();
    let status = |state: &WorkbenchState, topic: Value| state.topic_inspector(&topic).status;
    assert_eq!(
        status(
            &state,
            topic("/tf_static", "tf2_msgs/msg/TFMessage", "TRANSIENT_LOCAL")
        ),
        "Retained snapshot"
    );
    assert_eq!(
        status(
            &state,
            topic("/rosout", "rcl_interfaces/msg/Log", "TRANSIENT_LOCAL")
        ),
        "Log stream, silence is normal"
    );
    assert_eq!(
        status(
            &state,
            topic(
                "/parameter_events",
                "rcl_interfaces/msg/ParameterEvent",
                "VOLATILE"
            )
        ),
        "Event stream, not a snapshot"
    );
    assert_eq!(
        status(
            &state,
            topic("/clock", "rosgraph_msgs/msg/Clock", "VOLATILE")
        ),
        "Advancing"
    );
    state.sample = Some(json!({"topic": "/chatter", "type": "std_msgs/msg/String",
        "value": {"data": "hello"}}));
    assert_eq!(
        status(&state, topic("/chatter", "std_msgs/msg/String", "VOLATILE")),
        "Publishing, live sample"
    );
}

#[test]
fn endpoints_and_latest_message_read_as_rows_not_a_dump() {
    let mut state = WorkbenchState::default();
    state.launch_nodes = vec![("talker".into(), Some("/talker".into()))];
    state.sample = Some(
        json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
        "value": {"header": {"stamp": {"sec": 12, "nanosec": 400000000}, "frame_id": "base_scan"},
                  "ranges": [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
                  "range_min": 0.11999999731779099, "intensities": [1.0, 2.5]}}),
    );
    let inspector = state.topic_inspector(&topic("/scan", "sensor_msgs/msg/LaserScan", "VOLATILE"));
    assert_eq!(
        rows(&inspector, "Endpoints"),
        [
            ("Ownership", "owned publisher"),
            ("Publisher", "/talker"),
            ("Subscribers", "unknown"),
            ("Rate", "unknown"),
        ]
    );
    let latest = inspector
        .sections
        .iter()
        .find(|section| section.heading == "Latest message")
        .unwrap();
    assert_eq!(latest.aside.as_deref(), Some("wall 12.400 s"));
    assert_eq!(
        rows(&inspector, "Latest message"),
        [
            ("header.stamp.sec", "12"),
            ("header.stamp.nanosec", "400000000"),
            ("header.frame_id", "base_scan"),
            ("ranges", "10 values"),
            // Numbers read at a fixed precision, not every float digit (#163).
            ("range_min", "0.120"),
            ("intensities", "1.000, 2.500"),
        ]
    );
    // The owned run publishes it, so the owned node's parameters follow.
    assert_eq!(inspector.owned_node.unwrap().fully_qualified(), "/talker");
    assert!(
        inspector
            .sections
            .iter()
            .any(|s| s.heading == "Owned node parameters")
    );
}

#[test]
fn only_an_external_node_carries_the_external_note() {
    use rosm_workbench::state::SelectedNode;
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/"}, {"name": "driver", "namespace": "/"}],
        "topics": [topic("/chatter", "std_msgs/msg/String", "VOLATILE")]
    }));
    state.launch_nodes = vec![("driver".into(), Some("/driver".into()))];
    let node = |name: &str| SelectedNode {
        name: name.into(),
        namespace: "/".into(),
    };
    let external = state.node_inspector(&node("talker"));
    assert_eq!(external.kind, "node");
    assert_eq!(external.status, "external, not managed by ROSM-2");
    assert_eq!(
        external.external_note,
        Some(
            "ROSM-2 observes it and can call its services. Stop owned run and Reset world \
             do not touch it; a reset confirmation says so."
        )
    );
    assert_eq!(
        rows(&external, "Interfaces"),
        [
            ("Publishes", "/chatter"),
            ("Subscribes", "unknown"),
            ("Services", "unknown"),
            ("Lifecycle", "unknown"),
        ]
    );
    let owned = state.node_inspector(&node("driver"));
    assert_eq!(owned.status, "owned, running");
    assert_eq!(owned.external_note, None);
    assert_eq!(rows(&owned, "Interfaces")[0], ("Publishes", "none"));
}

#[test]
fn reported_subscribers_and_services_are_listed_without_the_observer() {
    use rosm_workbench::state::SelectedNode;
    let mut state = WorkbenchState::default();
    let mut chatter = topic("/chatter", "std_msgs/msg/String", "VOLATILE");
    chatter["subscribers"] = json!([
        {"node": "listener", "namespace": "/"},
        {"node": "rosm_observer_1", "namespace": "/"}
    ]);
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/"}, {"name": "listener", "namespace": "/"}],
        "topics": [chatter.clone()],
        "services": [
            {"name": "/listener/get_parameters", "types": [], "node": "listener", "namespace": "/"},
            {"name": "/listener/set_parameters", "types": [], "node": "listener", "namespace": "/"},
            {"name": "/talker/get_parameters", "types": [], "node": "talker", "namespace": "/"}
        ]
    }));
    assert_eq!(
        rows(&state.topic_inspector(&chatter), "Endpoints")[2],
        ("Subscribers", "/listener")
    );
    let listener = state.node_inspector(&SelectedNode {
        name: "listener".into(),
        namespace: "/".into(),
    });
    assert_eq!(
        rows(&listener, "Interfaces")[..3],
        [
            ("Publishes", "none"),
            ("Subscribes", "/chatter"),
            ("Services", "2 services")
        ]
    );
}

/// Discovery names an endpoint before its node with rmw's placeholders; the
/// window reads `unknown`, never the placeholder (#162 F4).
#[test]
fn an_unknown_publisher_reads_unknown() {
    let mut state = WorkbenchState::default();
    let mut pose = topic("/turtle1/pose", "turtlesim/msg/Pose", "VOLATILE");
    pose["publishers"][0]["node"] = json!("_NODE_NAME_UNKNOWN_");
    pose["publishers"][0]["namespace"] = json!("_NODE_NAMESPACE_UNKNOWN_");
    state.graph = Some(json!({"nodes": [], "topics": [pose.clone()]}));
    assert_eq!(
        rows(&state.topic_inspector(&pose), "Endpoints")[1],
        ("Publisher", "unknown")
    );
    // The placeholder namespace alone reads unknown too.
    pose["publishers"][0]["node"] = json!("talker");
    state.graph = Some(json!({"nodes": [], "topics": [pose.clone()]}));
    assert_eq!(
        rows(&state.topic_inspector(&pose), "Endpoints")[1],
        ("Publisher", "unknown")
    );
    // The node identity the backend calls with stays the discovered name.
    let placeholder = rosm_workbench::state::SelectedNode {
        name: "_NODE_NAME_UNKNOWN_".into(),
        namespace: "_NODE_NAMESPACE_UNKNOWN_".into(),
    };
    assert_eq!(
        placeholder.fully_qualified(),
        "_NODE_NAMESPACE_UNKNOWN_/_NODE_NAME_UNKNOWN_"
    );
}

/// The selected topic's rate (#157): the observer's measured rate with the
/// preview rate beside it, labelled wall-clock without `/clock`, and the same
/// rate in the topic's sidebar row and status phrase.
#[test]
fn the_selected_topic_reads_its_measured_and_preview_rate() {
    let mut state = WorkbenchState::default();
    let pose = topic("/turtle1/pose", "turtlesim/msg/Pose", "VOLATILE");
    let other = topic("/chatter", "std_msgs/msg/String", "VOLATILE");
    assert_eq!(state.topic_word(&pose), "events");
    state.sample = Some(
        json!({"topic": "/turtle1/pose", "type": "turtlesim/msg/Pose",
        "value": {"x": 5.5}, "rate": {"hz": 5.0, "clock": "sim", "preview_hz": 4.8}}),
    );
    let inspector = state.topic_inspector(&pose);
    assert_eq!(
        rows(&inspector, "Endpoints")[3],
        ("Rate", "5.0 Hz measured, 5 Hz preview")
    );
    assert_eq!(inspector.status, "Publishing at 5 Hz, live sample");
    assert_eq!(state.topic_word(&pose), "5 Hz");
    assert_eq!(state.topic_word(&other), "events");
    state.sample.as_mut().unwrap()["rate"] =
        json!({"hz": 62.5, "clock": "wall", "preview_hz": 31.0});
    assert_eq!(
        rows(&state.topic_inspector(&pose), "Endpoints")[3],
        ("Rate", "62.5 Hz measured wall-clock, 31 Hz preview")
    );
    // Too few messages in the window: the rate is unknown, the clock still named.
    state.sample.as_mut().unwrap()["rate"] =
        json!({"hz": null, "clock": "wall", "preview_hz": null});
    assert_eq!(
        rows(&state.topic_inspector(&pose), "Endpoints")[3],
        ("Rate", "unknown")
    );
    assert_eq!(state.topic_word(&pose), "events");
}

/// The ownership tag (#166): the Inspector header of a node and the
/// sidebar Connected system rows carry the same tag, a topic none.
#[test]
fn a_node_carries_the_owned_or_external_tag_in_the_sidebar_and_the_inspector() {
    use rosm_workbench::state::{OwnershipTag, SelectedNode};
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/"}, {"name": "driver", "namespace": "/"}],
        "topics": [topic("/chatter", "std_msgs/msg/String", "VOLATILE")]
    }));
    state.launch_nodes = vec![("driver".into(), Some("/driver".into()))];
    let node = |name: &str| SelectedNode {
        name: name.into(),
        namespace: "/".into(),
    };
    let tags: Vec<_> = state
        .node_rows()
        .into_iter()
        .map(|row| (row.node.name, row.tag.word()))
        .collect();
    assert_eq!(
        tags,
        [("talker".into(), "external"), ("driver".into(), "owned")]
    );
    assert_eq!(
        state.node_inspector(&node("talker")).tag,
        Some(OwnershipTag::External)
    );
    assert_eq!(
        state.node_inspector(&node("driver")).tag,
        Some(OwnershipTag::Owned)
    );
    let topic = state.topic("/chatter").cloned().unwrap();
    assert_eq!(state.topic_inspector(&topic).tag, None);
}
