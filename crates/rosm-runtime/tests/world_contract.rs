use std::fs;
#[test]
fn selected_world_metadata_drives_reset_assertions_without_fixture_names() {
    let root = std::env::temp_dir().join(format!("rosm-world-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("different.sdf");
    fs::write(&path,"<sdf version='1.9'><world name='custom_lab'><model name='different_body'><pose>1 2 3 0 0 0</pose></model></world></sdf>").unwrap();
    let world = rosm_runtime::world::describe(&path, None, None).unwrap();
    assert_eq!(world.world, "custom_lab");
    assert_eq!(world.initial_state[0].name, "different_body");
    assert_eq!(world.initial_state[0].position, [1.0, 2.0, 3.0]);
    assert!(rosm_runtime::world::describe(&path, Some("wrong"), None).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ambiguous_frames_and_multiple_worlds_require_explicit_selection() {
    let root = std::env::temp_dir().join(format!("rosm-world-frames-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("framed.sdf");
    fs::write(&path,"<sdf version='1.9'><world name='framed'><model name='body'><pose relative_to='platform'>0 0 1 0 0 0</pose></model></world></sdf>").unwrap();
    assert!(
        rosm_runtime::world::describe(&path, None, None)
            .unwrap_err()
            .contains("explicit world-frame")
    );
    let pose = rosm_runtime::world::InitialPose {
        name: "body".into(),
        position: [3.0, 4.0, 5.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
    };
    assert_eq!(
        rosm_runtime::world::describe(&path, None, Some(vec![pose]))
            .unwrap()
            .initial_state[0]
            .position,
        [3.0, 4.0, 5.0]
    );
    assert!(rosm_runtime::world::describe(&path, None, Some(vec![])).is_err());
    fs::write(&path, "<sdf><world name='one'/><world name='two'/></sdf>").unwrap();
    assert!(
        rosm_runtime::world::describe(&path, Some("one"), None)
            .unwrap_err()
            .contains("exactly one")
    );
    fs::remove_dir_all(root).unwrap();
}
