use rosm_bridge::{MappingKind, MappingSet};
use serde_json::json;
#[test]
fn unsupported_and_ambiguous_mappings_are_rejected_before_launch() {
    let valid = json!({"version":1,"mappings":[{"id":"imu","kind":"imu","gz_topic":"/sensor/imu","ros_topic":"/imu","frame_id":"body/imu","entity":null,"qos":{"reliability":"best_effort","depth":16}}]});
    let mappings: MappingSet = serde_json::from_value(valid.clone()).unwrap();
    assert!(mappings.validate().is_ok());
    let mut bad = valid.clone();
    bad["version"] = json!(2);
    assert!(
        serde_json::from_value::<MappingSet>(bad)
            .unwrap()
            .validate()
            .is_err()
    );
    let mut bad = valid.clone();
    bad["mappings"][0]["kind"] = json!("point_cloud");
    assert!(serde_json::from_value::<MappingSet>(bad).is_err());
    let mut duplicate = valid.clone();
    duplicate["mappings"]
        .as_array_mut()
        .unwrap()
        .push(valid["mappings"][0].clone());
    assert!(
        serde_json::from_value::<MappingSet>(duplicate)
            .unwrap()
            .validate()
            .is_err()
    );
    // An absent frame_id copies the frame of the Gazebo header at run time (#322).
    let mut without_frame = valid;
    without_frame["mappings"][0]["frame_id"] = serde_json::Value::Null;
    serde_json::from_value::<MappingSet>(without_frame.clone())
        .unwrap()
        .validate()
        .unwrap();
    // A pose has no Gazebo header frame to copy, so it still declares one.
    without_frame["mappings"][0]["kind"] = json!("pose");
    without_frame["mappings"][0]["entity"] = json!("robot");
    let error = serde_json::from_value::<MappingSet>(without_frame)
        .unwrap()
        .validate()
        .unwrap_err()
        .to_string();
    assert!(error.contains("frame_id"), "{error}");
}

/// An `odometry` mapping declares its frames (#209, spec #185); an absent
/// `frame_id` copies the Gazebo header's (#322); `child_frame_id` is
/// optional and belongs to odometry alone.
#[test]
fn odometry_declares_its_frames_and_a_missing_frame_id_is_refused_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"odom","kind":"odometry","gz_topic":"/odom","ros_topic":"/odom",
        "frame_id":"odom","child_frame_id":"base_footprint","qos":{"reliability":"best_effort","depth":16}}]});
    let mappings: MappingSet = serde_json::from_value(valid.clone()).unwrap();
    mappings.validate().unwrap();
    let mut without_child = valid.clone();
    without_child["mappings"][0]["child_frame_id"] = serde_json::Value::Null;
    serde_json::from_value::<MappingSet>(without_child)
        .unwrap()
        .validate()
        .unwrap();
    let mut without_frame = valid.clone();
    without_frame["mappings"][0]["frame_id"] = serde_json::Value::Null;
    serde_json::from_value::<MappingSet>(without_frame)
        .unwrap()
        .validate()
        .unwrap();
    let mut bad_child = valid.clone();
    bad_child["mappings"][0]["child_frame_id"] = json!("base footprint!");
    let error = serde_json::from_value::<MappingSet>(bad_child)
        .unwrap()
        .validate()
        .unwrap_err()
        .to_string();
    assert_eq!(error, "odometry child_frame_id is not a valid frame name");
    let mut imu_with_child = valid;
    imu_with_child["mappings"][0]["kind"] = json!("imu");
    let error = serde_json::from_value::<MappingSet>(imu_with_child)
        .unwrap()
        .validate()
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "child_frame_id is only supported for odometry mapping"
    );
}

/// `MappingKind::ALL` is hand-maintained: the match here fails to compile
/// for a variant it does not list, and ALL holds each once, in this order.
#[test]
fn every_mapping_kind_is_in_all_once() {
    let ordinal = |kind: &MappingKind| match kind {
        MappingKind::Clock => 0,
        MappingKind::Pose => 1,
        MappingKind::Imu => 2,
        MappingKind::Twist => 3,
        MappingKind::Odometry => 4,
        MappingKind::Tf => 5,
        MappingKind::JointState => 6,
        MappingKind::LaserScan => 7,
        MappingKind::Image => 8,
        MappingKind::TwistStamped => 9,
        MappingKind::CameraInfo => 10,
        MappingKind::PointCloud2 => 11,
        MappingKind::Int32 => 12,
        MappingKind::String => 13,
        MappingKind::NavSatFix => 14,
        MappingKind::Int32ToRos => 15,
    };
    assert_eq!(MappingKind::ALL.len(), 16);
    for (index, kind) in MappingKind::ALL.iter().enumerate() {
        assert_eq!(ordinal(kind), index, "{kind:?}");
    }
}

/// A `tf` mapping declares no frame (#210, spec #185): the frames come from
/// each Pose_V entry, so `frame_id` and `child_frame_id` on it are refused by
/// name.
#[test]
fn tf_declares_no_frame_and_a_frame_id_on_it_is_refused_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"tf","kind":"tf","gz_topic":"/tf","ros_topic":"/tf",
        "frame_id":null,"entity":null,"qos":{"reliability":"reliable","depth":16}}]});
    serde_json::from_value::<MappingSet>(valid.clone())
        .unwrap()
        .validate()
        .unwrap();
    for field in ["frame_id", "child_frame_id"] {
        let mut with_frame = valid.clone();
        with_frame["mappings"][0][field] = json!("odom");
        let error = serde_json::from_value::<MappingSet>(with_frame)
            .unwrap()
            .validate()
            .unwrap_err()
            .to_string();
        assert!(error.contains(field), "{field}: {error}");
    }
}

/// A `joint_state` mapping declares no frame (#211, spec #185): the joint
/// names come from the Gazebo sample, and a `frame_id` is refused by name.
#[test]
fn joint_state_declares_no_frame_and_a_frame_id_is_refused_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"joints","kind":"joint_state","gz_topic":"/joint_states","ros_topic":"/joint_states",
        "frame_id":null,"qos":{"reliability":"best_effort","depth":64}}]});
    serde_json::from_value::<MappingSet>(valid.clone())
        .unwrap()
        .validate()
        .unwrap();
    let mut with_frame = valid;
    with_frame["mappings"][0]["frame_id"] = json!("base_link");
    let error = serde_json::from_value::<MappingSet>(with_frame)
        .unwrap()
        .validate()
        .unwrap_err()
        .to_string();
    assert!(error.contains("frame_id"), "{error}");
}

/// A `laser_scan` mapping is bulk (#213, spec #184): it declares `bulk`
/// with the ring's `buffers` (default 3) and `max_bytes`; a bulk kind
/// without `bulk` and a JSON kind with it are refused by the field's name,
/// and the ring bounds are checked.
#[test]
fn laser_scan_requires_bulk_and_a_json_kind_refuses_it_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"scan","kind":"laser_scan","gz_topic":"/bridge/scan","ros_topic":"/scan",
        "frame_id":"lidar","bulk":{"max_bytes":4096},"qos":{"reliability":"best_effort","depth":4}}]});
    let mappings: MappingSet = serde_json::from_value(valid.clone()).unwrap();
    mappings.validate().unwrap();
    assert_eq!(mappings.mappings[0].bulk.as_ref().unwrap().buffers, 3);
    let refused = |value: serde_json::Value| {
        serde_json::from_value::<MappingSet>(value)
            .unwrap()
            .validate()
            .unwrap_err()
            .to_string()
    };
    let mut without = valid.clone();
    without["mappings"][0]["bulk"] = serde_json::Value::Null;
    assert!(refused(without).contains("bulk"));
    let mut imu = valid.clone();
    imu["mappings"][0]["kind"] = json!("imu");
    assert!(refused(imu).contains("bulk"));
    for (field, value) in [
        ("buffers", 0),
        ("buffers", 17),
        ("max_bytes", 0),
        ("max_bytes", 1 << 27),
    ] {
        let mut bad = valid.clone();
        bad["mappings"][0]["bulk"][field] = json!(value);
        assert!(refused(bad).contains(field), "{field}={value}");
    }
}

/// A reliable bulk mapping declares after how many consecutive full rings
/// the bridge faults (#215, spec #184): `bulk.fault_after`, with the
/// documented default when absent; zero is refused by name.
#[test]
fn a_bulk_mapping_declares_fault_after_with_a_default_and_zero_is_refused_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"scan","kind":"laser_scan","gz_topic":"/bridge/scan","ros_topic":"/scan",
        "frame_id":"lidar","bulk":{"max_bytes":4096},"qos":{"reliability":"reliable","depth":4}}]});
    let mappings: MappingSet = serde_json::from_value(valid.clone()).unwrap();
    mappings.validate().unwrap();
    assert_eq!(
        mappings.mappings[0].bulk.as_ref().unwrap().fault_after,
        rosm_bridge::BULK_DEFAULT_FAULT_AFTER
    );
    // The written form carries it, so bridge.json gives the native the count.
    assert_eq!(
        serde_json::to_value(&mappings).unwrap()["mappings"][0]["bulk"]["fault_after"],
        json!(rosm_bridge::BULK_DEFAULT_FAULT_AFTER)
    );
    let mut zero = valid;
    zero["mappings"][0]["bulk"]["fault_after"] = json!(0);
    let error = serde_json::from_value::<MappingSet>(zero)
        .unwrap()
        .validate()
        .unwrap_err()
        .to_string();
    assert!(error.contains("fault_after"), "{error}");
}

/// An `image` mapping is bulk too (#214, spec #184): it declares `bulk`,
/// and is refused without it by the field's name; an absent `frame_id`
/// copies the camera's header frame (#322); an
/// `entity` on it is refused. It is reliable (#223): a frame fragments over
/// loopback and best effort lost most of them, so best effort is refused
/// naming the reason.
#[test]
fn image_requires_bulk_a_frame_id_and_reliable_delivery_and_is_refused_without_them_by_name() {
    let valid = json!({"version":1,"mappings":[{"id":"image","kind":"image","gz_topic":"/bridge/image","ros_topic":"/camera/image_raw",
        "frame_id":"camera","bulk":{"max_bytes":921600},"qos":{"reliability":"reliable","depth":4}}]});
    let mappings: MappingSet = serde_json::from_value(valid.clone()).unwrap();
    mappings.validate().unwrap();
    assert!(mappings.mappings[0].kind.is_bulk());
    let refused = |value: serde_json::Value| {
        serde_json::from_value::<MappingSet>(value)
            .unwrap()
            .validate()
            .unwrap_err()
            .to_string()
    };
    let mut without_bulk = valid.clone();
    without_bulk["mappings"][0]["bulk"] = serde_json::Value::Null;
    assert!(refused(without_bulk).contains("bulk"));
    let mut without_frame = valid.clone();
    without_frame["mappings"][0]["frame_id"] = serde_json::Value::Null;
    serde_json::from_value::<MappingSet>(without_frame)
        .unwrap()
        .validate()
        .unwrap();
    let mut with_entity = valid.clone();
    with_entity["mappings"][0]["entity"] = json!("camera_post");
    assert!(refused(with_entity).contains("entity"));
    let mut best_effort = valid;
    best_effort["mappings"][0]["qos"]["reliability"] = json!("best_effort");
    let error = refused(best_effort);
    assert!(
        error.contains("image requires reliable delivery"),
        "{error}"
    );
    assert!(error.contains("fragment"), "{error}");
}

fn refusal(mapping: serde_json::Value) -> Option<String> {
    let set = json!({"version":1,"mappings":[mapping]});
    serde_json::from_value::<MappingSet>(set)
        .unwrap()
        .validate()
        .err()
        .map(|e| e.to_string())
}

/// `twist_stamped` (#322) is ROS → Gazebo like `twist`: TurtleBot3 Jazzy
/// and Nav2 publish `cmd_vel` as `TwistStamped`. It takes twist's rules.
#[test]
fn twist_stamped_takes_the_twist_rules() {
    let valid = json!({"id":"cmd","kind":"twist_stamped","gz_topic":"/model/r/cmd_vel","ros_topic":"/cmd_vel",
        "frame_id":"body","qos":{"reliability":"reliable","depth":10}});
    assert_eq!(refusal(valid.clone()), None);
    let mut other_frame = valid.clone();
    other_frame["frame_id"] = json!("base_link");
    assert!(refusal(other_frame).unwrap().contains("body-frame"));
    let mut best_effort = valid;
    best_effort["qos"]["reliability"] = json!("best_effort");
    assert!(refusal(best_effort).unwrap().contains("reliable"));
}

/// `int32` and `string` (#322) are ROS → Gazebo commands without a frame:
/// a `frame_id` is refused by name, and delivery is reliable like twist.
#[test]
fn int32_and_string_declare_no_frame_and_are_reliable() {
    for kind in ["int32", "string"] {
        let valid = json!({"id":"c","kind":kind,"gz_topic":"/c","ros_topic":"/c",
            "frame_id":null,"qos":{"reliability":"reliable","depth":10}});
        assert_eq!(refusal(valid.clone()), None, "{kind}");
        let mut with_frame = valid.clone();
        with_frame["frame_id"] = json!("base_link");
        assert!(refusal(with_frame).unwrap().contains("frame_id"), "{kind}");
        let mut best_effort = valid;
        best_effort["qos"]["reliability"] = json!("best_effort");
        assert!(refusal(best_effort).unwrap().contains("reliable"), "{kind}");
    }
}

/// `int32_to_ros` (#330) is the Gazebo → ROS Int32: no frame, and best
/// effort is accepted, as on the other Gazebo → ROS kinds.
#[test]
fn int32_to_ros_declares_no_frame_and_accepts_best_effort() {
    let valid = json!({"id":"b","kind":"int32_to_ros","gz_topic":"/b","ros_topic":"/b",
        "frame_id":null,"qos":{"reliability":"best_effort","depth":10}});
    assert_eq!(refusal(valid.clone()), None);
    let mut with_frame = valid;
    with_frame["frame_id"] = json!("base_link");
    assert!(refusal(with_frame).unwrap().contains("frame_id"));
}

/// `camera_info` and `nav_sat_fix` (#322) are Gazebo → ROS with an optional
/// frame; `point_cloud2` takes the bulk ring like `laser_scan`.
#[test]
fn camera_info_nav_sat_fix_and_point_cloud2_are_gazebo_to_ros_sensors() {
    for kind in ["camera_info", "nav_sat_fix"] {
        let valid = json!({"id":"s","kind":kind,"gz_topic":"/s","ros_topic":"/s",
            "frame_id":null,"qos":{"reliability":"best_effort","depth":10}});
        assert_eq!(refusal(valid.clone()), None, "{kind}");
        let mut with_bulk = valid;
        with_bulk["bulk"] = json!({"max_bytes":4096});
        assert!(refusal(with_bulk).unwrap().contains("bulk"), "{kind}");
    }
    let cloud = json!({"id":"points","kind":"point_cloud2","gz_topic":"/lidar/points","ros_topic":"/points",
        "frame_id":null,"bulk":{"max_bytes":65536},"qos":{"reliability":"best_effort","depth":4}});
    assert_eq!(refusal(cloud.clone()), None);
    let mut without_bulk = cloud;
    without_bulk["bulk"] = serde_json::Value::Null;
    assert!(refusal(without_bulk).unwrap().contains("bulk"));
}

/// A bridge takes up to 32 mappings (#369): C21 has 17 that the converter
/// can map. A 33rd is refused with the count in the sentence.
#[test]
fn a_set_of_32_mappings_is_accepted_and_33_are_refused() {
    let set = |count: usize| {
        let mappings: Vec<_> = (0..count)
            .map(|n| json!({"id":format!("m{n}"),"kind":"int32_to_ros","gz_topic":format!("/gz/{n}"),"ros_topic":format!("/ros/{n}"),
                "frame_id":null,"entity":null,"qos":{"reliability":"reliable","depth":10}}))
            .collect();
        serde_json::from_value::<MappingSet>(json!({"version":1,"mappings":mappings})).unwrap()
    };
    set(32).validate().unwrap();
    assert_eq!(
        set(33).validate().unwrap_err().to_string(),
        "unsupported mapping version or count (1..32)"
    );
}
