//! The native proof of spec #181 on this Mac (#195): a v2 configuration
//! against the fsm-demo example's one pixi environment, a program from a
//! workspace overlay beside it, the pre-filled arguments, and `/clock`.
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::{OutputSource, StartOperation, USE_SIM_TIME_ARGUMENTS, WorkbenchState, World},
};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// One rclpy program: a node with `use_sim_time` from its arguments, a
/// best-effort `/clock` subscription (the bridge publishes best effort),
/// the first stamp and the parameter value printed. `once` exits 0 after
/// the first stamp; `spin` keeps printing one stamp a second for the window.
fn program(once: bool) -> String {
    let tail = if once {
        "    print(f'use_sim_time {node.get_parameter(\"use_sim_time\").value}', flush=True)\n    node.destroy_node()\n    rclpy.shutdown()\n"
    } else {
        "    print(f'use_sim_time {node.get_parameter(\"use_sim_time\").value}', flush=True)\n    last = time.monotonic()\n    while rclpy.ok():\n        rclpy.spin_once(node, timeout_sec=0.1)\n        if seen and time.monotonic() - last >= 1:\n            last = time.monotonic()\n            print(f'/clock {seen[-1].clock.sec}.{seen[-1].clock.nanosec:09d}', flush=True)\n"
    };
    [
        "import sys, time\nimport rclpy\nfrom rclpy.qos import QoSProfile, ReliabilityPolicy\nfrom rosgraph_msgs.msg import Clock\n\n\ndef main():\n    rclpy.init(args=sys.argv)\n    node = rclpy.create_node('clock_probe')\n    seen = []\n    node.create_subscription(Clock, '/clock', seen.append, QoSProfile(depth=4, reliability=ReliabilityPolicy.BEST_EFFORT))\n    deadline = time.monotonic() + 60\n    while not seen and time.monotonic() < deadline:\n        rclpy.spin_once(node, timeout_sec=0.1)\n    if not seen:\n        print('no /clock within 60 s', flush=True)\n        sys.exit(2)\n    print(f'first /clock stamp {seen[0].clock.sec}.{seen[0].clock.nanosec:09d}', flush=True)\n",
        tail,
    ]
    .concat()
}

/// A one-package ament_python workspace with two console scripts.
fn workspace(root: &Path) -> PathBuf {
    let workspace = root.join("workspace");
    let package = workspace.join("src/clock_probe");
    write(
        &package.join("package.xml"),
        "<?xml version=\"1.0\"?>\n<package format=\"3\"><name>clock_probe</name><version>0.0.1</version><description>Sees the simulation clock</description><maintainer email=\"dev@example.invalid\">Developer</maintainer><license>Apache-2.0</license><exec_depend>rclpy</exec_depend><exec_depend>rosgraph_msgs</exec_depend><export><build_type>ament_python</build_type></export></package>\n",
    );
    write(
        &package.join("setup.py"),
        "from setuptools import setup\n\nsetup(\n    name='clock_probe',\n    version='0.0.1',\n    packages=['clock_probe'],\n    data_files=[\n        ('share/ament_index/resource_index/packages', ['resource/clock_probe']),\n        ('share/clock_probe', ['package.xml']),\n    ],\n    entry_points={'console_scripts': ['clock_once = clock_probe.once:main', 'clock_spin = clock_probe.spin:main']},\n)\n",
    );
    write(
        &package.join("setup.cfg"),
        "[develop]\nscript_dir=$base/lib/clock_probe\n[install]\ninstall_scripts=$base/lib/clock_probe\n",
    );
    write(&package.join("resource/clock_probe"), "");
    write(&package.join("clock_probe/__init__.py"), "");
    write(&package.join("clock_probe/once.py"), &program(true));
    write(&package.join("clock_probe/spin.py"), &program(false));
    workspace
}

fn wait(
    c: &Controller,
    out: &Path,
    name: &str,
    check: impl Fn(&WorkbenchState) -> bool,
) -> WorkbenchState {
    let start = Instant::now();
    loop {
        let s = c.snapshot();
        if check(&s) {
            fs::write(
                out.join(format!("{name}.json")),
                serde_json::to_vec_pretty(&s).unwrap(),
            )
            .unwrap();
            return s;
        }
        if start.elapsed() > Duration::from_secs(180) {
            fs::write(
                out.join(format!("{name}-failure.json")),
                serde_json::to_vec_pretty(&s).unwrap(),
            )
            .unwrap();
            panic!("{name}: {:?}; evidence {}", s.diagnostic, out.display());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// `ROSM_EXAMPLE_PREFIX` is the example's `.pixi/envs/default`, both the ROS
/// prefix and the Harmonic prefix; its lock is the example's `pixi.lock`
/// three folders up. The three natives are the ones built against that
/// prefix. The supervisor is the one beside this test's target directory,
/// so `cargo build --locked --workspace` runs first. Evidence stays under
/// `target/example-environment-evidence/`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn a_v2_configuration_against_the_example_environment_runs_a_program_that_sees_the_clock() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let workspace = workspace(&root);
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":97,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":workspace,"context_generation":1,"run":null})
        .to_string(),
    );
    // No record_topics: the example environment has no rosbag2, and an empty
    // list starts no recorder (reset.rs).
    let configuration = root.join("simulation.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,"world":repository.join("workers/bridge/world.sdf"),"scope_topics":["/clock"],"record_topics":[],
            "bridge":{"version":1,"mappings":[{"id":"clock","kind":"clock","gz_topic":"/world/rosm_control/clock","ros_topic":"/clock","qos":{"reliability":"best_effort","depth":4}}]}})
        .to_string(),
    );
    let startup = Startup {
        workspace: Some(workspace.clone()),
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        repository: Some(repository),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    wait(&c, &root, "opened", |s| s.preview.is_some());
    c.send(Command::Build);
    wait(&c, &root, "built", |s| !s.is_busy() && s.build_ready);
    c.send(Command::SelectEntryPoint {
        package: "clock_probe".into(),
        name: "clock_once".into(),
    });
    wait(&c, &root, "selected", |s| {
        s.entrypoint
            .as_deref()
            .is_some_and(|p| p.ends_with("clock_once"))
    });
    c.send(Command::Simulation(configuration));
    // Open leaves the world paused; the pre-fill lands once the simulation is
    // open, and Start program is the program operation.
    let open = wait(&c, &root, "open-paused", |s| {
        s.simulation_open() && s.start_program() == (StartOperation::Program, true)
    });
    assert_eq!(open.world, World::Paused);
    assert_eq!(open.arguments.text, USE_SIM_TIME_ARGUMENTS);
    c.send(Command::Start);
    let exited = wait(&c, &root, "program-exited", |s| {
        s.owned.display() == "run exited 0" && s.world == World::Running
    });
    let record = &exited.runs[0];
    assert_eq!(record["kind"], "run", "{record}");
    // The program's lines are the Program source of the Run output; the
    // record's stdout.log is compressed once the run ends.
    let stdout: Vec<&str> = exited
        .log
        .iter()
        .filter(|line| line.source == OutputSource::Stdout)
        .map(|line| line.text.as_str())
        .collect();
    assert!(
        stdout.iter().any(|l| l.starts_with("first /clock stamp ")),
        "{stdout:?}"
    );
    assert!(stdout.contains(&"use_sim_time True"), "{stdout:?}");
    assert!(
        exited.runs.iter().any(|r| r["kind"] == "simulation"),
        "{:?}",
        exited.runs
    );
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// The lab's Burger configuration (#203) with a `bridge` field carrying the
/// odometry mapping (#209, spec #185): the window opens it, the bridge
/// connects while the world is paused, the world resumes, and an ordinary
/// rclpy node under the example environment receives `/odom` with the
/// declared frames at the DiffDrive's rate, 50 Hz by its default
/// (`odom_publisher_frequency` is not the plugin's spelling), measured on
/// the simulation stamps. Takes the variables of the test above; evidence
/// stays under `target/example-environment-evidence/lab-bridge-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_burger_s_odometry_reaches_a_ros_subscriber_at_the_diff_drive_rate() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-bridge-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":96,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    fs::copy(
        prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"),
        root.join("turtlebot3_burger.urdf"),
    )
    .unwrap();
    // The #203 configuration plus the bridge: the Burger's DiffDrive
    // advertises `/odom` absolute, with frames odom and base_footprint.
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/robot_description","/tf_static"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[{"name":"rsp","node":"/robot_state_publisher",
                "argv":[prefix.join("lib/robot_state_publisher/robot_state_publisher"),"turtlebot3_burger.urdf"]}],
            "bridge":{"version":1,"mappings":[{"id":"odom","kind":"odometry","gz_topic":"/odom","ros_topic":"/odom",
                "frame_id":"odom","child_frame_id":"base_footprint","qos":{"reliability":"best_effort","depth":16}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let connected = wait(&c, &root, "bridge-connected", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    c.send(Command::Resume);
    wait(&c, &root, "running", |s| s.world == World::Running);
    // The peer runs in the bridge's own resolved ROS context, as
    // workers/bridge/check.py runs peer.py.
    let evidence = PathBuf::from(connected.bridge_evidence.as_deref().unwrap());
    let bridge: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(evidence.join("bridge.json")).unwrap()).unwrap();
    let inputs = root.join("peer-inputs.json");
    fs::write(&inputs, bridge["resolved"].to_string()).unwrap();
    let mut peer = std::process::Command::new(prefix.join("bin/python3.12"));
    peer.args(["-I", "-B"])
        .arg(repository.join("workers/bridge/lab_peer.py"))
        .arg(&inputs)
        .arg(root.join("peer"))
        .env_clear()
        .env("ROS_LOG_DIR", root.join("peer-ros-logs"))
        .stdout(fs::File::create(root.join("peer.stdout")).unwrap())
        .stderr(fs::File::create(root.join("peer.stderr")).unwrap());
    for (key, value) in bridge["resolved"]["environment"].as_object().unwrap() {
        peer.env(key, value.as_str().unwrap());
    }
    let status = peer.status().unwrap();
    assert!(status.success(), "{status}: {}", root.display());
    let result: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("peer/result.json")).unwrap()).unwrap();
    assert!(result["received"].as_u64().unwrap() >= 101, "{result}");
    let hz = result["hz"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&hz), "{result}");
    assert_eq!(result["monotonic"], true, "{result}");
    assert_eq!(result["covariances_zero"], true, "{result}");
    assert_eq!(
        result["frames"],
        serde_json::json!([["odom", "base_footprint"]]),
        "{result}"
    );
    // Nothing overflowed the native queue at that rate.
    let after = wait(&c, &root, "bridge-after", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    let counters = &after.bridge.as_ref().unwrap().harmonic["counters"]["odom"];
    assert_eq!(counters["dropped"], 0, "{counters}");
    assert!(counters["received"].as_u64().unwrap() >= 101, "{counters}");
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// The lab's Burger configuration (#203) with a `tf` mapping on the
/// DiffDrive's `/tf` and a body-frame twist mapping on its `/cmd_vel` (#210,
/// spec #185): an ordinary rclpy node under the example environment drives the
/// robot and receives `/tf` carrying odom to base_footprint at the DiffDrive's
/// 50 Hz, the transform moving with the robot, and tf2 (`tf2_echo`, the
/// prefix's tf2_ros buffer and listener) looks odom up to base_scan through
/// the helper robot_state_publisher's `/tf_static`. Takes the variables of
/// the tests above; evidence stays under
/// `target/example-environment-evidence/lab-tf-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_burger_s_tf_carries_odom_to_base_footprint_while_cmd_vel_drives_it() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-tf-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":94,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    // The pinned description names its links `${namespace}base_scan` and so
    // on; expanded with the empty namespace (as the course's launch does
    // through xacro) the helper's static frames join the DiffDrive's
    // `base_footprint`.
    let urdf =
        fs::read_to_string(prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"))
            .unwrap();
    write(
        &root.join("turtlebot3_burger.urdf"),
        &urdf.replace("${namespace}", ""),
    );
    // The tf mapping is reliable: tf2's listener subscribes `/tf` reliably,
    // so a best-effort publisher would never reach it.
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/robot_description","/tf_static"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[{"name":"rsp","node":"/robot_state_publisher",
                "argv":[prefix.join("lib/robot_state_publisher/robot_state_publisher"),"turtlebot3_burger.urdf"]}],
            "bridge":{"version":1,"mappings":[
                {"id":"tf","kind":"tf","gz_topic":"/tf","ros_topic":"/tf","frame_id":null,"qos":{"reliability":"reliable","depth":16}},
                {"id":"cmd_vel","kind":"twist","gz_topic":"/cmd_vel","ros_topic":"/cmd_vel","frame_id":"body","qos":{"reliability":"reliable","depth":16}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let connected = wait(&c, &root, "bridge-connected", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    c.send(Command::Resume);
    wait(&c, &root, "running", |s| s.world == World::Running);
    let evidence = PathBuf::from(connected.bridge_evidence.as_deref().unwrap());
    let bridge: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(evidence.join("bridge.json")).unwrap()).unwrap();
    let inputs = root.join("peer-inputs.json");
    fs::write(&inputs, bridge["resolved"].to_string()).unwrap();
    let mut peer = std::process::Command::new(prefix.join("bin/python3.12"));
    peer.args(["-I", "-B"])
        .arg(repository.join("workers/bridge/lab_tf_peer.py"))
        .arg(&inputs)
        .arg(root.join("peer"))
        .env_clear()
        .env("ROS_LOG_DIR", root.join("peer-ros-logs"))
        .stdout(fs::File::create(root.join("peer.stdout")).unwrap())
        .stderr(fs::File::create(root.join("peer.stderr")).unwrap());
    for (key, value) in bridge["resolved"]["environment"].as_object().unwrap() {
        peer.env(key, value.as_str().unwrap());
    }
    let status = peer.status().unwrap();
    assert!(status.success(), "{status}: {}", root.display());
    let result: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("peer/result.json")).unwrap()).unwrap();
    assert!(result["received"].as_u64().unwrap() >= 151, "{result}");
    let hz = result["hz"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&hz), "{result}");
    assert_eq!(result["monotonic"], true, "{result}");
    assert_eq!(
        result["frames"],
        serde_json::json!([["odom", "base_footprint"]]),
        "{result}"
    );
    // The robot drove: the transform's translation moved between the first
    // and the last entry.
    let point = |entry: &serde_json::Value| -> Vec<f64> {
        entry["translation"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    };
    let (first, last) = (point(&result["first"]), point(&result["last"]));
    let moved = ((first[0] - last[0]).powi(2) + (first[1] - last[1]).powi(2)).sqrt();
    assert!(moved >= 0.05, "moved {moved} m: {result}");
    // tf2 resolved odom to base_scan: the bridged transform plus the URDF's
    // base_footprint to base_link (0.010 m) and base_link to base_scan
    // (0.172 m) from the helper's /tf_static.
    let lookup = point(&result["lookup"]);
    assert!((lookup[2] - 0.182).abs() < 0.01, "{result}");
    let after = wait(&c, &root, "bridge-after", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    let counters = &after.bridge.as_ref().unwrap().harmonic["counters"];
    assert_eq!(counters["tf"]["dropped"], 0, "{counters}");
    assert!(
        counters["tf"]["received"].as_u64().unwrap() >= 151,
        "{counters}"
    );
    assert!(
        counters["cmd_vel"]["published"].as_u64().unwrap() >= 10,
        "{counters}"
    );
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// The test above with a `joint_state` mapping beside the odometry (#211,
/// spec #185): the rclpy node receives `/joint_states` with the Burger's two
/// wheel joints, and robot_state_publisher, fed by it, publishes the wheel
/// transforms on `/tf`. The URDF is expanded with the prefix's xacro and an
/// empty namespace first: the pinned description's joint names carry a
/// `${namespace}` the helper would otherwise take literally
/// (first-lab-channels.md). The JointStatePublisher system writes one
/// message per 1 ms physics step; the native counters record what that
/// rate drops at the mapping's depth (#212), so only arrival is asserted.
/// Evidence stays under `target/example-environment-evidence/lab-joints-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_burger_s_joint_states_reach_a_ros_subscriber_and_robot_state_publisher_publishes_the_wheel_transforms()
 {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-joints-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":99,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    let xacro = std::process::Command::new(prefix.join("bin/xacro"))
        .arg(prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"))
        .arg("-o")
        .arg(root.join("turtlebot3_burger.urdf"))
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
        )
        .status()
        .unwrap();
    assert!(xacro.success(), "{xacro}");
    // The #203 configuration plus the bridge: the Burger's DiffDrive
    // advertises `/odom` absolute, with frames odom and base_footprint.
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/robot_description","/tf_static"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[{"name":"rsp","node":"/robot_state_publisher",
                "argv":[prefix.join("lib/robot_state_publisher/robot_state_publisher"),"turtlebot3_burger.urdf"]}],
            "bridge":{"version":1,"mappings":[{"id":"odom","kind":"odometry","gz_topic":"/odom","ros_topic":"/odom",
                "frame_id":"odom","child_frame_id":"base_footprint","qos":{"reliability":"best_effort","depth":16}},
                {"id":"joints","kind":"joint_state","gz_topic":"/joint_states","ros_topic":"/joint_states",
                "qos":{"reliability":"best_effort","depth":64}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let connected = wait(&c, &root, "bridge-connected", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    c.send(Command::Resume);
    wait(&c, &root, "running", |s| s.world == World::Running);
    // The peer runs in the bridge's own resolved ROS context, as
    // workers/bridge/check.py runs peer.py.
    let evidence = PathBuf::from(connected.bridge_evidence.as_deref().unwrap());
    let bridge: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(evidence.join("bridge.json")).unwrap()).unwrap();
    let inputs = root.join("peer-inputs.json");
    fs::write(&inputs, bridge["resolved"].to_string()).unwrap();
    let mut peer = std::process::Command::new(prefix.join("bin/python3.12"));
    peer.args(["-I", "-B"])
        .arg(repository.join("workers/bridge/lab_peer.py"))
        .arg(&inputs)
        .arg(root.join("peer"))
        .arg("joint_state")
        .env_clear()
        .env("ROS_LOG_DIR", root.join("peer-ros-logs"))
        .stdout(fs::File::create(root.join("peer.stdout")).unwrap())
        .stderr(fs::File::create(root.join("peer.stderr")).unwrap());
    for (key, value) in bridge["resolved"]["environment"].as_object().unwrap() {
        peer.env(key, value.as_str().unwrap());
    }
    let status = peer.status().unwrap();
    assert!(status.success(), "{status}: {}", root.display());
    let result: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("peer/result.json")).unwrap()).unwrap();
    assert!(result["received"].as_u64().unwrap() >= 101, "{result}");
    let hz = result["hz"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&hz), "{result}");
    assert_eq!(result["monotonic"], true, "{result}");
    assert_eq!(result["covariances_zero"], true, "{result}");
    assert_eq!(
        result["frames"],
        serde_json::json!([["odom", "base_footprint"]]),
        "{result}"
    );
    let joints = &result["joint_state"];
    assert!(joints["received"].as_u64().unwrap() >= 101, "{joints}");
    assert_eq!(joints["monotonic"], true, "{joints}");
    assert_eq!(joints["efforts_empty"], true, "{joints}");
    assert_eq!(
        joints["names"],
        serde_json::json!([["wheel_left_joint", "wheel_right_joint"]]),
        "{joints}"
    );
    assert_eq!(
        joints["wheel_transforms"],
        serde_json::json!([
            ["base_link", "wheel_left_link"],
            ["base_link", "wheel_right_link"]
        ]),
        "{joints}"
    );
    let after = wait(&c, &root, "bridge-after", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    let counters = &after.bridge.as_ref().unwrap().harmonic["counters"];
    assert!(
        counters["joints"]["received"].as_u64().unwrap() >= 101,
        "{counters}"
    );
    println!("native counters {counters}");
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// All seven kinds at once on the lab's Burger (#212, spec #185): clock,
/// pose, imu, twist, odometry, tf and joint_state mapped in the #203
/// configuration are accepted and the session starts; the peer drives
/// `/cmd_vel` and writes every topic's count and rate on the simulation
/// stamps to `peer/result.json`; the session's per-mapping counters and
/// its fault, if any, land in `bridge-after.json`. `obstacles.sdf` loads no
/// Imu system, so the imu mapping is proved silent, not rated. With the
/// relay loops waking on the next frame (#218) the run reaches its rates:
/// odom and tf at the DiffDrive's 50 Hz, joint_state above the spec's
/// 30 Hz floor out of its 1 kHz source, the reliable mappings dropping
/// nothing and no `saturated` fault. Takes the variables of the tests
/// above; evidence under `target/example-environment-evidence/lab-seven-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_burger_s_seven_kinds_reach_their_subscribers_at_their_rates_within_the_exchange_budget()
{
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-seven-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":91,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    let xacro = std::process::Command::new(prefix.join("bin/xacro"))
        .arg(prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"))
        .arg("-o")
        .arg(root.join("turtlebot3_burger.urdf"))
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
        )
        .status()
        .unwrap();
    assert!(xacro.success(), "{xacro}");
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/robot_description","/tf_static"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[{"name":"rsp","node":"/robot_state_publisher",
                "argv":[prefix.join("lib/robot_state_publisher/robot_state_publisher"),"turtlebot3_burger.urdf"]}],
            "bridge":{"version":1,"mappings":[
                {"id":"clock","kind":"clock","gz_topic":"/world/obstacles/clock","ros_topic":"/clock",
                "qos":{"reliability":"best_effort","depth":4}},
                {"id":"pose","kind":"pose","gz_topic":"/world/obstacles/dynamic_pose/info","ros_topic":"/burger/pose",
                "frame_id":"world","entity":"turtlebot3_burger","qos":{"reliability":"best_effort","depth":16}},
                {"id":"imu","kind":"imu","gz_topic":"/imu","ros_topic":"/imu",
                "frame_id":"imu_link","qos":{"reliability":"best_effort","depth":16}},
                {"id":"cmd_vel","kind":"twist","gz_topic":"/cmd_vel","ros_topic":"/cmd_vel",
                "frame_id":"body","qos":{"reliability":"reliable","depth":16}},
                {"id":"odom","kind":"odometry","gz_topic":"/odom","ros_topic":"/odom",
                "frame_id":"odom","child_frame_id":"base_footprint","qos":{"reliability":"best_effort","depth":16}},
                {"id":"tf","kind":"tf","gz_topic":"/tf","ros_topic":"/tf",
                "qos":{"reliability":"reliable","depth":16}},
                {"id":"joints","kind":"joint_state","gz_topic":"/joint_states","ros_topic":"/joint_states",
                "qos":{"reliability":"best_effort","depth":64}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let connected = wait(&c, &root, "bridge-connected", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    c.send(Command::Resume);
    wait(&c, &root, "running", |s| s.world == World::Running);
    let evidence = PathBuf::from(connected.bridge_evidence.as_deref().unwrap());
    let bridge: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(evidence.join("bridge.json")).unwrap()).unwrap();
    let inputs = root.join("peer-inputs.json");
    fs::write(&inputs, bridge["resolved"].to_string()).unwrap();
    let mut peer = std::process::Command::new(prefix.join("bin/python3.12"));
    peer.args(["-I", "-B"])
        .arg(repository.join("workers/bridge/lab_peer.py"))
        .arg(&inputs)
        .arg(root.join("peer"))
        .args(["joint_state", "seven"])
        .env_clear()
        .env("ROS_LOG_DIR", root.join("peer-ros-logs"))
        .stdout(fs::File::create(root.join("peer.stdout")).unwrap())
        .stderr(fs::File::create(root.join("peer.stderr")).unwrap());
    for (key, value) in bridge["resolved"]["environment"].as_object().unwrap() {
        peer.env(key, value.as_str().unwrap());
    }
    // The exchange cadence: ROS-side publications per second while the
    // joint queue keeps every exchange full, divided by the 16 per exchange;
    // a lower bound once the session faults and the counters freeze.
    let before = wait(&c, &root, "bridge-before", |s| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected")
    });
    let started = Instant::now();
    let status = peer.status().unwrap();
    assert!(status.success(), "{status}: {}", root.display());
    let elapsed = started.elapsed().as_secs_f64();
    // Whatever state the session is in now, connected or faulted, is the
    // evidence; the status carries the counters and the fault.
    let after = wait(&c, &root, "bridge-after", |s| s.bridge.is_some());
    let bridge_after = after.bridge.as_ref().unwrap();
    let published = |s: &WorkbenchState| -> u64 {
        s.bridge.as_ref().unwrap().ros["counters"]
            .as_object()
            .unwrap()
            .values()
            .map(|c| c["published"].as_u64().unwrap())
            .sum()
    };
    let exchanges_per_second = (published(&after) - published(&before)) as f64 / elapsed / 16.0;
    let result: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("peer/result.json")).unwrap()).unwrap();
    let kinds = &result["kinds"];
    let counters = &bridge_after.harmonic["counters"];
    let ros = &bridge_after.ros["counters"];
    println!(
        "bridge {} {:?}\nrates {kinds}\nexchanges per second at least {exchanges_per_second:.1} over {elapsed:.1} s\nnative counters {counters}\nros counters {ros}",
        bridge_after.state, bridge_after.error
    );
    assert!(
        ["connected", "faulted"].contains(&bridge_after.state.as_str()),
        "{bridge_after:?}"
    );
    assert_eq!(
        bridge_after.state == "faulted",
        bridge_after.error.is_some()
    );
    for id in ["clock", "pose", "imu", "cmd_vel", "odom", "tf", "joints"] {
        for side in [counters, ros] {
            assert!(side[id]["received"].is_u64(), "{id}: {side}");
            assert!(side[id]["dropped"].is_u64(), "{id}: {side}");
        }
    }
    for kind in ["clock", "pose", "imu", "tf", "odometry", "joint_state"] {
        assert!(kinds[kind]["received"].is_u64(), "{kind}: {kinds}");
    }
    assert_eq!(counters["imu"]["received"], 0, "{counters}");
    assert_eq!(kinds["imu"]["received"], 0, "{kinds}");
    assert_eq!(bridge_after.state, "connected", "{bridge_after:?}");
    for kind in ["odometry", "tf"] {
        let hz = kinds[kind]["hz"].as_f64().unwrap();
        assert!((45.0..=55.0).contains(&hz), "{kind} at {hz} Hz: {kinds}");
    }
    assert!(
        kinds["joint_state"]["hz"].as_f64().unwrap() >= 30.0,
        "{kinds}"
    );
    for id in ["cmd_vel", "tf"] {
        for side in [counters, ros] {
            assert_eq!(side[id]["reliability"], "reliable", "{id}: {side}");
            assert_eq!(side[id]["dropped"], 0, "{id}: {side}");
        }
    }
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// The lab's Burger configuration (#203) with a `laser_scan` mapping on the
/// Burger's `/scan` through the bulk ring (#216, spec #184): the lidar's
/// 360 ranges reach an ordinary rclpy subscriber at its 5 Hz on the
/// simulation stamps, infinite where nothing is hit, before Reset and again
/// after it under the new generation's bridge session. The window stops the
/// bridge before Reset and starts the new session on Start, so no sample
/// straddles the generations and the `historical` counter is asserted present and
/// printed, not nonzero. Takes the variables of the tests above; evidence
/// under `target/example-environment-evidence/lab-scan-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_burger_s_scan_reaches_a_ros_subscriber_through_the_bulk_ring_before_and_after_reset() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-scan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":88,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    let xacro = std::process::Command::new(prefix.join("bin/xacro"))
        .arg(prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"))
        .arg("-o")
        .arg(root.join("turtlebot3_burger.urdf"))
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
        )
        .status()
        .unwrap();
    assert!(xacro.success(), "{xacro}");
    // The #203 configuration with the lidar: 360 float32 ranges and as many
    // intensities are 2,880 bytes, so three 4 KiB buffers.
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/robot_description","/tf_static"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[{"name":"rsp","node":"/robot_state_publisher",
                "argv":[prefix.join("lib/robot_state_publisher/robot_state_publisher"),"turtlebot3_burger.urdf"]}],
            "bridge":{"version":1,"mappings":[
                {"id":"clock","kind":"clock","gz_topic":"/world/obstacles/clock","ros_topic":"/clock",
                "qos":{"reliability":"best_effort","depth":4}},
                {"id":"scan","kind":"laser_scan","gz_topic":"/scan","ros_topic":"/scan","frame_id":"base_scan",
                "qos":{"reliability":"best_effort","depth":4},"bulk":{"buffers":3,"max_bytes":4096}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let generation = |s: &WorkbenchState| {
        s.bridge
            .as_ref()
            .and_then(|b| b.identity.run.as_ref())
            .map(|run| run.generation)
    };
    // One pass per generation: the peer in the bridge's resolved ROS context.
    // The first generation opens paused and is resumed here; the second
    // runs from Start, which also starts its bridge session.
    let pass = |suffix: &str, expected_generation: u64| {
        let connected = wait(&c, &root, &format!("bridge-connected{suffix}"), |s| {
            s.bridge.as_ref().is_some_and(|b| b.state == "connected")
                && generation(s) == Some(expected_generation)
        });
        if expected_generation == 1 {
            c.send(Command::Resume);
        }
        wait(&c, &root, &format!("running{suffix}"), |s| {
            s.world == World::Running
        });
        let evidence = PathBuf::from(connected.bridge_evidence.as_deref().unwrap());
        let bridge: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(evidence.join("bridge.json")).unwrap())
                .unwrap();
        let inputs = root.join(format!("peer-inputs{suffix}.json"));
        fs::write(&inputs, bridge["resolved"].to_string()).unwrap();
        let mut peer = std::process::Command::new(prefix.join("bin/python3.12"));
        peer.args(["-I", "-B"])
            .arg(repository.join("workers/bridge/lab_peer.py"))
            .arg(&inputs)
            .arg(root.join(format!("peer{suffix}")))
            .arg("laser_scan")
            .env_clear()
            .env("ROS_LOG_DIR", root.join(format!("peer-ros-logs{suffix}")))
            .stdout(fs::File::create(root.join(format!("peer{suffix}.stdout"))).unwrap())
            .stderr(fs::File::create(root.join(format!("peer{suffix}.stderr"))).unwrap());
        for (key, value) in bridge["resolved"]["environment"].as_object().unwrap() {
            peer.env(key, value.as_str().unwrap());
        }
        let status = peer.status().unwrap();
        assert!(status.success(), "{status}: {}", root.display());
        let result: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(root.join(format!("peer{suffix}/result.json"))).unwrap(),
        )
        .unwrap();
        let scan = &result["laser_scan"];
        let after = wait(&c, &root, &format!("bridge-after{suffix}"), |s| {
            s.bridge.as_ref().is_some_and(|b| b.state == "connected")
        });
        let bridge_after = after.bridge.as_ref().unwrap();
        let counters = &bridge_after.harmonic["counters"]["scan"];
        let ros = &bridge_after.ros["counters"]["scan"];
        println!(
            "generation {expected_generation}: scan {scan}\nnative counters {counters}\nros counters {ros}"
        );
        assert!(scan["received"].as_u64().unwrap() >= 26, "{scan}");
        let hz = scan["hz"].as_f64().unwrap();
        assert!((4.5..=5.5).contains(&hz), "{scan}");
        assert_eq!(scan["monotonic"], true, "{scan}");
        assert_eq!(scan["ray_counts"], serde_json::json!([360]), "{scan}");
        assert_eq!(scan["frames"], serde_json::json!(["base_scan"]), "{scan}");
        assert!(
            scan["infinite"]
                .as_array()
                .unwrap()
                .iter()
                .all(|n| n.as_u64().unwrap() > 0),
            "every scan of the lab's open sides has infinite rays: {scan}"
        );
        assert!(
            scan["finite_span"].is_array(),
            "some ray hits a box: {scan}"
        );
        assert_eq!(counters["buffers"], 3, "{counters}");
        assert!(counters["leased"].as_u64().unwrap() <= 3, "{counters}");
        assert!(ros["published"].as_u64().unwrap() >= 26, "{ros}");
        assert!(ros["historical"].is_u64(), "{ros}");
    };
    pass("", 1);
    c.send(Command::Reset);
    wait(&c, &root, "reset-paused", |s| {
        s.world == World::Paused && s.bridge.as_ref().is_none_or(|b| b.state != "connected")
    });
    // The window starts the new generation's bridge session on Start.
    c.send(Command::StartSimulation);
    pass("-g2", 2);
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// Reset after a long bridge session restarts the bridge as it does after a
/// short one (#219): three minutes of clock and scan exchanges, then Reset,
/// then Start brings the generation-2 bridge up with its own evidence folder.
/// The window's bridge stop has 10 s; the fault was the reaper's full scan of
/// a long session's journal. Takes the variables of the tests above;
/// evidence under `target/example-environment-evidence/lab-reset-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and the three ROSM_*_NATIVE binaries"]
fn the_lab_window_s_reset_after_a_three_minute_bridge_run_restarts_the_bridge() {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let native =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "lab-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":87,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    let configuration = root.join("lab.json");
    write(
        &configuration,
        &serde_json::json!({"version":2,
            "world":repository.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics":["/clock"],"record_topics":[],
            "models":[{"name":"turtlebot3_burger","source":"model://turtlebot3_burger",
                "pose":{"position":[0.0,0.0,0.01],"orientation":[0.0,0.0,0.0,1.0]}}],
            "helpers":[],
            "bridge":{"version":1,"mappings":[
                {"id":"clock","kind":"clock","gz_topic":"/world/obstacles/clock","ros_topic":"/clock",
                "qos":{"reliability":"best_effort","depth":4}},
                {"id":"scan","kind":"laser_scan","gz_topic":"/scan","ros_topic":"/scan","frame_id":"base_scan",
                "qos":{"reliability":"best_effort","depth":4},"bulk":{"buffers":3,"max_bytes":4096}}]}})
        .to_string(),
    );
    let startup = Startup {
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository.clone()),
        scene_native: Some(native("ROSM_SCENE_NATIVE")),
        bridge_native: Some(native("ROSM_BRIDGE_NATIVE")),
        harmonic_native: Some(native("ROSM_HARMONIC_NATIVE")),
        ..Default::default()
    };
    fs::write(
        root.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    let c = Controller::start(startup);
    c.send(Command::Simulation(configuration));
    wait(&c, &root, "open-paused", |s| s.world == World::Paused);
    let generation = |s: &WorkbenchState| {
        s.bridge
            .as_ref()
            .and_then(|b| b.identity.run.as_ref())
            .map(|run| run.generation)
    };
    let connected = |s: &WorkbenchState, expected: u64| {
        s.bridge.as_ref().is_some_and(|b| b.state == "connected") && generation(s) == Some(expected)
    };
    wait(&c, &root, "bridge-connected", |s| connected(s, 1));
    c.send(Command::Resume);
    wait(&c, &root, "running", |s| s.world == World::Running);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(180) {
        thread::sleep(Duration::from_secs(1));
        let s = c.snapshot();
        assert!(connected(&s, 1), "{:?}", s.diagnostic);
    }
    let long = wait(&c, &root, "bridge-after-three-minutes", |s| connected(s, 1));
    println!(
        "after three minutes: ros counters {}",
        long.bridge.as_ref().unwrap().ros["counters"]
    );
    c.send(Command::Reset);
    let reset = wait(&c, &root, "reset-paused", |s| {
        s.world == World::Paused && s.bridge.as_ref().is_none_or(|b| b.state != "connected")
    });
    assert!(
        reset
            .diagnostic
            .as_deref()
            .is_none_or(|d| !d.contains("bridge fault")),
        "{:?}",
        reset.diagnostic
    );
    assert!(
        reset
            .bridge
            .as_ref()
            .and_then(|b| b.error.as_deref())
            .is_none(),
        "{:?}",
        reset.bridge
    );
    c.send(Command::StartSimulation);
    let second = wait(&c, &root, "bridge-connected-g2", |s| connected(s, 2));
    let evidence = PathBuf::from(second.bridge_evidence.as_deref().unwrap());
    assert!(
        evidence.join("ros/supervision/guardian.jsonl").is_file(),
        "generation-2 bridge folder {}",
        evidence.display()
    );
    c.send(Command::Stop);
    wait(&c, &root, "closed", |s| {
        !s.is_busy() && !s.simulation_open()
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// The camera fixture publisher, killed on drop.
struct Peer(std::process::Child);
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// An evidence root under `target/example-environment-evidence/<label>-*`,
/// `scripts/fixtures/ros_image_peer.py` with `peer_args` on `domain`, and a
/// workbench on the same domain with no simulation (#227, #230).
fn image_preview_lab(label: &str, domain: u32, peer_args: &[&str]) -> (PathBuf, Peer, Controller) {
    let prefix =
        PathBuf::from(std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = target
        .parent()
        .unwrap()
        .join("example-environment-evidence")
        .join(format!(
            "{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let runtime = root.join("runtime.json");
    write(
        &runtime,
        &serde_json::json!({"runtime_prefix":prefix,"runtime_lock":prefix.join("../../../pixi.lock"),"overlays":[],
            "domain":domain,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root,"context_generation":1,"run":null})
        .to_string(),
    );
    // The publisher runs in the example environment, as scripts/check-drawn-rates.py runs its peers.
    let peer = Peer(
        std::process::Command::new(prefix.join("bin/python"))
            .args(["-I", "-B"])
            .arg(repository.join("scripts/fixtures/ros_image_peer.py"))
            .args(["--name", "camera_fixture"])
            .args(peer_args)
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
            )
            .env("ROS_DOMAIN_ID", domain.to_string())
            .env("RMW_IMPLEMENTATION", "rmw_fastrtps_cpp")
            .env("ROS_AUTOMATIC_DISCOVERY_RANGE", "LOCALHOST")
            .env("AMENT_PREFIX_PATH", &prefix)
            .env("DYLD_LIBRARY_PATH", prefix.join("lib"))
            .env("ROS_LOG_DIR", root.join("peer-ros-logs"))
            .env("HOME", &root)
            .env("SKIP_DEFAULT_XML", "1")
            .stdout(fs::File::create(root.join("peer.stdout")).unwrap())
            .stderr(fs::File::create(root.join("peer.stderr")).unwrap())
            .spawn()
            .unwrap(),
    );
    let startup = Startup {
        workspace: Some(workspace(&root)),
        selection: Some(runtime),
        supervisor: Some(target.join("rosm-supervisor")),
        evidence_root: Some(root.join("runs")),
        repository: Some(repository),
        ..Default::default()
    };
    (root, peer, Controller::start(startup))
}

/// The Inspector's Image preview (#227, spec #206) against the real observer
/// in the example environment, with no simulation: a fixture publishes a
/// 640×480 `rgb8` camera at 20 Hz and a String beside it. Selecting the
/// camera shows its picture with the size, encoding and rate; the picture
/// updates at about 5 frames per second; and after 100 selection changes
/// between the camera and the String it still updates, which a leaked lease
/// per change would stop within three changes (the ring has three buffers).
/// Takes `ROSM_EXAMPLE_PREFIX` only; evidence under
/// `target/example-environment-evidence/image-preview-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX"]
fn a_selected_rgb8_camera_shows_its_live_picture_in_the_inspector_and_leaks_no_lease() {
    let (root, _peer, c) = image_preview_lab("image-preview", 86, &[]);
    let camera = "/camera/image_raw";
    wait(&c, &root, "graph", |s| {
        s.topic(camera).is_some() && s.topic("/text").is_some()
    });
    let select = |name: &str, kind: &str| {
        c.send(Command::Sample {
            name: name.into(),
            kind: kind.into(),
        })
    };
    // What the Inspector shows for the camera: the caption beside the
    // picture, the picture's first pixel, and the latest message's stamp.
    let shown = |s: &WorkbenchState| {
        let inspector = s.topic_inspector(s.topic(camera)?);
        let stamp = inspector
            .sections
            .iter()
            .find(|section| section.heading == "Latest message")?
            .aside
            .clone()?;
        let picture = s.preview_image.as_ref().filter(|p| p.topic == camera)?;
        Some((
            inspector.picture?,
            picture.pixels[..4].to_vec(),
            (picture.width, picture.height),
            stamp,
        ))
    };
    select(camera, "sensor_msgs/msg/Image");
    // The rate reads unknown until the observer has measured two frames.
    let first = wait(&c, &root, "picture", |s| {
        shown(s).is_some_and(|(caption, ..)| caption.contains(" Hz measured"))
    });
    let (caption, pixel, size, _) = shown(&first).unwrap();
    assert!(caption.starts_with("640 × 480 · rgb8 · "), "{caption}");
    // The window's texture is BGRA: r=200, g=100, b=50, opaque.
    assert_eq!(pixel, [50, 100, 200, 255]);
    assert_eq!(size, (640, 480));
    // The 20 Hz camera is drawn at about 5 frames per second.
    let mut stamps = std::collections::BTreeSet::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if let Some((.., stamp)) = shown(&c.snapshot()) {
            stamps.insert(stamp);
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!((6..=18).contains(&stamps.len()), "{stamps:?}");
    // 100 selection changes, the camera last: each change leaves a frame in
    // flight now and then, and the window releases it unseen.
    for change in 0..100 {
        if change % 2 == 0 {
            select("/text", "std_msgs/msg/String");
        } else {
            select(camera, "sensor_msgs/msg/Image");
        }
        thread::sleep(Duration::from_millis(40));
    }
    let after = wait(&c, &root, "after-changes", |s| {
        shown(s).is_some_and(|(.., stamp)| !stamps.contains(&stamp))
    });
    let (.., seen) = shown(&after).unwrap();
    wait(&c, &root, "still-live", |s| {
        shown(s).is_some_and(|(.., stamp)| stamp != seen)
    });
    drop(c);
    println!("evidence {}", root.display());
}

/// A camera that stops publishing (#230): the fixture's camera publishes
/// for 3 s and keeps its endpoint. The Inspector keeps the last picture,
/// its caption gains `frame N s old` and its accessible description's age
/// rises, so the frozen picture never reads as live. Takes
/// `ROSM_EXAMPLE_PREFIX` only; evidence under
/// `target/example-environment-evidence/image-stale-*`.
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX"]
fn a_stopped_camera_keeps_its_last_picture_marked_with_a_rising_age() {
    let (root, _peer, c) = image_preview_lab("image-stale", 83, &["--stop-after", "3"]);
    let camera = "/camera/image_raw";
    wait(&c, &root, "graph", |s| s.topic(camera).is_some());
    c.send(Command::Sample {
        name: camera.into(),
        kind: "sensor_msgs/msg/Image".into(),
    });
    // The picture, its caption and its description as the Inspector shows them.
    let shown = |s: &WorkbenchState| {
        let inspector = s.topic_inspector(s.topic(camera)?);
        s.preview_image.as_ref().filter(|p| p.topic == camera)?;
        Some((inspector.picture?, inspector.picture_description?))
    };
    wait(&c, &root, "picture", |s| shown(s).is_some());
    let stale = wait(&c, &root, "stale", |s| {
        shown(s).is_some_and(|(caption, _)| caption.contains(" s old"))
    });
    let (caption, first) = shown(&stale).unwrap();
    assert!(caption.starts_with("640 × 480 · rgb8 · "), "{caption}");
    let age = |description: &str| -> u64 {
        let words: Vec<_> = description.split(' ').collect();
        words[words.len() - 3].parse().unwrap()
    };
    assert!(first.starts_with("Camera picture of /camera/image_raw, 640 × 480, rgb8, frame "));
    thread::sleep(Duration::from_secs(2));
    let (_, later) = shown(&c.snapshot()).expect("the last picture is kept");
    assert!(age(&later) >= age(&first) + 2, "{first} then {later}");
    drop(c);
    println!("evidence {}", root.display());
}
