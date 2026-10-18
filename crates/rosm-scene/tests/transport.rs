use rosm_scene::{FrameDescriptor, MAX_SLOT_BYTES};

fn frame() -> FrameDescriptor {
    serde_json::from_value(serde_json::json!({
        "version":1,"slot":0,"lease":1,"sequence":1,"run_generation":1,
        "size_generation":1,"width":2,"height":2,"stride":8,"length":16,
        "format":"BGRA8","color_space":"sRGB","alpha":"opaque",
        "capture_ns":100,"dropped":0
    }))
    .unwrap()
}

#[test]
fn caller_rejects_a_descriptor_that_could_read_outside_its_lease() {
    let mut descriptor = frame();
    assert_eq!(descriptor.validate(1, 1).unwrap(), 0..16);
    descriptor.length = MAX_SLOT_BYTES + 1;
    assert!(descriptor.validate(1, 1).is_err());
}

#[test]
fn stale_or_incompatible_frames_never_become_presentable() {
    let valid = frame();
    assert!(valid.validate(2, 1).is_err());
    assert!(valid.validate(1, 2).is_err());
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("slot", serde_json::json!(3)),
        ("width", serde_json::json!(0)),
        ("height", serde_json::json!(1081)),
        ("stride", serde_json::json!(4)),
        ("length", serde_json::json!(15)),
        ("lease", serde_json::json!(0)),
        ("sequence", serde_json::json!(0)),
        ("format", serde_json::json!("RGB8")),
        ("alpha", serde_json::json!("premultiplied")),
        ("color_space", serde_json::json!("linear")),
    ] {
        let mut descriptor = serde_json::to_value(&valid).unwrap();
        descriptor[field] = value;
        let invalid: FrameDescriptor = serde_json::from_value(descriptor).unwrap();
        assert!(invalid.validate(1, 1).is_err(), "accepted invalid {field}");
    }
}
