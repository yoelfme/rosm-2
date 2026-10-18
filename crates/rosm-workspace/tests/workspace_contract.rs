use std::{fs, process::Command};
#[test]
fn opening_reads_metadata_without_executing_project_code() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-open-{}", std::process::id()));
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(root.join("src/pkg/package.xml"), "<package format=\"3\"><name>example_pkg</name><version>1.2.3</version><depend>std_msgs</depend><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("src/pkg/setup.py"),
        "raise RuntimeError('MUST NOT EXECUTE')",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rosm-workspace"))
        .arg("inspect")
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["packages"][0]["name"], "example_pkg");
    assert_eq!(value["packages"][0]["dependencies"][0], "std_msgs");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_selection_reports_missing_native_dependencies_without_building() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-missing-{}", std::process::id()));
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(
        root.join("src/pkg/package.xml"),
        "<package><name>pkg</name><version>1</version></package>",
    )
    .unwrap();
    let selection = root.join("selection.json");
    fs::write(&selection, serde_json::to_vec(&serde_json::json!({"runtime_prefix": root, "runtime_lock": root.join("selection.json"), "overlays":[], "domain":71,"discovery":{"range":"LOCALHOST","static_peers":[]}, "cwd":root,"context_generation":1,"run":null})).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rosm-workspace"))
        .args(["preview"])
        .arg(&root)
        .arg(&selection)
        .arg(root.join("evidence"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("selected Python dependency unavailable")
    );
    assert!(!root.join("build").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn duplicate_names_and_malformed_manifests_fail_visibly() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-invalid-{}", std::process::id()));
    for name in ["first", "second"] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(
            root.join(name).join("package.xml"),
            "<package><name>same</name><version>1</version></package>",
        )
        .unwrap();
    }
    assert!(
        rosm_workspace::Workspace::open(&root)
            .unwrap_err()
            .contains("duplicate package")
    );
    fs::write(root.join("second/package.xml"), "<package><name>broken").unwrap();
    assert!(rosm_workspace::Workspace::open(&root).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ignored_outputs_and_directory_symlinks_do_not_discover_extra_packages() {
    let root = std::env::temp_dir().join(format!("rosm-workspace-ignore-{}", std::process::id()));
    for name in ["src/current", "install/old", "ignored/hidden"] {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(
            root.join(name).join("package.xml"),
            "<package><name>only_package</name><version>1</version></package>",
        )
        .unwrap();
    }
    fs::write(root.join("ignored/COLCON_IGNORE"), "").unwrap();
    std::os::unix::fs::symlink(root.join("src"), root.join("cycle")).unwrap();
    assert_eq!(
        rosm_workspace::Workspace::open(&root)
            .unwrap()
            .packages
            .len(),
        1
    );
    fs::remove_dir_all(root).unwrap();
}
