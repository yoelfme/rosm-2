#[test]
fn selected_program_outcomes_do_not_terminate_the_protocol_adapter() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/program-adapter-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(
        std::process::Command::new("python3")
            .arg(root.join("scripts/check-program-adapter.py"))
            .arg("--output")
            .arg(&output)
            .status()
            .unwrap()
            .success(),
        "program adapter evidence: {}",
        output.display()
    );
}

/// The wrapper after its input closes, on a stop line and on a stale request
/// (audit 4, 10); the cases live in the Python check.
#[test]
fn the_program_wrapper_survives_a_closed_input_and_refuses_a_stale_request() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_process_wrapper.py"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "requires selected native recorder and Harmonic closures; see docs/development/reset.md"]
fn real_workers_reset_through_public_cli() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ros = std::env::var_os("ROSM_RECORDER_PREFIX").expect("set ROSM_RECORDER_PREFIX");
    let harmonic = std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX");
    let native = std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE");
    let output = root.join("target/reset-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for case in [
        // credential and program_stop return with the program beside the
        // simulation (#192); the configuration has no program since #189.
        "reset",
        "reset_at_start",
        "custom_world",
        "empty",
        "deadline",
        "recorder_stop",
        "rejection",
        "transport_timeout",
        "world_failure",
        "owner_kill",
        "supervisor_kill",
    ] {
        let status = std::process::Command::new("python3")
            .arg(root.join("scripts/check-reset.py"))
            .args(["--case", case])
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--ros-prefix")
            .arg(&ros)
            .arg("--harmonic-prefix")
            .arg(&harmonic)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(case))
            .status()
            .unwrap();
        assert!(status.success(), "native evidence: {}", output.display());
    }
    for (name, kill_guardian) in [("stale", false), ("guardian_generation", true)] {
        let mut command = std::process::Command::new("python3");
        command
            .arg(root.join("scripts/check-reset-stale.py"))
            .arg("--binary")
            .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
            .arg("--prefix")
            .arg(&harmonic)
            .arg("--native")
            .arg(&native)
            .arg("--output")
            .arg(output.join(name));
        if kill_guardian {
            command.arg("--kill-guardian");
        }
        assert!(
            command.status().unwrap().success(),
            "native transition evidence: {}",
            output.display()
        );
    }
}

#[test]
#[ignore = "requires explicit native recorder and Harmonic closures; see docs/development/reset.md"]
fn scene_only_custom_world_resets_static_and_dynamic_models() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/reset-evidence").join(format!(
        "scene-only-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/check-simulation-world.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("--ros-prefix")
        .arg(std::env::var_os("ROSM_RECORDER_PREFIX").expect("set ROSM_RECORDER_PREFIX"))
        .arg("--harmonic-prefix")
        .arg(std::env::var_os("ROSM_HARMONIC_PREFIX").expect("set ROSM_HARMONIC_PREFIX"))
        .arg("--native")
        .arg(std::env::var_os("ROSM_HARMONIC_NATIVE").expect("set ROSM_HARMONIC_NATIVE"))
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native scene-only evidence: {}",
        output.display()
    );
}

/// A static model carrying a `gpu_lidar`, and the four systems the lab's
/// worlds load: the sensors system needs the `ogre2` renderer, which only
/// loads with the declared environment (#199, spec #182, the #198 experiment).
const GPU_LIDAR_WORLD: &str = r#"<sdf version="1.9"><world name="lidar_lab">
<physics name="physics" type="ignored"><max_step_size>0.001</max_step_size><real_time_factor>1</real_time_factor></physics>
<plugin filename="gz-sim-physics-system" name="gz::sim::systems::Physics"/>
<plugin filename="gz-sim-user-commands-system" name="gz::sim::systems::UserCommands"/>
<plugin filename="gz-sim-scene-broadcaster-system" name="gz::sim::systems::SceneBroadcaster"/>
<plugin filename="gz-sim-sensors-system" name="gz::sim::systems::Sensors"><render_engine>ogre2</render_engine></plugin>
<model name="ground"><static>true</static><link name="floor"><collision name="floor"><geometry><plane><normal>0 0 1</normal><size>10 10</size></plane></geometry></collision><visual name="floor"><geometry><plane><normal>0 0 1</normal><size>10 10</size></plane></geometry></visual></link></model>
<model name="post"><static>true</static><pose>0 0 0.5 0 0 0</pose><link name="body">
<visual name="shape"><geometry><box><size>0.2 0.2 1</size></box></geometry></visual>
<sensor name="lidar" type="gpu_lidar"><pose>0 0 0.6 0 0 0</pose><topic>scan</topic><update_rate>5</update_rate><always_on>true</always_on>
<lidar><scan><horizontal><samples>90</samples><resolution>1</resolution><min_angle>-3.14</min_angle><max_angle>3.14</max_angle></horizontal></scan><range><min>0.1</min><max>5</max></range></lidar></sensor>
</link></model>
</world></sdf>"#;

#[test]
#[ignore = "requires selected native recorder and Harmonic closures; see docs/development/reset.md"]
fn a_gpu_lidar_world_reaches_ready_with_the_declared_server_environment() {
    use std::io::{BufRead, Write};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    // A copy of the binary can be named, so a rebuild of the shared target
    // during the run cannot change the program under test.
    let supervisor = std::env::var("ROSM_SUPERVISOR")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_rosm-supervisor").to_owned());
    let output = root.join("target/reset-evidence").join(format!(
        "gpu-lidar-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&output).unwrap();
    let output = std::fs::canonicalize(output).unwrap();
    std::fs::write(output.join("lidar.sdf"), GPU_LIDAR_WORLD).unwrap();
    std::fs::write(
        output.join("runtime.json"),
        serde_json::json!({
            "runtime_prefix": var("ROSM_RECORDER_PREFIX"),
            "runtime_lock": root.join("runtime-inputs/ros-recorder/pixi.lock"),
            "overlays": [], "domain": 89,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": output, "context_generation": 1, "run": null
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        output.join("lidar.json"),
        serde_json::json!({
            "version": 2, "world": "lidar.sdf",
            "harmonic_prefix": var("ROSM_HARMONIC_PREFIX"),
            "scope_topics": ["/clock"], "record_topics": []
        })
        .to_string(),
    )
    .unwrap();
    let mut child = std::process::Command::new(&supervisor)
        .arg("reset-run")
        .arg(output.join("lidar.json"))
        .arg(output.join("runtime.json"))
        .arg(var("ROSM_HARMONIC_NATIVE"))
        .arg(output.join("run"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::fs::File::create(output.join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut events = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    let ready = loop {
        assert!(
            std::time::Instant::now() < deadline,
            "no ready within 180 s: {}",
            output.display()
        );
        let line = events
            .next()
            .unwrap_or_else(|| panic!("coordinator exited before ready: {}", output.display()))
            .unwrap();
        let event: serde_json::Value = serde_json::from_str(&line).unwrap();
        if event["event"]["type"] == "ready" {
            break event;
        }
    };
    assert_eq!(
        ready["event"]["hello"]["dependencies"]["world"],
        "lidar_lab"
    );
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
    // The renderer loaded under the declared HOME (#198: Ogre logs there), and
    // the sensors system created the lidar.
    assert!(
        output.join(".rosm/home/.gz/rendering/ogre2.log").is_file(),
        "no Ogre log under the declared HOME: {}",
        output.display()
    );
    let server = std::fs::read_to_string(output.join("run/harmonic/worker.stderr")).unwrap();
    assert!(
        !server.contains("Failed to create sensor"),
        "the lidar was not created: {}",
        output.display()
    );
}

/// Opens `configuration` through a named copy of the supervisor, returns the
/// child and its event lines; the caller reads to `ready` and stops it.
fn open_reset_run(
    output: &std::path::Path,
    configuration: &std::path::Path,
) -> (
    std::process::Child,
    std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
) {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let supervisor = std::env::var("ROSM_SUPERVISOR")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_rosm-supervisor").to_owned());
    let mut child = std::process::Command::new(supervisor)
        .arg("reset-run")
        .arg(configuration)
        .arg(output.join("runtime.json"))
        .arg(var("ROSM_HARMONIC_NATIVE"))
        .arg(output.join("run"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::fs::File::create(output.join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let events = std::io::BufReader::new(child.stdout.take().unwrap());
    (child, std::io::BufRead::lines(events))
}

/// Reads events until one `kind` arrives, within 180 s.
fn next_event(
    events: &mut std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
    kind: &str,
    output: &std::path::Path,
) -> serde_json::Value {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        assert!(
            std::time::Instant::now() < deadline,
            "no {kind} within 180 s: {}",
            output.display()
        );
        let line = events
            .next()
            .unwrap_or_else(|| panic!("coordinator exited before {kind}: {}", output.display()))
            .unwrap();
        let event: serde_json::Value = serde_json::from_str(&line).unwrap();
        if event["event"]["type"] == kind {
            return event;
        }
    }
}

fn evidence(name: &str) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/reset-evidence").join(format!(
        "{name}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&output).unwrap();
    std::fs::canonicalize(output).unwrap()
}

fn write_runtime(output: &std::path::Path, prefix: &str, lock: &std::path::Path, domain: u16) {
    std::fs::write(
        output.join("runtime.json"),
        serde_json::json!({
            "runtime_prefix": prefix, "runtime_lock": lock,
            "overlays": [], "domain": domain,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": output, "context_generation": 1, "run": null
        })
        .to_string(),
    )
    .unwrap();
}

/// A box spawned into the bridge test world plus the UserCommands system
/// (#200, spec #182): after `ready`, the observed poses hold it at the
/// declared pose, and the records name it under `models`.
#[test]
#[ignore = "requires selected native recorder and Harmonic closures; see docs/development/reset.md"]
fn a_spawned_box_is_in_the_scene_state_at_its_declared_pose_before_ready() {
    use std::io::Write;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let output = evidence("spawn-box");
    write_runtime(
        &output,
        &var("ROSM_RECORDER_PREFIX"),
        &root.join("runtime-inputs/ros-recorder/pixi.lock"),
        90,
    );
    std::fs::write(
        output.join("box.sdf"),
        r#"<sdf version="1.9"><model name="box"><link name="body"><visual name="shape"><geometry><box><size>0.5 0.5 0.5</size></box></geometry></visual></link></model></sdf>"#,
    )
    .unwrap();
    std::fs::write(
        output.join("spawn.json"),
        serde_json::json!({
            "version": 2,
            "world": root.join("crates/rosm-runtime/tests/fixtures/bridge-usercommands.sdf"),
            "harmonic_prefix": var("ROSM_HARMONIC_PREFIX"),
            "scope_topics": ["/clock"], "record_topics": [],
            "models": [{"name": "crate_1", "source": "box.sdf",
                "pose": {"position": [1.0, 2.0, 0.5], "orientation": [0.0, 0.0, 0.0, 1.0]}}]
        })
        .to_string(),
    )
    .unwrap();
    let (mut child, mut events) = open_reset_run(&output, &output.join("spawn.json"));
    let ready = next_event(&mut events, "ready", &output);
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(
            serde_json::json!({"type":"request","request_id":"1","identity":ready["event"]["hello"]["identity"],
                "operation":"observe","arguments":{},"timeout_ms":30000})
            .to_string()
            .as_bytes(),
        )
        .unwrap();
    stdin.write_all(b"\n").unwrap();
    let observed = next_event(&mut events, "completed", &output);
    std::fs::write(output.join("observed.json"), observed.to_string()).unwrap();
    assert_eq!(observed["event"]["outcome"], "success", "{observed}");
    let poses = observed["event"]["detail"]["world"]["pose"]["pose"]
        .as_array()
        .unwrap();
    let spawned = poses
        .iter()
        .find(|pose| pose["name"] == "crate_1")
        .unwrap_or_else(|| panic!("no crate_1 in the observed poses: {poses:?}"));
    let position = &spawned["position"];
    assert!(
        (position["x"].as_f64().unwrap() - 1.0).abs() < 1e-3
            && (position["y"].as_f64().unwrap() - 2.0).abs() < 1e-3
            && (position["z"].as_f64().unwrap() - 0.5).abs() < 1e-3,
        "{spawned}"
    );
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
    let world: serde_json::Value =
        serde_json::from_reader(std::fs::File::open(output.join("run/world.json")).unwrap())
            .unwrap();
    assert_eq!(world["models"][0]["name"], "crate_1");
    assert_eq!(world["initial_state"].as_array().unwrap().len(), 2);
    // An unknown URI is queued by Gazebo and never lands: the open is refused
    // before `ready` naming the model and the server's error, and the
    // worker's own stop is clean.
    let output = evidence("spawn-unknown");
    write_runtime(
        &output,
        &var("ROSM_RECORDER_PREFIX"),
        &root.join("runtime-inputs/ros-recorder/pixi.lock"),
        90,
    );
    std::fs::write(
        output.join("spawn.json"),
        serde_json::json!({
            "version": 2,
            "world": root.join("crates/rosm-runtime/tests/fixtures/bridge-usercommands.sdf"),
            "harmonic_prefix": var("ROSM_HARMONIC_PREFIX"),
            "scope_topics": ["/clock"], "record_topics": [],
            "models": [{"name": "ghost", "source": "model://no_such_model",
                "pose": {"position": [0.0, 0.0, 0.5], "orientation": [0.0, 0.0, 0.0, 1.0]}}]
        })
        .to_string(),
    )
    .unwrap();
    let (mut child, mut events) = open_reset_run(&output, &output.join("spawn.json"));
    let invalidated = next_event(&mut events, "invalidated", &output);
    assert_eq!(
        invalidated["event"]["reason"],
        "spawn: Failure: model ghost: not in the scene state after 10 s; server: Error finding file [model://no_such_model]. Unable to read file: [model://no_such_model]"
    );
    assert!(!child.wait().unwrap().success());
    let worker = std::fs::read_to_string(output.join("run/harmonic/worker.stderr")).unwrap();
    assert!(
        worker.contains("Error finding file [model://no_such_model]"),
        "the Gazebo message is in the Simulation output: {}",
        output.display()
    );
}

/// Reset with a spawned model (#202, spec #182): reset-all drops spawned
/// entities, so the coordinator removes the declared models, resets and
/// respawns them while paused; the completion holds the box confirmed at its
/// declared pose and the world paused at zero, and an observe after it reads
/// the box there with simulation time still zero.
#[test]
#[ignore = "requires selected native recorder and Harmonic closures; see docs/development/reset.md"]
fn a_reset_respawns_the_declared_models_at_their_declared_pose_at_time_zero() {
    use std::io::Write;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let output = evidence("reset-respawn");
    write_runtime(
        &output,
        &var("ROSM_RECORDER_PREFIX"),
        &root.join("runtime-inputs/ros-recorder/pixi.lock"),
        90,
    );
    std::fs::write(
        output.join("box.sdf"),
        r#"<sdf version="1.9"><model name="box"><link name="body"><visual name="shape"><geometry><box><size>0.5 0.5 0.5</size></box></geometry></visual></link></model></sdf>"#,
    )
    .unwrap();
    std::fs::write(
        output.join("spawn.json"),
        serde_json::json!({
            "version": 2,
            "world": root.join("crates/rosm-runtime/tests/fixtures/bridge-usercommands.sdf"),
            "harmonic_prefix": var("ROSM_HARMONIC_PREFIX"),
            "scope_topics": ["/clock"], "record_topics": [],
            "models": [{"name": "crate_1", "source": "box.sdf",
                "pose": {"position": [1.0, 2.0, 0.5], "orientation": [0.0, 0.0, 0.0, 1.0]}}]
        })
        .to_string(),
    )
    .unwrap();
    let (mut child, mut events) = open_reset_run(&output, &output.join("spawn.json"));
    let ready = next_event(&mut events, "ready", &output);
    let mut stdin = child.stdin.take().unwrap();
    let mut request =
        |id: &str, identity: &serde_json::Value, operation: &str, arguments: serde_json::Value| {
            stdin
                .write_all(
                    serde_json::json!({"type":"request","request_id":id,"identity":identity,
                    "operation":operation,"arguments":arguments,"timeout_ms":60000})
                    .to_string()
                    .as_bytes(),
                )
                .unwrap();
            stdin.write_all(b"\n").unwrap();
        };
    request(
        "1",
        &ready["event"]["hello"]["identity"],
        "reset",
        serde_json::json!({"confirm_external": true}),
    );
    let reset = next_event(&mut events, "completed", &output);
    std::fs::write(output.join("reset.json"), reset.to_string()).unwrap();
    assert_eq!(reset["event"]["outcome"], "success", "{reset}");
    let detail = &reset["event"]["detail"];
    assert_eq!(detail["world"]["state"], "paused", "{detail}");
    assert_eq!(detail["world"]["simulation_ns"], 0, "{detail}");
    assert_eq!(detail["models"][0]["name"], "crate_1", "{detail}");
    assert_eq!(detail["models"][0]["confirmed"], true, "{detail}");
    // The reset moved the run to the next generation; its identity is the one
    // later requests carry.
    request("2", &detail["identity"], "observe", serde_json::json!({}));
    let observed = next_event(&mut events, "completed", &output);
    std::fs::write(output.join("observed.json"), observed.to_string()).unwrap();
    assert_eq!(observed["event"]["outcome"], "success", "{observed}");
    let world = &observed["event"]["detail"]["world"];
    assert_eq!(world["simulation_ns"], 0, "{world}");
    let poses = world["pose"]["pose"].as_array().unwrap();
    let spawned = poses
        .iter()
        .find(|pose| pose["name"] == "crate_1")
        .unwrap_or_else(|| panic!("no crate_1 in the observed poses after reset: {poses:?}"));
    let position = &spawned["position"];
    assert!(
        (position["x"].as_f64().unwrap() - 1.0).abs() < 1e-3
            && (position["y"].as_f64().unwrap() - 2.0).abs() < 1e-3
            && (position["z"].as_f64().unwrap() - 0.5).abs() < 1e-3,
        "{spawned}"
    );
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
}

/// `model://turtlebot3_burger` spawned from the fsm-demo example environment
/// into the lab's empty world advertises `/scan` in Gazebo (#200, spec #182):
/// the URI resolves through the environment's `share/<package>/models` entry
/// and the sensors system creates the lidar. `ROSM_HARMONIC_NATIVE` is the
/// native relocated to that prefix (docs/development/reset.md).
#[test]
#[ignore = "requires the fsm-demo example environment; set ROSM_EXAMPLE_PREFIX and ROSM_HARMONIC_NATIVE"]
fn the_burger_spawned_from_the_example_environment_advertises_scan() {
    use std::io::Write;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::path::PathBuf::from(
        std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"),
    );
    let output = evidence("spawn-burger");
    write_runtime(
        &output,
        prefix.to_str().unwrap(),
        &prefix.join("../../../pixi.lock"),
        91,
    );
    std::fs::write(
        output.join("burger.json"),
        serde_json::json!({
            "version": 2,
            "world": root.join("crates/rosm-runtime/tests/fixtures/lab-worlds/empty.sdf"),
            "scope_topics": ["/clock"], "record_topics": [],
            "models": [{"name": "turtlebot3_burger", "source": "model://turtlebot3_burger",
                "pose": {"position": [0.5, 0.0, 0.01], "orientation": [0.0, 0.0, 0.0, 1.0]}}]
        })
        .to_string(),
    )
    .unwrap();
    let (mut child, mut events) = open_reset_run(&output, &output.join("burger.json"));
    let ready = next_event(&mut events, "ready", &output);
    let partition = ready["event"]["hello"]["dependencies"]["partition"]
        .as_str()
        .unwrap();
    let topics = std::process::Command::new(prefix.join("bin/gz"))
        .args(["topic", "-l"])
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
        )
        .env("CONDA_PREFIX", &prefix)
        .env("GZ_PARTITION", partition)
        .env("GZ_IP", "127.0.0.1")
        .env("HOME", &output)
        .output()
        .unwrap();
    let topics = String::from_utf8_lossy(&topics.stdout).into_owned();
    std::fs::write(output.join("topics.txt"), &topics).unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
    assert!(
        topics.lines().any(|topic| topic == "/scan"),
        "no /scan in the Gazebo topics: {topics}"
    );
}

/// robot_state_publisher with the TurtleBot3 Burger URDF runs as a helper of
/// the simulation (#201, spec #182) against the fsm-demo example's one
/// environment: `/robot_description` and `/tf_static` have publishers in the
/// simulation's ROS context, observed through the coordinator's scope, and
/// the helper's exit is recorded when the simulation stops.
#[test]
#[ignore = "requires the example environment and the relocated Harmonic native; see docs/development/reset.md"]
fn robot_state_publisher_runs_as_a_helper_and_publishes_in_the_simulation_context() {
    use std::io::{BufRead, Write};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let prefix = std::path::PathBuf::from(var("ROSM_EXAMPLE_PREFIX"));
    let supervisor = std::env::var("ROSM_SUPERVISOR")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_rosm-supervisor").to_owned());
    let output = root.join("target/reset-evidence").join(format!(
        "helper-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&output).unwrap();
    let output = std::fs::canonicalize(output).unwrap();
    // The URDF beside the configuration: the helper runs from that folder.
    std::fs::copy(
        prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"),
        output.join("turtlebot3_burger.urdf"),
    )
    .unwrap();
    std::fs::write(
        output.join("runtime.json"),
        serde_json::json!({
            "runtime_prefix": prefix, "runtime_lock": prefix.join("../../../pixi.lock"),
            "overlays": [], "domain": 96,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": output, "context_generation": 1, "run": null
        })
        .to_string(),
    )
    .unwrap();
    // No record_topics: the example environment has no rosbag2 (#195).
    std::fs::write(
        output.join("helper.json"),
        serde_json::json!({
            "version": 2, "world": root.join("workers/bridge/world.sdf"),
            "scope_topics": ["/robot_description", "/tf_static"], "record_topics": [],
            "helpers": [{"name": "rsp", "node": "/robot_state_publisher",
                "argv": [prefix.join("lib/robot_state_publisher/robot_state_publisher"), "turtlebot3_burger.urdf"]}]
        })
        .to_string(),
    )
    .unwrap();
    let mut child = std::process::Command::new(&supervisor)
        .arg("reset-run")
        .arg(output.join("helper.json"))
        .arg(output.join("runtime.json"))
        .arg(var("ROSM_HARMONIC_NATIVE"))
        .arg(output.join("run"))
        .env("ROSM_REPOSITORY", &root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::fs::File::create(output.join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut events = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = |kind: &str| -> serde_json::Value {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "no {kind} within 180 s: {}",
                output.display()
            );
            let line = events
                .next()
                .unwrap_or_else(|| panic!("coordinator exited before {kind}: {}", output.display()))
                .unwrap();
            let event: serde_json::Value = serde_json::from_str(&line).unwrap();
            if event["event"]["type"] == kind {
                return event;
            }
        }
    };
    let ready = next("ready");
    let identity = ready["event"]["hello"]["identity"].clone();
    let mut stdin = child.stdin.take().unwrap();
    // Discovery takes a moment: observe until both scope topics have a publisher.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut request = 0;
    let publishers = loop {
        request += 1;
        stdin
            .write_all(
                format!(
                    "{}\n",
                    serde_json::json!({"type":"request","request_id":request.to_string(),"identity":identity,
                        "operation":"observe","arguments":{},"timeout_ms":20000})
                )
                .as_bytes(),
            )
            .unwrap();
        let completed = next("completed");
        assert_eq!(completed["event"]["outcome"], "success", "{completed}");
        let mut names: Vec<String> = completed["event"]["detail"]["scope"]["publishers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|topic| topic["name"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        if names == ["/robot_description", "/tf_static"] || std::time::Instant::now() > deadline {
            break names;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    };
    assert_eq!(
        publishers,
        ["/robot_description", "/tf_static"],
        "{}",
        output.display()
    );
    assert!(
        !output.join("run/processes/rsp-g1/exit.json").exists(),
        "the helper ended early: {}",
        output.display()
    );
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
    let exit: serde_json::Value = serde_json::from_slice(
        &std::fs::read(output.join("run/processes/rsp-g1/exit.json")).unwrap(),
    )
    .unwrap();
    assert!(exit["returncode"].is_i64(), "{exit}");
    let stderr = std::fs::read_to_string(output.join("run/processes/rsp-g1/stderr.log")).unwrap();
    assert!(
        stderr.contains("Robot initialized"),
        "{stderr}: {}",
        output.display()
    );
}

/// The lab's `obstacles.sdf` unchanged, `model://turtlebot3_burger` at the
/// lab's spawn point and robot_state_publisher as a helper, all from the
/// fsm-demo example environment (#203, spec #182): Ready advertises `/scan`
/// in Gazebo and both helper topics in the simulation's ROS context, and a
/// Reset respawns the Burger and restarts the helper, so the same holds
/// again under generation 2.
#[test]
#[ignore = "requires the example environment and the relocated Harmonic native; see docs/development/reset.md"]
fn the_lab_world_with_the_burger_and_its_helper_is_ready_before_and_after_a_reset() {
    use std::io::Write;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::path::PathBuf::from(
        std::env::var("ROSM_EXAMPLE_PREFIX").expect("set ROSM_EXAMPLE_PREFIX"),
    );
    let output = evidence("lab-burger");
    write_runtime(
        &output,
        prefix.to_str().unwrap(),
        &prefix.join("../../../pixi.lock"),
        92,
    );
    std::fs::copy(
        prefix.join("share/turtlebot3_description/urdf/turtlebot3_burger.urdf"),
        output.join("turtlebot3_burger.urdf"),
    )
    .unwrap();
    // The pose is the lab's spawn point: sim.launch.py's `-x 0 -y 0 -z 0.01 -Y 0`.
    std::fs::write(
        output.join("lab.json"),
        serde_json::json!({
            "version": 2,
            "world": root.join("crates/rosm-runtime/tests/fixtures/lab-worlds/obstacles.sdf"),
            "scope_topics": ["/robot_description", "/tf_static"], "record_topics": [],
            "models": [{"name": "turtlebot3_burger", "source": "model://turtlebot3_burger",
                "pose": {"position": [0.0, 0.0, 0.01], "orientation": [0.0, 0.0, 0.0, 1.0]}}],
            "helpers": [{"name": "rsp", "node": "/robot_state_publisher",
                "argv": [prefix.join("lib/robot_state_publisher/robot_state_publisher"), "turtlebot3_burger.urdf"]}]
        })
        .to_string(),
    )
    .unwrap();
    let (mut child, events) = open_reset_run(&output, &output.join("lab.json"));
    // The event lines arrive over a channel, so every wait has a wall-clock
    // deadline and a rejection of the current request fails at once instead
    // of waiting for a completion that never comes.
    let (sender, events_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in events {
            if sender.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    fn next_in(
        events: &std::sync::mpsc::Receiver<String>,
        kind: &str,
        output: &std::path::Path,
    ) -> serde_json::Value {
        loop {
            let line = events
                .recv_timeout(std::time::Duration::from_secs(90))
                .unwrap_or_else(|_| panic!("no {kind} within 90 s: {}", output.display()));
            let event: serde_json::Value = serde_json::from_str(&line).unwrap();
            assert_ne!(event["event"]["type"], "rejected", "{event}");
            if event["event"]["type"] == kind {
                return event;
            }
        }
    }
    let ready = next_in(&events_rx, "ready", &output);
    let partition = ready["event"]["hello"]["dependencies"]["partition"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut stdin = child.stdin.take().unwrap();
    let mut request = 0;
    // One check per generation: `/scan` in Gazebo, both helper publishers in
    // the scope (discovery takes a moment), and the helper still running.
    let check = |stdin: &mut std::process::ChildStdin,
                 events: &std::sync::mpsc::Receiver<String>,
                 request: &mut u32,
                 identity: &serde_json::Value,
                 generation: u32| {
        let topics = std::process::Command::new(prefix.join("bin/gz"))
            .args(["topic", "-l"])
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
            )
            .env("CONDA_PREFIX", &prefix)
            .env("GZ_PARTITION", &partition)
            .env("GZ_IP", "127.0.0.1")
            .env("HOME", &output)
            .output()
            .unwrap();
        let topics = String::from_utf8_lossy(&topics.stdout).into_owned();
        std::fs::write(output.join(format!("topics-g{generation}.txt")), &topics).unwrap();
        assert!(
            topics.lines().any(|topic| topic == "/scan"),
            "no /scan in the Gazebo topics of generation {generation}: {topics}"
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let publishers = loop {
            *request += 1;
            stdin
                .write_all(
                    format!(
                        "{}\n",
                        serde_json::json!({"type":"request","request_id":request.to_string(),"identity":identity,
                            "operation":"observe","arguments":{},"timeout_ms":20000})
                    )
                    .as_bytes(),
                )
                .unwrap();
            let completed = next_in(events, "completed", &output);
            assert_eq!(completed["event"]["outcome"], "success", "{completed}");
            let mut names: Vec<String> = completed["event"]["detail"]["scope"]["publishers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|topic| topic["name"].as_str().unwrap().to_owned())
                .collect();
            names.sort();
            if names == ["/robot_description", "/tf_static"] || std::time::Instant::now() > deadline
            {
                break names;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        };
        assert_eq!(
            publishers,
            ["/robot_description", "/tf_static"],
            "generation {generation}: {}",
            output.display()
        );
        assert!(
            !output
                .join(format!("run/processes/rsp-g{generation}/exit.json"))
                .exists(),
            "the helper of generation {generation} ended early: {}",
            output.display()
        );
    };
    let identity = ready["event"]["hello"]["identity"].clone();
    check(&mut stdin, &events_rx, &mut request, &identity, 1);
    request += 1;
    stdin
        .write_all(
            format!(
                "{}\n",
                serde_json::json!({"type":"request","request_id":request.to_string(),"identity":identity,
                    "operation":"reset","arguments":{"confirm_external": true},"timeout_ms":60000})
            )
            .as_bytes(),
        )
        .unwrap();
    let reset = next_in(&events_rx, "completed", &output);
    std::fs::write(output.join("reset.json"), reset.to_string()).unwrap();
    assert_eq!(reset["event"]["outcome"], "success", "{reset}");
    let detail = &reset["event"]["detail"];
    assert_eq!(detail["world"]["state"], "paused", "{detail}");
    assert_eq!(detail["world"]["simulation_ns"], 0, "{detail}");
    assert_eq!(detail["models"][0]["name"], "turtlebot3_burger", "{detail}");
    assert_eq!(detail["models"][0]["confirmed"], true, "{detail}");
    check(&mut stdin, &events_rx, &mut request, &detail["identity"], 2);
    stdin.write_all(b"{\"type\":\"stop\"}\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}: {}", output.display());
}

/// The recorder check reads the prefix's own environment of a lock with a
/// second environment, as e2e-pilot's `train` (#232).
#[test]
fn recorder_input_check_reads_one_environment_of_the_lock() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_recorder_inputs.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
