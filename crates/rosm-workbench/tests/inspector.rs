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
            ("ranges", "10 ranges, 0 infinite, 1.00 m to 1.00 m finite"),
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
        rows(&external, "Data flow"),
        [
            ("In", "unknown"),
            (
                "Out",
                "/chatter to unknown\nString, rate not measured, best effort, compatibility unknown"
            ),
        ]
    );
    let owned = state.node_inspector(&node("driver"));
    assert_eq!(owned.status, "owned, running");
    assert_eq!(owned.external_note, None);
    assert_eq!(rows(&owned, "Data flow")[1], ("Out", "none"));
    // Node mode ends its Parameters with `Set a parameter…` and `Call a
    // service…` (#173), for an owned and an external node alike. There is
    // no general service call, so Call a service… is disabled and says why
    // (#174).
    let actions = [
        ("Set a parameter…", None),
        (
            "Call a service…",
            Some(rosm_workbench::state::CALL_A_SERVICE_UNAVAILABLE),
        ),
    ];
    assert_eq!(owned.node_actions, actions);
    assert_eq!(external.node_actions, actions);
    assert!(rosm_workbench::state::CALL_A_SERVICE_UNAVAILABLE.contains("service"));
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
        rows(&listener, "Data flow"),
        [
            (
                "In",
                "/chatter from /talker\nString, rate not measured, best effort, compatibility unknown"
            ),
            ("Out", "none"),
        ]
    );
    assert_eq!(
        rows(&listener, "Interfaces")[0],
        ("Services", "2 services, callable")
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

/// A laser scan's ranges read as a summary, not a count of values (#216,
/// spec #184 story 3): the infinite rays, which the observer spells `.inf`
/// and `-.inf` so the sample stays JSON (#104), are counted, and the finite
/// span is given in metres. A scan that hits nothing says so.
#[test]
fn a_laser_scan_s_ranges_read_as_their_infinite_count_and_finite_span() {
    let mut state = WorkbenchState::default();
    let scan = |ranges: Value| {
        json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
        "value": {"header": {"stamp": {"sec": 3, "nanosec": 0}, "frame_id": "base_scan"},
                  "angle_min": 0.0, "ranges": ranges, "intensities": []}})
    };
    state.sample = Some(scan(json!([
        ".inf", ".inf", 0.12, ".inf", 3.5, "-.inf", ".nan", ".inf", 1.0, ".inf", ".inf", ".inf"
    ])));
    let scan_topic = topic("/scan", "sensor_msgs/msg/LaserScan", "VOLATILE");
    assert_eq!(
        rows(&state.topic_inspector(&scan_topic), "Latest message")[4],
        ("ranges", "12 ranges, 8 infinite, 0.12 m to 3.50 m finite")
    );
    state.sample = Some(scan(json!([
        ".inf", ".inf", ".inf", ".inf", ".inf", ".inf", ".inf", ".inf", ".inf"
    ])));
    assert_eq!(
        rows(&state.topic_inspector(&scan_topic), "Latest message")[4],
        ("ranges", "9 ranges, 9 infinite, none finite")
    );
    // Another message's long array still reads as its count.
    state.sample = Some(
        json!({"topic": "/joint_states", "type": "sensor_msgs/msg/JointState",
        "value": {"position": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]}}),
    );
    assert_eq!(
        rows(
            &state.topic_inspector(&topic(
                "/joint_states",
                "sensor_msgs/msg/JointState",
                "VOLATILE"
            )),
            "Latest message"
        ),
        [("position", "9 values")]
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
    assert_eq!(state.topic_word(&pose), "not measured");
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
    assert_eq!(state.topic_word(&other), "not measured");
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
    assert_eq!(state.topic_word(&pose), "not measured");
    // The two infrastructure topics read as their diagram box does (#175 review).
    for name in ["/rosout", "/parameter_events"] {
        let infra = topic(name, "rcl_interfaces/msg/Log", "VOLATILE");
        assert_eq!(state.topic_word(&infra), "on event");
    }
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

/// Discovery's endpoint with the QoS the observer reports (#168).
fn end(node: &str, reliability: &str) -> Value {
    json!({"node": node, "namespace": "/",
           "qos": {"reliability": reliability, "durability": "VOLATILE"}})
}

/// The artboard's fsm_demo graph, as the observer reports it (#168).
fn fsm_demo() -> WorkbenchState {
    let mut state = WorkbenchState::default();
    let wired =
        |name: &str, kind: &str, publishers: Vec<Value>, subscribers: Vec<Value>, pairs: Value| {
            json!({"name": name, "types": [kind], "publishers": publishers,
               "subscribers": subscribers, "pairs": pairs})
        };
    let ok = |p: u32, s: u32| json!({"publisher": p, "subscriber": s, "verdict": "compatible"});
    state.graph = Some(json!({
        "nodes": [
            {"name": "fsm_demo_node", "namespace": "/",
             "service_clients": [{"name": "/map_server/load_map", "types": []}],
             "action_servers": [{"name": "/dock", "types": []}],
             "action_clients": [{"name": "/navigate", "types": []}]},
            {"name": "ros_gz_bridge", "namespace": "/"}
        ],
        "topics": [
            wired("/scan", "sensor_msgs/msg/LaserScan",
                  vec![end("ros_gz_bridge", "BEST_EFFORT")],
                  vec![end("fsm_demo_node", "BEST_EFFORT"), end("rosm_observer_1", "BEST_EFFORT")],
                  json!([ok(0, 0), ok(0, 1)])),
            wired("/clock", "rosgraph_msgs/msg/Clock",
                  vec![end("ros_gz_bridge", "RELIABLE")],
                  vec![end("fsm_demo_node", "RELIABLE")],
                  json!([ok(0, 0)])),
            wired("/cmd_vel", "geometry_msgs/msg/Twist",
                  vec![end("fsm_demo_node", "RELIABLE")],
                  vec![end("ros_gz_bridge", "RELIABLE")],
                  json!([ok(0, 0)])),
            wired("/status", "std_msgs/msg/String",
                  vec![end("fsm_demo_node", "BEST_EFFORT")],
                  vec![end("a", "RELIABLE"), end("b", "BEST_EFFORT"), end("c", "BEST_EFFORT"), end("d", "BEST_EFFORT")],
                  json!([{"publisher": 0, "subscriber": 0, "verdict": "incompatible"},
                         ok(0, 1), ok(0, 2), ok(0, 3)])),
            wired("/tf", "tf2_msgs/msg/TFMessage",
                  vec![end("fsm_demo_node", "RELIABLE")], vec![], json!([])),
            wired("/rosout", "rcl_interfaces/msg/Log",
                  vec![end("fsm_demo_node", "RELIABLE")], vec![], json!([])),
            wired("/parameter_events", "rcl_interfaces/msg/ParameterEvent",
                  vec![end("fsm_demo_node", "RELIABLE")], vec![], json!([]))
        ],
        "services": [
            {"name": "/fsm_demo_node/get_parameters", "types": [], "node": "fsm_demo_node", "namespace": "/"},
            {"name": "/fsm_demo_node/set_parameters", "types": [], "node": "fsm_demo_node", "namespace": "/"}
        ]
    }));
    state
}

/// Inspector node mode (#168): Data flow In and Out items with the peer,
/// short type, rate, the publisher's reliability and the observer's verdict,
/// then the node's other interfaces. Built from discovery and the observer's
/// sample only, never from a source file (check 8).
#[test]
fn a_node_shows_its_data_flow_and_interfaces() {
    use rosm_workbench::state::SelectedNode;
    let mut state = fsm_demo();
    // Until rates are measured per drawn topic, only the sampled topic has one.
    state.sample = Some(
        json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
        "value": {}, "rate": {"hz": 5.0, "clock": "sim", "preview_hz": 5.0}}),
    );
    let inspector = state.node_inspector(&SelectedNode {
        name: "fsm_demo_node".into(),
        namespace: "/".into(),
    });
    let headings: Vec<_> = inspector.sections.iter().map(|s| s.heading).collect();
    assert_eq!(headings, ["Data flow", "Interfaces"]);
    assert_eq!(
        rows(&inspector, "Data flow"),
        [
            (
                "In",
                "/scan from /ros_gz_bridge\nLaserScan, 5.0 Hz measured, best effort, compatible"
            ),
            (
                "",
                "/clock from /ros_gz_bridge\nClock, rate not measured, reliable, compatible"
            ),
            (
                "Out",
                "/cmd_vel to /ros_gz_bridge\nTwist, rate not measured, reliable, compatible"
            ),
            (
                "",
                "/status to 4 subscribers\nString, rate not measured, best effort, incompatible"
            ),
            (
                "",
                "/tf to no subscriber\nTFMessage, rate not measured, reliable"
            ),
        ]
    );
    assert_eq!(
        rows(&inspector, "Interfaces"),
        [
            ("Services", "2 services, callable"),
            ("Service clients", "/map_server/load_map"),
            ("Actions", "server /dock, client /navigate"),
            ("Lifecycle", "unknown"),
            ("Also publishes", "/rosout, /parameter_events"),
        ]
    );
}

/// Three peers are named; a fourth makes the item a count (#164).
#[test]
fn three_peers_are_named_and_more_are_counted() {
    use rosm_workbench::state::SelectedNode;
    let mut state = fsm_demo();
    let graph = state.graph.as_mut().unwrap();
    let status = &mut graph["topics"][3];
    status["subscribers"].as_array_mut().unwrap().pop();
    status["pairs"].as_array_mut().unwrap().pop();
    let inspector = state.node_inspector(&SelectedNode {
        name: "fsm_demo_node".into(),
        namespace: "/".into(),
    });
    assert_eq!(
        rows(&inspector, "Data flow")[3],
        (
            "",
            "/status to /a, /b, /c\nString, rate not measured, best effort, incompatible"
        )
    );
}

/// An observer that reports no subscribers, services, clients or actions
/// reads `unknown`, never none (#168).
#[test]
fn what_discovery_does_not_report_reads_unknown() {
    use rosm_workbench::state::SelectedNode;
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/"}],
        "topics": [topic("/chatter", "std_msgs/msg/String", "VOLATILE")]
    }));
    let inspector = state.node_inspector(&SelectedNode {
        name: "talker".into(),
        namespace: "/".into(),
    });
    assert_eq!(
        rows(&inspector, "Data flow"),
        [
            ("In", "unknown"),
            (
                "Out",
                "/chatter to unknown\nString, rate not measured, best effort, compatibility unknown"
            ),
        ]
    );
    assert_eq!(
        rows(&inspector, "Interfaces"),
        [
            ("Services", "unknown"),
            ("Service clients", "unknown"),
            ("Actions", "unknown"),
            ("Lifecycle", "unknown"),
            ("Also publishes", "none"),
        ]
    );
}

/// A Data flow item shows the rate the observer measured for its topic with
/// the graph (#170), for every drawn topic and not only the sampled one.
#[test]
fn data_flow_items_show_the_rate_measured_for_every_drawn_topic() {
    use rosm_workbench::state::SelectedNode;
    let mut state = fsm_demo();
    state.graph.as_mut().unwrap()["rates"] = json!({
        "/clock": {"hz": 1000.0, "clock": "sim", "preview_hz": null},
        "/cmd_vel": {"hz": 20.0, "clock": "wall", "preview_hz": null},
    });
    let inspector = state.node_inspector(&SelectedNode {
        name: "fsm_demo_node".into(),
        namespace: "/".into(),
    });
    let flow = rows(&inspector, "Data flow");
    assert_eq!(
        flow[1].1,
        "/clock from /ros_gz_bridge\nClock, 1000.0 Hz measured, reliable, compatible"
    );
    assert_eq!(
        flow[2].1,
        "/cmd_vel to /ros_gz_bridge\nTwist, 20.0 Hz measured wall-clock, reliable, compatible"
    );
}

/// Each reliability word appears once in a Data flow item, however the
/// publishers are ordered.
#[test]
fn a_data_flow_item_names_each_reliability_once() {
    use rosm_workbench::state::SelectedNode;
    let mut state = WorkbenchState::default();
    let publisher = |node: &str, reliability: &str| {
        json!({"node": node, "namespace": "/",
            "qos": {"reliability": reliability, "durability": "VOLATILE"}})
    };
    let chatter = json!({"name": "/chatter", "types": ["std_msgs/msg/String"],
        "publishers": [publisher("a", "RELIABLE"), publisher("b", "BEST_EFFORT"),
            publisher("c", "RELIABLE")],
        "subscribers": [{"node": "listener", "namespace": "/"}]});
    state.graph = Some(json!({
        "nodes": [{"name": "listener", "namespace": "/"}],
        "topics": [chatter],
    }));
    let listener = state.node_inspector(&SelectedNode {
        name: "listener".into(),
        namespace: "/".into(),
    });
    let (_, item) = rows(&listener, "Data flow")[0];
    assert!(item.contains(", best effort and reliable, "), "{item}");
}

/// The Image preview's drawing (#230): `rgb8`, `bgr8` and `mono8` become
/// the window's BGRA texture, row by row at the frame's `step`.
#[test]
fn rgb8_and_bgr8_frames_of_the_same_pixels_draw_the_same_texture() {
    use rosm_workbench::state::bgra;
    let rgb = bgra("rgb8", 2, 6, &[200, 100, 50, 1, 2, 3]).unwrap();
    let bgr = bgra("bgr8", 2, 6, &[50, 100, 200, 3, 2, 1]).unwrap();
    assert_eq!(rgb, Some(vec![50, 100, 200, 255, 3, 2, 1, 255]));
    assert_eq!(rgb, bgr);
}

#[test]
fn mono8_draws_as_greyscale_and_a_padded_step_skips_the_padding() {
    use rosm_workbench::state::bgra;
    // Two rows of two pixels, each row padded to a step of 4 (mono8) or 8 (rgb8).
    assert_eq!(
        bgra("mono8", 2, 4, &[10, 20, 99, 99, 30, 40, 99, 99]).unwrap(),
        Some(vec![
            10, 10, 10, 255, 20, 20, 20, 255, 30, 30, 30, 255, 40, 40, 40, 255
        ])
    );
    assert_eq!(
        bgra(
            "rgb8",
            2,
            8,
            &[1, 2, 3, 4, 5, 6, 99, 99, 7, 8, 9, 10, 11, 12, 99, 99]
        )
        .unwrap(),
        Some(vec![
            3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, 12, 11, 10, 255
        ])
    );
    assert!(bgra("rgb8", 2, 5, &[0; 10]).is_err());
}

fn camera(encoding: &str) -> (WorkbenchState, Value) {
    let mut state = WorkbenchState::default();
    state.sample = Some(
        json!({"topic": "/camera/image_raw", "type": "sensor_msgs/msg/Image",
        "value": {"header": {"stamp": {"sec": 3, "nanosec": 0}}, "encoding": encoding},
        "image": {"shape": [480, 640], "encoding": encoding}}),
    );
    (
        state,
        topic("/camera/image_raw", "sensor_msgs/msg/Image", "VOLATILE"),
    )
}

#[test]
fn an_encoding_the_preview_does_not_draw_is_named_with_its_size_and_rate() {
    use rosm_workbench::state::bgra;
    assert_eq!(bgra("32FC1", 1, 4, &[0; 4]).unwrap(), None);
    let (state, topic) = camera("32FC1");
    let inspector = state.topic_inspector(&topic);
    assert_eq!(
        inspector.not_previewed.as_deref(),
        Some("not previewed: 32FC1")
    );
    assert_eq!(
        inspector.picture.as_deref(),
        Some("640 × 480 · 32FC1 · unknown")
    );
    let (state, topic) = camera("bgr8");
    assert_eq!(state.topic_inspector(&topic).not_previewed, None);
}

#[test]
fn a_frame_larger_than_the_preview_buffer_is_named_and_draws_no_picture() {
    let (mut state, topic) = camera("rgb8");
    state.diagnostic = Some(
        "Sample /camera/image_raw (sensor_msgs/msg/Image): failure: {\"diagnostic\":\
         \"image_too_large: a frame of 24883200 bytes exceeds the preview buffer of 8294400\"}"
            .into(),
    );
    let inspector = state.topic_inspector(&topic);
    assert_eq!(inspector.status, rosm_workbench::state::IMAGE_TOO_LARGE);
    assert_eq!(inspector.tone, rosm_workbench::state::Tone::Amber);
    assert_eq!(inspector.picture, None);
    assert_eq!(inspector.picture_description, None);
}

/// A frame older than a second is marked with its age, so a stopped
/// publisher's last picture never reads as live; the accessible description
/// always names the topic, size, encoding and age.
#[test]
fn the_picture_is_described_and_a_stale_frame_shows_its_age() {
    use rosm_workbench::state::PreviewImage;
    use std::time::{Duration, Instant};
    let (mut state, topic) = camera("rgb8");
    let frame = |age| {
        Some(std::sync::Arc::new(PreviewImage {
            topic: "/camera/image_raw".into(),
            sequence: 1,
            width: 640,
            height: 480,
            pixels: Vec::new(),
            received_at: Instant::now() - Duration::from_millis(age),
        }))
    };
    state.preview_image = frame(200);
    let inspector = state.topic_inspector(&topic);
    assert_eq!(
        inspector.picture.as_deref(),
        Some("640 × 480 · rgb8 · unknown")
    );
    assert_eq!(
        inspector.picture_description.as_deref(),
        Some("Camera picture of /camera/image_raw, 640 × 480, rgb8, frame 0 s old")
    );
    state.preview_image = frame(3_200);
    let inspector = state.topic_inspector(&topic);
    assert_eq!(
        inspector.picture.as_deref(),
        Some("640 × 480 · rgb8 · frame 3 s old")
    );
    assert_eq!(
        inspector.picture_description.as_deref(),
        Some("Camera picture of /camera/image_raw, 640 × 480, rgb8, frame 3 s old")
    );
}

/// A stale picture's header does not say "live sample" and its rate does
/// not read as current (#290): the rate is the last one its sample measured.
#[test]
fn a_stale_picture_has_no_live_header_and_no_current_rate() {
    use rosm_workbench::state::{PreviewImage, Tone};
    use std::time::{Duration, Instant};
    let (mut state, topic) = camera("rgb8");
    state.sample.as_mut().unwrap()["rate"] = json!({"hz": 9.9, "clock": "wall"});
    let frame = |age| {
        Some(std::sync::Arc::new(PreviewImage {
            topic: "/camera/image_raw".into(),
            sequence: 1,
            width: 640,
            height: 480,
            pixels: Vec::new(),
            received_at: Instant::now() - Duration::from_millis(age),
        }))
    };
    let rate = |inspector: &Inspector| {
        rows(inspector, "Endpoints")
            .into_iter()
            .find(|(key, _)| *key == "Rate")
            .unwrap()
            .1
            .to_owned()
    };
    state.preview_image = frame(200);
    let live = state.topic_inspector(&topic);
    assert_eq!(live.status, "Publishing at 10 Hz wall-clock, live sample");
    assert_eq!(rate(&live), "9.9 Hz measured wall-clock");
    assert_eq!(
        live.picture.as_deref(),
        Some("640 × 480 · rgb8 · 9.9 Hz measured wall-clock")
    );
    state.preview_image = frame(31_200);
    let stale = state.topic_inspector(&topic);
    assert_eq!(stale.status, "No new frame for 31 s");
    assert_eq!(stale.tone, Tone::Amber);
    assert_eq!(
        rate(&stale),
        "9.9 Hz measured wall-clock, before the frames stopped"
    );
    assert_eq!(
        stale.picture.as_deref(),
        Some("640 × 480 · rgb8 · frame 31 s old")
    );
}

/// A stopped camera does not keep its last rate in the sidebar row or in the
/// Graph box (#297), by the Inspector's stale rule (#290): once the picture is
/// 1 s old, the sample's rate is not current. Only the observer's drawn rate,
/// measured against the time of each graph request, can then show.
#[test]
fn a_stale_picture_leaves_no_rate_in_the_sidebar_or_the_graph() {
    use rosm_workbench::state::PreviewImage;
    use rosm_workbench::views::Scope;
    use std::time::{Duration, Instant};
    let (mut state, topic) = camera("rgb8");
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/",
            "publishers": [{"topic": "/camera/image_raw", "type": "sensor_msgs/msg/Image"}],
            "subscribers": []}],
        "topics": [topic.clone()],
    }));
    state.sample.as_mut().unwrap()["rate"] = json!({"hz": 3.0, "clock": "wall"});
    let frame = |age| {
        Some(std::sync::Arc::new(PreviewImage {
            topic: "/camera/image_raw".into(),
            sequence: 1,
            width: 640,
            height: 480,
            pixels: Vec::new(),
            received_at: Instant::now() - Duration::from_millis(age),
        }))
    };
    let graph = |state: &WorkbenchState| {
        let diagram = state.diagram(Scope::AroundSelection, 1.);
        let b = diagram.boxes.iter().find(|b| b.name == "/camera/image_raw");
        b.map(|b| b.detail.clone()).unwrap_or_default()
    };
    state.preview_image = frame(200);
    assert_eq!(state.topic_word(&topic), "3 Hz wall-clock");
    assert!(
        graph(&state).starts_with("3 Hz wall-clock"),
        "{}",
        graph(&state)
    );
    state.preview_image = frame(45_000);
    assert_eq!(state.topic_word(&topic), "not measured");
    assert!(
        graph(&state).starts_with("rate not measured"),
        "{}",
        graph(&state)
    );
    // A drawn rate is measured against now, so it still shows.
    state.graph.as_mut().unwrap()["rates"] =
        json!({"/camera/image_raw": {"hz": 20.0, "clock": "wall", "preview_hz": null}});
    assert_eq!(state.topic_word(&topic), "20 Hz wall-clock");
}
