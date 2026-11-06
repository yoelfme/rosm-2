//! A `/rosout` message the observer receives reaches the window as one log
//! event with its stamp, node, severity and text (#154).
use rosm_runtime::protocol::{Event, Hello, Identity, RosLog, Session, WorkerMessage};

#[test]
fn a_rosout_frame_becomes_one_log_event_with_node_severity_and_stamp() {
    let identity = Identity {
        context_id: "fixture".into(),
        context_generation: 1,
        run: None,
    };
    let mut observer = Session::new(
        identity.clone(),
        "ros_observer".into(),
        ["graph".into()].into(),
        "a".repeat(64),
    );
    observer
        .receive(WorkerMessage::Hello(Hello {
            major: 1,
            minor: 0,
            role: "ros_observer".into(),
            identity,
            operations: ["graph".into()].into(),
            dependencies: [("runtime_lock_sha256".into(), "a".repeat(64))].into(),
        }))
        .unwrap();
    // The frame as the observer worker prints it.
    let frame = r#"{"type":"log","stamp":{"identity":{"context_id":"fixture","context_generation":1,"run":null},"origin":"ros_observer","observed_ns":5,"simulation_ns":null},"log":{"stamp_ns":12300000000,"node":"turtlesim","severity":"WARN","text":"Oh no! I hit the wall!","dropped":0}}"#;
    let message: WorkerMessage = serde_json::from_str(frame).unwrap();

    let events = observer.receive(message).unwrap();

    assert_eq!(events.len(), 1);
    let Event::Log(log) = &events[0] else {
        panic!("not a log event: {:?}", events[0]);
    };
    assert_eq!(
        log,
        &RosLog {
            stamp_ns: 12_300_000_000,
            node: "turtlesim".into(),
            severity: "WARN".into(),
            text: "Oh no! I hit the wall!".into(),
            dropped: 0,
        }
    );
}

/// A scene feed carries its own `type`; the event the guardian writes and
/// the window reads back keeps it apart from the event tag (#349).
#[test]
fn a_scene_feed_event_round_trips_with_its_own_type() {
    use rosm_runtime::protocol::EventEnvelope;
    let frame = r#"{"type":"scene_feed","stamp":{"identity":{"context_id":"fixture","context_generation":1,"run":null},"origin":"ros_observer","observed_ns":5,"simulation_ns":null},"feed":{"topic":"/scan","type":"sensor_msgs/msg/LaserScan","ranges":[1.0]}}"#;
    let WorkerMessage::SceneFeed { stamp, feed } = serde_json::from_str(frame).unwrap() else {
        panic!("not a scene feed");
    };
    let envelope = EventEnvelope {
        stamp,
        event: Event::SceneFeed { feed },
    };
    let line = serde_json::to_string(&envelope).unwrap();
    let back: EventEnvelope = serde_json::from_str(&line).unwrap();
    let Event::SceneFeed { feed } = back.event else {
        panic!("not a scene feed event: {line}");
    };
    assert_eq!(feed["type"], "sensor_msgs/msg/LaserScan");
}
