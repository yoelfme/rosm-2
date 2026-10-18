use rosm_bridge::MappingSet;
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
    bad["mappings"][0]["kind"] = json!("image");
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
    let mut bad = valid;
    bad["mappings"][0]["frame_id"] = serde_json::Value::Null;
    assert!(
        serde_json::from_value::<MappingSet>(bad)
            .unwrap()
            .validate()
            .is_err()
    );
}
