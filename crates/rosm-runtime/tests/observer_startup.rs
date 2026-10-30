use rosm_runtime::protocol::{Event, Hello, Identity, Session, WorkerMessage};
use std::{thread, time::Duration};
#[test]
fn native_initialization_is_bounded_without_weakening_live_heartbeat() {
    let identity = Identity {
        context_id: "fixture".into(),
        context_generation: 1,
        run: None,
    };
    let create = |role: &str| {
        Session::new(
            identity.clone(),
            role.into(),
            ["graph".into()].into(),
            "a".repeat(64),
        )
    };
    let mut observer = create("ros_observer");
    let mut harmonic = create("harmonic");
    let never_ready_harmonic = create("harmonic");
    let ordinary = create("fixture");
    let never_ready = create("ros_observer");
    // The ROS-side bridge worker imports and initialises rclpy before its
    // Hello (#224): a 4 s cold start is inside its startup budget.
    let bridge_ros = create("bridge_ros");
    thread::sleep(Duration::from_millis(3100));
    assert!(ordinary.health_expired());
    assert!(
        !bridge_ros.health_expired(),
        "the bridge's rclpy init needs the startup budget"
    );
    assert!(
        !harmonic.health_expired(),
        "native Harmonic loading needs a startup budget"
    );
    assert!(
        !harmonic.live,
        "initializing Harmonic cannot claim readiness"
    );
    assert!(
        !observer.health_expired(),
        "cold observer imports require a distinct startup budget"
    );
    assert!(
        !observer.live,
        "initializing must never claim native readiness"
    );
    let events = observer
        .receive(WorkerMessage::Hello(Hello {
            major: 1,
            minor: 0,
            role: "ros_observer".into(),
            identity: identity.clone(),
            operations: ["graph".into()].into(),
            dependencies: [("runtime_lock_sha256".into(), "a".repeat(64))].into(),
        }))
        .unwrap();
    assert!(matches!(events[0], Event::Ready { .. }));
    harmonic
        .receive(WorkerMessage::Hello(Hello {
            major: 1,
            minor: 0,
            role: "harmonic".into(),
            identity,
            operations: ["graph".into()].into(),
            dependencies: [("runtime_lock_sha256".into(), "a".repeat(64))].into(),
        }))
        .unwrap();
    thread::sleep(Duration::from_millis(3100));
    assert!(
        harmonic.health_expired(),
        "live Harmonic retains the three-second budget"
    );
    assert!(
        observer.health_expired(),
        "live observer heartbeat must retain the 3 second limit"
    );
    assert!(
        !bridge_ros.health_expired(),
        "a 4 s rclpy init before Hello is not a fault"
    );
    thread::sleep(Duration::from_millis(5900));
    assert!(
        never_ready_harmonic.health_expired(),
        "Harmonic startup is bounded at twelve seconds"
    );
    assert!(
        never_ready.health_expired(),
        "initialization must be bounded at 12 seconds"
    );
    assert!(
        bridge_ros.health_expired(),
        "the bridge's startup is bounded at twelve seconds"
    );
}
