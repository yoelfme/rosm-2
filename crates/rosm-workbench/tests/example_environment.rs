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
