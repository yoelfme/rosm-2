use std::fs;
#[test]
fn selected_world_metadata_drives_reset_assertions_without_fixture_names() {
    let root = std::env::temp_dir().join(format!("rosm-world-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("different.sdf");
    fs::write(&path,"<sdf version='1.9'><world name='custom_lab'><model name='different_body'><pose>1 2 3 0 0 0</pose></model></world></sdf>").unwrap();
    let world = rosm_runtime::world::describe(&path, None, None, vec![]).unwrap();
    assert_eq!(world.world, "custom_lab");
    assert_eq!(world.initial_state[0].name, "different_body");
    assert_eq!(world.initial_state[0].position, [1.0, 2.0, 3.0]);
    assert!(rosm_runtime::world::describe(&path, Some("wrong"), None, vec![]).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ambiguous_frames_and_multiple_worlds_require_explicit_selection() {
    let root = std::env::temp_dir().join(format!("rosm-world-frames-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("framed.sdf");
    fs::write(&path,"<sdf version='1.9'><world name='framed'><model name='body'><pose relative_to='platform'>0 0 1 0 0 0</pose></model></world></sdf>").unwrap();
    assert!(
        rosm_runtime::world::describe(&path, None, None, vec![])
            .unwrap_err()
            .contains("explicit world-frame")
    );
    let pose = rosm_runtime::world::InitialPose {
        name: "body".into(),
        position: [3.0, 4.0, 5.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
    };
    assert_eq!(
        rosm_runtime::world::describe(&path, None, Some(vec![pose]), vec![])
            .unwrap()
            .initial_state[0]
            .position,
        [3.0, 4.0, 5.0]
    );
    assert!(rosm_runtime::world::describe(&path, None, Some(vec![]), vec![]).is_err());
    fs::write(&path, "<sdf><world name='one'/><world name='two'/></sdf>").unwrap();
    assert!(
        rosm_runtime::world::describe(&path, Some("one"), None, vec![])
            .unwrap_err()
            .contains("exactly one")
    );
    fs::remove_dir_all(root).unwrap();
}

/// The lab's three worlds (Invimann/robotica-PIA fsm_demo at 9d5f4d9) pass
/// the reader unchanged (#199, spec #182).
#[test]
fn the_lab_worlds_pass_the_reader_unchanged() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lab-worlds");
    for (file, name, models) in [
        ("empty.sdf", "empty", 1),
        ("corridor.sdf", "corridor", 5),
        ("obstacles.sdf", "obstacles", 6),
    ] {
        let world = rosm_runtime::world::describe(&fixtures.join(file), Some(name), None, vec![])
            .unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(world.world, name);
        assert_eq!(world.initial_state.len(), models, "{file}");
    }
}

/// Gazebo reads SDF with tinyxml2, which ends a comment at the first `-->`
/// and accepts `--` inside it. The stock gz-sim `empty.sdf` has such a
/// comment (#337). A comment that never ends stays refused, as in Gazebo.
#[test]
fn a_comment_with_double_hyphens_passes_as_in_gazebo() {
    let root = std::env::temp_dir().join(format!("rosm-world-comment-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("commented.sdf");
    fs::write(
        &path,
        "<?xml version=\"1.0\" ?>\n<!--\n  gz service -s /world/w/create \\\n--reqtype a \\\n--timeout 300 --->\n<sdf version='1.9'><world name='w'><model name='m'><pose>1 0 0 0 0 0</pose></model><!-- a -- b --></world></sdf>",
    )
    .unwrap();
    let world = rosm_runtime::world::describe(&path, Some("w"), None, vec![]).unwrap();
    assert_eq!(world.initial_state[0].name, "m");
    fs::write(
        &path,
        "<?xml version=\"1.0\" ?>\n<!-- never closed\n<sdf version='1.9'><world name='w'/></sdf>",
    )
    .unwrap();
    assert!(
        rosm_runtime::world::describe(&path, None, None, vec![])
            .unwrap_err()
            .starts_with("invalid SDF")
    );
    fs::remove_dir_all(root).unwrap();
}
