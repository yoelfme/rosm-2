//! The dependency tag rule, the RoboStack name rule and the missing
//! dependency lines the Packages view and the Build refusal share (#120).
use rosm_workspace::{Workspace, robostack_name};
use std::{fs, path::PathBuf};

fn fixture(name: &str, manifest: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-dependencies-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/pkg")).unwrap();
    fs::write(root.join("src/pkg/package.xml"), manifest).unwrap();
    root
}

/// The published fsm_demo manifest: a `test_depend` on `python3-pytest`.
const FSM_DEMO: &str = "<package format=\"3\"><name>fsm_demo</name><version>0.0.0</version>\
<depend>rclpy</depend><exec_depend>turtlesim</exec_depend><build_depend>ament_cmake</build_depend>\
<build_export_depend>std_msgs</build_export_depend><buildtool_depend>ament_python</buildtool_depend>\
<test_depend>ament_flake8</test_depend><test_depend>python3-pytest</test_depend><doc_depend>doxygen</doc_depend>\
<export><build_type>ament_python</build_type></export></package>";

#[test]
fn blocking_tags_are_dependencies_and_test_or_doc_tags_are_warnings() {
    let root = fixture("tags", FSM_DEMO);
    let workspace = Workspace::open(&root).unwrap();
    let package = &workspace.packages[0];
    assert_eq!(
        package.dependencies,
        ["ament_cmake", "ament_python", "rclpy", "std_msgs", "turtlesim"]
    );
    assert_eq!(
        package.warning_dependencies,
        ["ament_flake8", "doxygen", "python3-pytest"]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_ros_package_key_maps_to_its_robostack_name_and_a_system_key_to_none() {
    assert_eq!(
        robostack_name("turtlesim").as_deref(),
        Some("ros-jazzy-turtlesim")
    );
    assert_eq!(
        robostack_name("ros_gz_sim").as_deref(),
        Some("ros-jazzy-ros-gz-sim")
    );
    assert_eq!(robostack_name("python3-pytest"), None);
    assert_eq!(robostack_name("libboost-dev"), None);
    assert_eq!(robostack_name("Turtlesim"), None);
    assert_eq!(robostack_name(""), None);
}
