// The Graph view's wiring diagram (#167, spec #164 seam 1). Every box,
// edge and note is read through the diagram model the window draws.
#![allow(clippy::field_reassign_with_default)]
use rosm_workbench::state::{GraphSelection, SelectedNode, WorkbenchState};
use rosm_workbench::tokens::ZOOM_FIT_MIN;
use rosm_workbench::views::{BoxKind, Diagram, Scope};
use serde_json::{Value, json};

fn endpoint(node: &str) -> Value {
    json!({"node": node, "namespace": "/",
        "qos": {"reliability": "RELIABLE", "durability": "VOLATILE"}})
}

fn topic(name: &str, kind: &str, publishers: &[&str], subscribers: &[&str]) -> Value {
    json!({"name": name, "types": [kind],
        "publishers": publishers.iter().map(|n| endpoint(n)).collect::<Vec<_>>(),
        "subscribers": subscribers.iter().map(|n| endpoint(n)).collect::<Vec<_>>()})
}

fn node(name: &str) -> SelectedNode {
    SelectedNode {
        name: name.into(),
        namespace: "/".into(),
    }
}

/// The boxes' names at the two ends of every edge, in data-flow order.
fn edges(diagram: &Diagram) -> Vec<(String, String)> {
    diagram
        .edges
        .iter()
        .map(|e| {
            (
                diagram.boxes[e.from].name.clone(),
                diagram.boxes[e.to].name.clone(),
            )
        })
        .collect()
}

fn find<'a>(diagram: &'a Diagram, name: &str) -> &'a rosm_workbench::views::DiagramBox {
    diagram
        .boxes
        .iter()
        .find(|b| b.name == name)
        .unwrap_or_else(|| panic!("{name} is drawn"))
}

/// Check 7: the subscriber is discovered first and the topic lists its
/// subscriber before its publisher, so any order-based rule would point
/// the arrows backwards. Direction comes from the endpoints only.
#[test]
fn edge_direction_comes_from_the_endpoints_not_the_box_order() {
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "listener", "namespace": "/"}, {"name": "talker", "namespace": "/"}],
        "topics": [{"name": "/chatter", "types": ["std_msgs/msg/String"],
            "subscribers": [endpoint("listener")], "publishers": [endpoint("talker")]}],
    }));
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    assert_eq!(
        edges(&diagram),
        [
            ("/talker".to_owned(), "/chatter".to_owned()),
            ("/chatter".to_owned(), "/listener".to_owned()),
        ]
    );
    // Left to right is the way data moves.
    let x = |name| find(&diagram, name).x;
    assert!(x("/talker") < x("/chatter") && x("/chatter") < x("/listener"));
    assert!(diagram.edges.iter().all(|e| !e.return_path));
}

/// The artboard's fsm_demo graph: `/fsm_demo_node` is owned by the live
/// launch run; the bridge and robot_state_publisher are external.
fn fsm_demo() -> WorkbenchState {
    let mut state = WorkbenchState::default();
    state.launch_nodes = vec![("fsm_demo".into(), Some("/fsm_demo_node".into()))];
    state.graph = Some(json!({
        "nodes": [
            {"name": "fsm_demo_node", "namespace": "/"},
            {"name": "ros_gz_bridge", "namespace": "/"},
            {"name": "robot_state_publisher", "namespace": "/"},
            {"name": "rosm_observer_ded4cc615872", "namespace": "/"},
        ],
        "topics": [
            topic("/cmd_vel", "geometry_msgs/msg/Twist", &["fsm_demo_node"], &["ros_gz_bridge"]),
            topic("/scan", "sensor_msgs/msg/LaserScan", &["ros_gz_bridge"], &["fsm_demo_node"]),
            topic("/clock", "rosgraph_msgs/msg/Clock", &["ros_gz_bridge"],
                &["fsm_demo_node", "robot_state_publisher"]),
            topic("/odom", "nav_msgs/msg/Odometry", &["ros_gz_bridge"], &[]),
            topic("/tf", "tf2_msgs/msg/TFMessage", &["ros_gz_bridge", "robot_state_publisher"], &[]),
            topic("/tf_static", "tf2_msgs/msg/TFMessage", &["robot_state_publisher"], &[]),
            topic("/joint_states", "sensor_msgs/msg/JointState", &["ros_gz_bridge"],
                &["robot_state_publisher"]),
            topic("/imu", "sensor_msgs/msg/Imu", &["ros_gz_bridge"], &[]),
            topic("/robot_description", "std_msgs/msg/String", &["robot_state_publisher"], &[]),
            topic("/rosout", "rcl_interfaces/msg/Log",
                &["fsm_demo_node", "ros_gz_bridge", "robot_state_publisher"],
                &["rosm_observer_ded4cc615872"]),
            topic("/parameter_events", "rcl_interfaces/msg/ParameterEvent",
                &["fsm_demo_node", "robot_state_publisher", "ros_gz_bridge"], &[]),
        ],
    }));
    state
}

fn highlighted(diagram: &Diagram) -> Vec<(String, String)> {
    let all = edges(diagram);
    diagram
        .edges
        .iter()
        .zip(all)
        .filter(|(e, _)| e.highlighted)
        .map(|(_, ends)| ends)
        .collect()
}

fn dimmed(diagram: &Diagram) -> Vec<&str> {
    diagram
        .boxes
        .iter()
        .filter(|b| b.dimmed)
        .map(|b| b.name.as_str())
        .collect()
}

/// Check 1: the owned node is the default selection; its three edges are
/// amber and the two other nodes fade.
#[test]
fn the_owned_node_selected_highlights_its_three_edges_and_dims_the_rest() {
    let diagram = fsm_demo().diagram(Scope::AroundSelection, 1.);
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        highlighted(&diagram),
        [
            pair("/fsm_demo_node", "/cmd_vel"),
            pair("/scan", "/fsm_demo_node"),
            pair("/clock", "/fsm_demo_node"),
        ]
    );
    assert_eq!(
        dimmed(&diagram),
        ["/ros_gz_bridge", "/robot_state_publisher"]
    );
    let owned = find(&diagram, "/fsm_demo_node");
    assert!(owned.selected && owned.kind == BoxKind::OwnedNode);
    assert_eq!(
        diagram.boxes.iter().filter(|b| b.selected).count(),
        1,
        "one selection"
    );
    // Every edge that is not amber fades.
    assert!(diagram.edges.iter().all(|e| e.highlighted != e.dimmed));
}

/// Check 2: `/clock` selected lights its publisher and both receivers.
#[test]
fn a_selected_topic_keeps_every_endpoint_at_full_opacity() {
    let mut state = fsm_demo();
    state.selection = GraphSelection::Topic("/clock".into());
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        highlighted(&diagram),
        [
            pair("/ros_gz_bridge", "/clock"),
            pair("/clock", "/fsm_demo_node"),
            pair("/clock", "/robot_state_publisher"),
        ]
    );
    for name in ["/fsm_demo_node", "/ros_gz_bridge", "/robot_state_publisher"] {
        assert!(!find(&diagram, name).dimmed, "{name} at full opacity");
    }
    assert!(find(&diagram, "/clock").selected);
}

fn names(diagram: &Diagram) -> Vec<&str> {
    diagram.boxes.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn around_the_selection_hides_the_infrastructure_topics_and_names_the_rest() {
    let diagram = fsm_demo().diagram(Scope::AroundSelection, 1.);
    assert_eq!(
        names(&diagram),
        [
            "/fsm_demo_node",
            "/ros_gz_bridge",
            "/robot_state_publisher",
            "/cmd_vel",
            "/scan",
            "/clock",
        ]
    );
    // The artboard's note, word for word.
    assert_eq!(
        diagram.not_drawn.as_deref(),
        Some("6 topics not drawn: /odom /tf /tf_static /joint_states /imu /robot_description")
    );
    // One box per topic, an edge per endpoint: /clock has three.
    let clock = edges(&diagram)
        .into_iter()
        .filter(|(a, b)| a == "/clock" || b == "/clock")
        .count();
    assert_eq!(clock, 3);
}

#[test]
fn all_topics_draws_the_domain_with_the_infrastructure_topics() {
    let diagram = fsm_demo().diagram(Scope::AllTopics, 1.);
    assert_eq!(diagram.boxes.len(), 3 + 11);
    assert!(names(&diagram).contains(&"/rosout"));
    assert_eq!(diagram.not_drawn, None);
    // ROSM-2's observer is never drawn, so /rosout has three edges.
    let rosout = edges(&diagram)
        .into_iter()
        .filter(|(a, b)| a == "/rosout" || b == "/rosout")
        .count();
    assert_eq!(rosout, 3);
}

#[test]
fn boxes_carry_the_tag_and_the_second_line() {
    let mut state = fsm_demo();
    state.live_run = Some(rosm_runtime::protocol::RunIdentity {
        id: "run-1-3".into(),
        generation: 2,
    });
    state.runs = (1..=3)
        .rev()
        .map(|n| json!({"id": format!("run-1-{n}"), "kind": "launch", "status": "running"}))
        .collect();
    state.sample = Some(
        json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
        "value": {}, "rate": {"hz": 5.0, "clock": "sim", "preview_hz": 5.0}}),
    );
    let tf_static = &mut state.graph.as_mut().unwrap()["topics"][5]["publishers"][0]["qos"];
    tf_static["durability"] = json!("TRANSIENT_LOCAL");
    let diagram = state.diagram(Scope::AllTopics, 1.);
    let line = |name| {
        let b = find(&diagram, name);
        (b.tag.map(|t| t.word()), b.detail.as_str())
    };
    assert_eq!(line("/fsm_demo_node"), (Some("owned"), "run 3, running"));
    assert_eq!(
        line("/ros_gz_bridge"),
        (Some("external"), "publishes 8, subscribes 1")
    );
    assert_eq!(find(&diagram, "/ros_gz_bridge").kind, BoxKind::ExternalNode);
    // A topic box shows the short type, as the Inspector does, apart from
    // the rate, so only the type truncates and the rate stays whole (#173).
    let topic_line = |name| {
        let b = find(&diagram, name);
        (b.short_type.as_deref(), b.detail.as_str())
    };
    assert_eq!(topic_line("/scan"), (Some("LaserScan"), "5 Hz"));
    assert_eq!(topic_line("/cmd_vel"), (Some("Twist"), "rate not measured"));
    assert_eq!(
        topic_line("/tf_static"),
        (Some("TFMessage"), "retained, no subscriber")
    );
    // The observer's subscription is not a subscriber.
    assert_eq!(
        topic_line("/rosout"),
        (Some("Log"), "on event, quiet, no subscriber")
    );
    assert_eq!(find(&diagram, "/ros_gz_bridge").short_type, None);
    assert_eq!(find(&diagram, "/scan").kind, BoxKind::Topic);
}

/// A node that subscribes to a topic it helped produce: the return edge
/// runs along a lower row, right to left, under every box.
#[test]
fn a_cycle_returns_along_a_lower_row_right_to_left() {
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "planner", "namespace": "/"}, {"name": "tracker", "namespace": "/"}],
        "topics": [
            topic("/plan", "nav_msgs/msg/Path", &["planner"], &["tracker"]),
            topic("/feedback", "std_msgs/msg/String", &["tracker"], &["planner"]),
        ],
    }));
    state.selection = GraphSelection::Node(node("planner"));
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    let returns: Vec<_> = diagram.edges.iter().filter(|e| e.return_path).collect();
    assert_eq!(returns.len(), 1);
    let lowest = diagram
        .boxes
        .iter()
        .map(|b| b.y + b.height)
        .fold(0., f32::max);
    let route = &returns[0].points;
    let (start, end) = (route[0], route[route.len() - 1]);
    assert!(end.0 < start.0, "right to left");
    // It leaves the publisher's right side and enters the subscriber's left
    // side, so the arrowhead points into the box the way data moves.
    let (from, to) = (
        &diagram.boxes[returns[0].from],
        &diagram.boxes[returns[0].to],
    );
    assert_eq!(start.0, from.x + from.width);
    assert_eq!(end.0, to.x);
    assert_eq!(route[route.len() - 2].1, end.1, "the last stretch is level");
    // It runs right to left along a row under every box, and never crosses
    // a box on the way down or up.
    assert!(
        route
            .windows(2)
            .any(|s| s[0].1 == s[1].1 && s[0].1 > lowest && s[1].0 < s[0].0)
    );
    assert_no_crossing(&diagram);
    // Direction stays the endpoints': the edge still ends at the subscriber.
    let ends = (
        diagram.boxes[returns[0].from].name.as_str(),
        diagram.boxes[returns[0].to].name.as_str(),
    );
    // The cycle closes on the edge that leaves the selected node's output
    // (#173), so /feedback feeds /planner from the left.
    assert_eq!(ends, ("/plan", "/tracker"));
    assert!(diagram.height > lowest);
}

#[test]
fn a_node_with_only_infrastructure_topics_is_drawn_with_no_topics_drawn() {
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "idle", "namespace": "/"}],
        "topics": [topic("/rosout", "rcl_interfaces/msg/Log", &["idle"], &[])],
    }));
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    assert_eq!(names(&diagram), ["/idle"]);
    assert_eq!(diagram.boxes[0].detail, "no topics drawn");
    assert_eq!(diagram.not_drawn, None);
}

#[test]
fn all_topics_stops_at_sixty_boxes_and_says_how_many_were_not_drawn() {
    let mut state = WorkbenchState::default();
    let topics: Vec<_> = (0..70)
        .map(|i| topic(&format!("/t{i}"), "std_msgs/msg/Int32", &["source"], &[]))
        .collect();
    state.graph = Some(json!({"nodes": [{"name": "source", "namespace": "/"}], "topics": topics}));
    let diagram = state.diagram(Scope::AllTopics, 1.);
    assert_eq!(diagram.boxes.len(), 60);
    let note = diagram.not_drawn.unwrap();
    assert!(note.starts_with("11 topics not drawn: /t59 /t60"), "{note}");
}

/// Story 19: nodes past the limit are counted too, and the selected node
/// is always drawn.
#[test]
fn all_topics_counts_the_nodes_not_drawn_and_keeps_the_selected_node() {
    let mut state = WorkbenchState::default();
    let nodes: Vec<_> = (0..65)
        .map(|i| json!({"name": format!("n{i}"), "namespace": "/"}))
        .collect();
    state.graph = Some(json!({"nodes": nodes,
        "topics": [topic("/t", "std_msgs/msg/Int32", &["n0"], &[])]}));
    state.selection = GraphSelection::Node(node("n64"));
    let diagram = state.diagram(Scope::AllTopics, 1.);
    assert_eq!(diagram.boxes.len(), 60);
    assert!(find(&diagram, "/n64").selected);
    assert_eq!(
        diagram.not_drawn.as_deref(),
        Some("5 nodes and 1 topic not drawn: /t")
    );
}

#[test]
fn no_discovered_node_reads_the_empty_state() {
    let mut state = WorkbenchState::default();
    state.observation_selection = Some(json!({"domain": 24}));
    state.graph = Some(json!({
        "nodes": [{"name": "rosm_observer_ded4cc615872", "namespace": "/"}],
        "topics": [],
    }));
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    assert_eq!(
        diagram.empty.as_deref(),
        Some("No nodes discovered in domain 24")
    );
    assert!(diagram.boxes.is_empty());
}

#[test]
fn zoom_multiplies_positions_sizes_and_routes() {
    let state = fsm_demo();
    let at = |zoom| state.diagram(Scope::AroundSelection, zoom);
    let (one, two) = (at(1.), at(2.));
    let b = |d: &Diagram| {
        let b = find(d, "/ros_gz_bridge");
        (b.x, b.y, b.width, b.height)
    };
    let (x, y, w, h) = b(&one);
    assert_eq!(b(&two), (x * 2., y * 2., w * 2., h * 2.));
    assert_eq!((w, h), (160., 60.));
    assert_eq!(two.edges[0].points[0].0, one.edges[0].points[0].0 * 2.);
    assert_eq!((two.width, two.height), (one.width * 2., one.height * 2.));
}

/// No vertical stretch of any route passes through a box.
fn assert_no_crossing(diagram: &Diagram) {
    for edge in &diagram.edges {
        for b in &diagram.boxes {
            for s in edge.points.windows(2).filter(|s| s[0].0 == s[1].0) {
                let inside = s[0].0 > b.x && s[0].0 < b.x + b.width;
                let overlaps = s[0].1.min(s[1].1) < b.y + b.height && s[0].1.max(s[1].1) > b.y;
                assert!(!(inside && overlaps), "a route crosses {}", b.name);
            }
        }
    }
}

/// The screenshot case: `/clock` stacks over `/scan`, and both return to
/// `/fsm_demo_node`.
#[test]
fn return_paths_never_cross_a_stacked_box() {
    let diagram = fsm_demo().diagram(Scope::AllTopics, 1.);
    assert!(diagram.edges.iter().any(|e| e.return_path));
    assert_no_crossing(&diagram);
}

/// Every topic drawn around the selection shows the rate the observer
/// measured for it with the graph (#170), not only the sampled topic.
#[test]
fn every_drawn_topic_shows_the_rate_the_observer_measured() {
    let mut state = fsm_demo();
    state.graph.as_mut().unwrap()["rates"] = json!({
        "/scan": {"hz": 10.0, "clock": "sim", "preview_hz": null},
        "/cmd_vel": {"hz": 20.0, "clock": "wall", "preview_hz": null},
        "/clock": {"hz": null, "clock": "sim", "preview_hz": null},
    });
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    let detail = |name| find(&diagram, name).detail.as_str();
    assert_eq!(detail("/scan"), "10 Hz");
    assert_eq!(detail("/cmd_vel"), "20 Hz wall-clock");
    assert_eq!(detail("/clock"), "rate not measured");
}

/// A `/scan` the typed bridge publishes (#216, spec #184 story 2) gets the
/// rate the observer measured like any drawn topic: the bridge's node is a
/// node of the graph like any other, owned by ROSM-2, and the rate comes
/// from the topic's name. The identity is the one `workers/bridge/ros.py`
/// names its node from.
#[test]
fn a_scan_the_bridge_publishes_shows_its_measured_rate() {
    use rosm_runtime::protocol::{Identity, RunIdentity};
    let identity = Identity {
        context_id: "ros-0123456789abcdef0123".into(),
        context_generation: 1,
        run: Some(RunIdentity {
            id: "lab".into(),
            generation: 2,
        }),
    };
    let bridge = rosm_bridge::node_name(&identity);
    assert_eq!(bridge, "/rosm_bridge_0123456789ab");
    let mut state = fsm_demo();
    state.bridge = Some(rosm_bridge::BridgeStatus {
        state: "connected".into(),
        error: None,
        fault_mapping: None,
        identity,
        ros: json!({}),
        harmonic: json!({}),
    });
    let graph = state.graph.as_mut().unwrap();
    graph["nodes"][1]["name"] = json!(bridge.trim_start_matches('/'));
    graph["topics"][1] = topic(
        "/scan",
        "sensor_msgs/msg/LaserScan",
        &[bridge.trim_start_matches('/')],
        &["fsm_demo_node"],
    );
    graph["rates"] = json!({"/scan": {"hz": 5.0, "clock": "sim", "preview_hz": null}});
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    assert_eq!(find(&diagram, "/scan").detail, "5 Hz");
    assert_eq!(
        find(&diagram, &bridge).tag,
        Some(rosm_workbench::state::OwnershipTag::Owned)
    );
    assert_eq!(state.node_ownership(&bridge), "owned by ROSM-2, bridge");
}

/// The window names the topics drawn around the selection, with their
/// types, so the observer measures each (#170). The infrastructure topics
/// are not drawn, so they are not measured.
#[test]
fn the_rate_request_names_the_topics_drawn_around_the_selection() {
    let state = fsm_demo();
    let mut drawn: Vec<(String, String)> = state
        .drawn_topics()
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["topic"].as_str().unwrap().to_owned(),
                t["type"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    drawn.sort();
    assert_eq!(
        drawn,
        [
            ("/clock".to_owned(), "rosgraph_msgs/msg/Clock".to_owned()),
            ("/cmd_vel".to_owned(), "geometry_msgs/msg/Twist".to_owned()),
            ("/scan".to_owned(), "sensor_msgs/msg/LaserScan".to_owned()),
        ]
    );
}

/// Check 3: zoom stops at 25% (#350) and 200%, and the diagram reports the factor
/// it drew at so the window scales the text by it.
#[test]
fn zoom_is_clamped_at_25_and_200_percent() {
    let state = fsm_demo();
    let at = |zoom| state.diagram(Scope::AroundSelection, zoom);
    assert_eq!(at(4.), at(2.));
    assert_eq!(at(0.1), at(0.25));
    assert_eq!(at(2.).zoom, 2.);
    assert_eq!(at(0.1).zoom, 0.25);
    assert_eq!(find(&at(0.5), "/ros_gz_bridge").width, 80.);
}

/// `−` and `+` move one 25% step and stop at the ends; a zoom between
/// steps (from the Cmd-wheel) moves to the next step.
#[test]
fn zoom_steps_by_25_percent_between_25_and_200() {
    use rosm_workbench::views::{step_zoom, zoom_label};
    assert_eq!(step_zoom(1., 1), 1.25);
    assert_eq!(step_zoom(1., -1), 0.75);
    assert_eq!(step_zoom(2., 1), 2.);
    assert_eq!(step_zoom(0.5, -1), 0.25);
    assert_eq!(step_zoom(0.25, -1), 0.25);
    assert_eq!(step_zoom(1.1, 1), 1.25);
    assert_eq!(step_zoom(1.1, -1), 1.);
    assert_eq!(zoom_label(0.83), "83%");
    assert_eq!(zoom_label(1.25), "125%");
    assert_eq!(zoom_label(0.5), "50%");
}

/// Check 4: the legend has exactly the five lines of the delta, read
/// from the committed design package.
#[test]
fn the_legend_has_the_five_lines_of_the_delta() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design/graph-followup/01-graph-view-delta.md");
    let delta = std::fs::read_to_string(path).expect("the delta is committed");
    let lines: Vec<&str> = delta
        .lines()
        .skip_while(|l| !l.starts_with("Legend popover"))
        .skip(1)
        .take_while(|l| l.starts_with("- `"))
        .map(|l| l.split('`').nth(1).unwrap())
        .collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(rosm_workbench::views::GRAPH_LEGEND.to_vec(), lines);
}

/// #173 item 1: with the owned node selected, its inputs and their
/// publisher are to its left and its output to its right. Only the edge
/// that leaves the output and closes the cycle uses the return row.
#[test]
fn inputs_are_left_of_the_selected_node_and_outputs_right() {
    let diagram = fsm_demo().diagram(Scope::AroundSelection, 1.);
    let x = |name| find(&diagram, name).x;
    assert!(x("/ros_gz_bridge") < x("/scan"));
    assert_eq!(x("/scan"), x("/clock"));
    assert!(x("/clock") < x("/fsm_demo_node"));
    assert!(x("/fsm_demo_node") < x("/cmd_vel"));
    // /robot_state_publisher receives /clock, so it is right of /clock.
    assert!(x("/clock") < x("/robot_state_publisher"));
    let returns: Vec<_> = diagram
        .edges
        .iter()
        .filter(|e| e.return_path)
        .map(|e| {
            (
                diagram.boxes[e.from].name.as_str(),
                diagram.boxes[e.to].name.as_str(),
            )
        })
        .collect();
    assert_eq!(returns, [("/cmd_vel", "/ros_gz_bridge")]);
}

/// Every route stays out of every box but its own two ends: an axis-aligned
/// stretch never enters one, and a diagonal stretch (drawn as a curve inside
/// the box that bounds it) crosses only a gap between columns.
fn assert_routes_clear(diagram: &Diagram, case: &str) {
    for edge in &diagram.edges {
        for (i, b) in diagram.boxes.iter().enumerate() {
            if i == edge.from || i == edge.to {
                continue;
            }
            let (left, right) = (b.x, b.x + b.width);
            let (top, bottom) = (b.y, b.y + b.height);
            for s in edge.points.windows(2) {
                let (x0, x1) = (s[0].0.min(s[1].0), s[0].0.max(s[1].0));
                let (y0, y1) = (s[0].1.min(s[1].1), s[0].1.max(s[1].1));
                let crosses = if s[0].0 != s[1].0 && s[0].1 != s[1].1 {
                    x0 < right && x1 > left
                } else {
                    x0 < right && x1 > left && y0 < bottom && y1 > top
                        || x0 == x1 && x0 > left && x0 < right && y0 < bottom && y1 > top
                        || y0 == y1 && y0 > top && y0 < bottom && x0 < right && x1 > left
                };
                assert!(
                    !crosses,
                    "{case}: {} -> {} crosses {}",
                    diagram.boxes[edge.from].name, diagram.boxes[edge.to].name, b.name
                );
            }
        }
    }
}

/// #173 item 2: in either scope, whatever is selected, no edge crosses a
/// box that is not one of its ends.
#[test]
fn no_edge_crosses_a_box_that_is_not_its_end() {
    let state = fsm_demo();
    let mut selections: Vec<GraphSelection> =
        ["fsm_demo_node", "ros_gz_bridge", "robot_state_publisher"]
            .into_iter()
            .map(|n| GraphSelection::Node(node(n)))
            .collect();
    selections.extend(
        ["/cmd_vel", "/scan", "/clock", "/tf", "/joint_states"]
            .into_iter()
            .map(|t| GraphSelection::Topic(t.into())),
    );
    for selection in selections {
        for scope in [Scope::AroundSelection, Scope::AllTopics] {
            let mut state = state.clone();
            state.selection = selection.clone();
            let diagram = state.diagram(scope, 1.);
            assert_routes_clear(&diagram, &format!("{selection:?} {scope:?}"));
        }
    }
}

/// #173 item 4: around a selected topic the diagram draws the topic, its
/// publishers and its subscribers only, and names the other topics.
#[test]
fn around_a_topic_draws_the_topic_and_its_endpoints_only() {
    let mut state = fsm_demo();
    state.selection = GraphSelection::Topic("/clock".into());
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    let mut drawn = names(&diagram);
    drawn.sort();
    assert_eq!(
        drawn,
        [
            "/clock",
            "/fsm_demo_node",
            "/robot_state_publisher",
            "/ros_gz_bridge"
        ]
    );
    assert_eq!(
        diagram.not_drawn.as_deref(),
        Some(
            "8 topics not drawn: /cmd_vel /scan /odom /tf /tf_static /joint_states /imu /robot_description"
        )
    );
}

/// The frame's inside at the two review window sizes (#171 captures): the
/// height measured, the width the window less the sidebar, the Inspector,
/// the view padding and the frame's hairlines.
const FRAME_1440: (f32, f32) = (842., 390.);
const FRAME_1280: (f32, f32) = (682., 370.);

/// G1 (#174): `Fit` and a new selection pick the largest zoom from 75% (#358) to
/// 100% at which the whole drawing is inside the frame. A drawing that needs
/// less than 75% stops there and scrolls (#358): around `/fsm_demo_node` needs
/// 72% at 1280, around `/ros_gz_bridge` needs 66% at 1440 and 54% at 1280.
#[test]
fn fit_zoom_is_the_largest_zoom_up_to_100_percent_that_fits_the_frame() {
    for selection in [
        GraphSelection::Node(node("fsm_demo_node")),
        GraphSelection::Node(node("ros_gz_bridge")),
    ] {
        let mut state = fsm_demo();
        state.selection = selection.clone();
        let at = |zoom| state.diagram(Scope::AroundSelection, zoom);
        for frame in [FRAME_1440, FRAME_1280] {
            let fit = at(1.).fit_zoom(frame);
            let case = format!("{selection:?} in {frame:?}: {fit}");
            assert!((0.75..=1.).contains(&fit), "{case}");
            let fits = |d: &Diagram| d.width <= frame.0 + 0.01 && d.height <= frame.1 + 0.01;
            assert!(fit == ZOOM_FIT_MIN || fits(&at(fit)), "{case}");
            assert!(
                fit == 1. || !fits(&at(fit + 0.01)),
                "{case} is not the largest"
            );
        }
        // The fsm demo is wider than the 1280 frame at 100% (#171 review).
        assert!(at(1.).fit_zoom(FRAME_1280) < 1.);
    }
    // A drawing that fits stays at 100%; one that needs less than 75% stops there (#358).
    let state = fsm_demo();
    assert_eq!(
        state
            .diagram(Scope::AroundSelection, 1.)
            .fit_zoom((4000., 4000.)),
        1.
    );
    assert_eq!(
        state.diagram(Scope::AllTopics, 1.).fit_zoom((100., 100.)),
        0.75
    );
}

/// #358: in a split pane at its 320 px minimum, `Fit` keeps every node name
/// at 9 px or more, and the part of the drawing that does not fit scrolls.
#[test]
fn fit_in_a_minimum_split_pane_keeps_node_names_readable() {
    use rosm_workbench::layout::PANE_MIN_WIDTH;
    use rosm_workbench::tokens::{SIZE_SECONDARY, VIEW_PADDING};
    // The pane less the view padding on both sides and the frame's hairlines,
    // as FRAME_1280 is measured; the height of the 1280 frame.
    let frame = (PANE_MIN_WIDTH - 2. * VIEW_PADDING[1] - 2., FRAME_1280.1);
    let state = fsm_demo();
    for scope in [Scope::AroundSelection, Scope::AllTopics] {
        let fit = state.diagram(scope, 1.).fit_zoom(frame);
        assert_eq!(fit, ZOOM_FIT_MIN, "{scope:?}");
        assert!(fit * SIZE_SECONDARY >= 9., "{scope:?}: {fit}");
        assert!(
            state.diagram(scope, fit).width > frame.0,
            "{scope:?} scrolls"
        );
    }
}

/// G1, G4 (#174): the diagram opens fitted whenever the selection or the
/// scope changes, and the window then scrolls the frame to its top-left;
/// a zoom the user set stays while both are the same.
#[test]
fn a_new_selection_or_scope_applies_the_fitted_zoom() {
    use rosm_workbench::views::GraphZoom;
    let mut state = fsm_demo();
    let mut zoom = GraphZoom::default();
    assert_eq!(zoom.zoom, 1.);
    // No frame laid out yet: nothing to fit.
    assert!(!zoom.follow(&state, Scope::AroundSelection, (0., 0.)));
    let fitted = |state: &WorkbenchState, scope| state.diagram(scope, 1.).fit_zoom(FRAME_1280);
    assert!(zoom.follow(&state, Scope::AroundSelection, FRAME_1280));
    assert_eq!(zoom.zoom, fitted(&state, Scope::AroundSelection));
    assert!(zoom.zoom < 1.);
    zoom.zoom = 2.;
    assert!(!zoom.follow(&state, Scope::AroundSelection, FRAME_1280));
    assert_eq!(zoom.zoom, 2.);
    state.selection = GraphSelection::Topic("/clock".into());
    assert!(zoom.follow(&state, Scope::AroundSelection, FRAME_1280));
    assert_eq!(zoom.zoom, fitted(&state, Scope::AroundSelection));
    zoom.zoom = 2.;
    assert!(zoom.follow(&state, Scope::AllTopics, FRAME_1280));
    assert_eq!(zoom.zoom, fitted(&state, Scope::AllTopics));
    // `Fit` fits again with the same selection and scope.
    zoom.zoom = 2.;
    zoom.fit(&state, Scope::AllTopics, FRAME_1280);
    assert_eq!(zoom.zoom, fitted(&state, Scope::AllTopics));
    // A resized frame fits again (round 3 of #171: 1440 to 1280 kept 88%).
    zoom.zoom = 2.;
    assert!(zoom.follow(&state, Scope::AllTopics, FRAME_1440));
    assert_eq!(
        zoom.zoom,
        state.diagram(Scope::AllTopics, 1.).fit_zoom(FRAME_1440)
    );
}

/// G3 (#174): a topic whose type discovery does not report has no type on
/// its box's second line, which starts with the rate and no comma.
#[test]
fn a_topic_with_an_unknown_type_starts_its_second_line_with_the_rate() {
    let mut state = WorkbenchState::default();
    state.graph = Some(json!({
        "nodes": [{"name": "talker", "namespace": "/"}],
        "topics": [
            {"name": "/imu", "types": [], "publishers": [endpoint("talker")], "subscribers": []},
            {"name": "/odom", "types": [""], "publishers": [endpoint("talker")], "subscribers": []},
        ],
    }));
    let diagram = state.diagram(Scope::AllTopics, 1.);
    for name in ["/imu", "/odom"] {
        let b = find(&diagram, name);
        assert_eq!(b.short_type, None, "{name}");
        assert_eq!(b.detail, "rate not measured, no subscriber", "{name}");
    }
}

/// Round 3b of #171 (#175): at 100% the `/parameter_events` box cut the
/// last letter of `no subscriber`. A topic box with a long second line is
/// the long width, a short one keeps the topic width.
#[test]
fn a_topic_box_with_a_long_second_line_is_wide() {
    use rosm_workbench::tokens;
    let diagram = fsm_demo().diagram(Scope::AllTopics, 1.);
    let events = find(&diagram, "/parameter_events");
    assert_eq!(events.detail, "on event, quiet, no subscriber");
    assert_eq!(events.width, tokens::TOPIC_BOX_WIDTH_LONG);
    let scan = find(&diagram, "/scan");
    assert_eq!(scan.detail, "rate not measured");
    assert_eq!(scan.width, tokens::TOPIC_BOX_WIDTH);
    assert!(events.width > scan.width);
    assert_no_crossing(&diagram);
}

/// G6 (#175): Cmd-wheel zoom keeps the diagram point under the pointer
/// fixed. The frame is scrolled 100 right and 50 down (offset -100, -50) and
/// the pointer is at (200, 100) in it: the point under it is (300, 150) at
/// 100%, (600, 300) at 200%, so the frame scrolls to (400, 200).
#[test]
fn cmd_wheel_zoom_keeps_the_point_under_the_pointer() {
    use rosm_workbench::views::wheel_zoom;
    // 100 px of wheel doubles the zoom.
    assert_eq!(
        wheel_zoom(1., (-100., -50.), (200., 100.), 100.),
        (2., (-400., -200.))
    );
    // Zooming out from there puts the same point back under the pointer.
    assert_eq!(
        wheel_zoom(2., (-400., -200.), (200., 100.), -50.),
        (1., (-100., -50.))
    );
    // At 200% the zoom stops, and the frame does not move.
    assert_eq!(
        wheel_zoom(2., (-400., -200.), (200., 100.), 10.),
        (2., (-400., -200.))
    );
}

/// G6 (#175 review): the window clamps the scroll offset to the drawing's
/// size less the frame's outer size, which is the 1200 x 700 inside plus
/// its hairline border, and it does this again on every frame. From a
/// drawing smaller than the frame at 80% (1000 x 500 at 100%), Cmd-wheel to
/// 100% with the pointer at (640, 320) needs the offset (-160, -80). The
/// drawing grows to 1362 x 782 so that offset stays in range frame after
/// frame (round 4b: sized to the inside only, each frame lost the 2 px of
/// border until the offset was 0).
#[test]
fn cmd_wheel_zoom_from_a_drawing_smaller_than_the_frame_keeps_the_point() {
    use rosm_workbench::views::{wheel_zoom, zoom_extent};
    let frame = (1200., 700.);
    let outer = (1202., 702.);
    let (zoom, start) = wheel_zoom(0.8, (0., 0.), (640., 320.), 25.);
    assert_eq!((zoom, start), (1., (-160., -80.)));
    assert_eq!(zoom_extent((1000., 500.), frame, start), (1362., 782.));
    let mut offset = start;
    for _ in 0..30 {
        let extent = zoom_extent((1000., 500.), frame, offset);
        let clamp = |o: f32, extent: f32, outer: f32| o.clamp(-(extent - outer).max(0.), 0.);
        offset = (
            clamp(offset.0, extent.0, outer.0),
            clamp(offset.1, extent.1, outer.1),
        );
    }
    assert_eq!(offset, start);
    // Scrolled back to the start, the drawing fills the frame's outer size.
    assert_eq!(zoom_extent((1000., 500.), frame, (0., 0.)), outer);
    assert_eq!(
        zoom_extent((1500., 900.), frame, (-100., 0.)),
        (1500., 900.)
    );
}

/// G2 (#175): with `/ros_gz_bridge` selected its output edges fanned out
/// from one point and bunched in one lane. Each edge that changes height
/// now climbs or falls in its own upright lane inside the gap between the
/// bridge and its topic, and no two lanes share an x. The farthest
/// topic turns first, so no turn crosses another edge's level stretch.
#[test]
fn each_fan_out_edge_from_one_box_has_its_own_lane() {
    let mut state = fsm_demo();
    state.selection = GraphSelection::Node(node("ros_gz_bridge"));
    let diagram = state.diagram(Scope::AroundSelection, 1.);
    let bridge = diagram
        .boxes
        .iter()
        .position(|b| b.name == "/ros_gz_bridge")
        .unwrap();
    let out: Vec<_> = diagram
        .edges
        .iter()
        .filter(|e| e.from == bridge && !e.return_path)
        .collect();
    assert!(
        out.len() >= 6,
        "the bridge publishes to {} topics",
        out.len()
    );
    // The edges into the column next to the bridge.
    let next = out
        .iter()
        .map(|e| e.points.last().unwrap().0)
        .fold(f32::MAX, f32::min);
    let mut lanes = Vec::new();
    for edge in &out {
        let (start, end) = (edge.points[0], *edge.points.last().unwrap());
        if start.1 == end.1 || end.0 != next {
            continue;
        }
        // Every stretch is level or upright, so the window draws no curve.
        assert!(
            edge.points
                .windows(2)
                .all(|s| s[0].0 == s[1].0 || s[0].1 == s[1].1),
            "{:?}",
            edge.points
        );
        let upright: Vec<f32> = edge
            .points
            .windows(2)
            .filter(|s| s[0].0 == s[1].0)
            .map(|s| s[0].0)
            .collect();
        assert_eq!(upright.len(), 1, "{:?}", edge.points);
        assert!(
            start.0 < upright[0] && upright[0] < end.0,
            "{:?}",
            edge.points
        );
        lanes.push(upright[0]);
    }
    // /clock, /odom, /joint_states and /imu; /scan is level, /tf is further.
    assert_eq!(lanes.len(), 4, "{lanes:?}");
    let mut sorted = lanes.clone();
    sorted.sort_by(f32::total_cmp);
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        lanes.len(),
        "two edges share a lane: {lanes:?}"
    );
    // In route order the topics go down the column, so the lanes go left.
    assert!(lanes.windows(2).all(|w| w[0] > w[1]), "{lanes:?}");
    assert_no_crossing(&diagram);
}
