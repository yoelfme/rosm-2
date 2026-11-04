//! Native controller proof; no synthetic scene or ROS observations.
mod support;
use rosm_scene::CameraCommand;
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::{WorkbenchState, World},
};
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
fn wait(
    c: &Controller,
    out: &std::path::Path,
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
        if start.elapsed() > Duration::from_secs(120) {
            fs::write(
                out.join(format!("{name}-failure.json")),
                serde_json::to_vec_pretty(&s).unwrap(),
            )
            .unwrap();
            panic!("{name}: {:?}", s.diagnostic);
        }
        thread::sleep(Duration::from_millis(50));
    }
}
/// The `/clock` records in a byte copy of the live generation-1 bag: a hint
/// only (reset.md); opening the live file can lock out the recorder's writer.
fn recorded_clock(out: &std::path::Path) -> u64 {
    let Some(database) = fs::read_dir(out.join("runs"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|run| fs::read_dir(run.path().join("coordinator/bag-g1")).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|e| e == "db3"))
    else {
        return 0;
    };
    let copy = out.join("live-copy.db3");
    let counted = fs::copy(&database, &copy).ok().and_then(|_| {
        std::process::Command::new("/usr/bin/sqlite3")
            .arg("-readonly")
            .arg(&copy)
            .arg("SELECT COUNT(*) FROM messages JOIN topics ON topics.id=messages.topic_id WHERE topics.name='/clock'")
            .output()
            .ok()
    });
    let _ = fs::remove_file(&copy);
    counted
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(0)
}
fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(|path| {
            let path = PathBuf::from(path);
            if path.is_absolute() {
                path
            } else {
                std::env::current_dir().unwrap().join(path)
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(args.len(), 3, "startup simulation output");
    let out = &args[2];
    fs::create_dir(out).unwrap();
    let mut startup: Startup = serde_json::from_reader(fs::File::open(&args[0]).unwrap()).unwrap();
    let configuration: serde_json::Value =
        serde_json::from_reader(fs::File::open(&args[1]).unwrap()).unwrap();
    // The bridge is on when the configuration declares its mapping set (#191).
    let bridge_enabled = configuration.get("bridge").is_some();
    let imu_topic = configuration.get("bridge").and_then(|bridge| {
        let set: rosm_bridge::MappingSet = serde_json::from_value(bridge.clone()).unwrap();
        set.mappings
            .into_iter()
            .find(|m| m.kind == rosm_bridge::MappingKind::Imu)
            .map(|m| m.ros_topic)
    });
    startup.evidence_root = Some(out.join("runs"));
    startup.start_simulation = None;
    let c = Controller::start(startup);
    wait(&c, out, "opened", |s| s.workspace.is_some());
    c.send(Command::Simulation(args[1].clone()));
    let live = wait(&c, out, "live-frame", |s| s.frame.is_some());
    let generation = live
        .scene_identity
        .as_ref()
        .unwrap()
        .run
        .as_ref()
        .unwrap()
        .generation;
    // Open leaves the world paused (#193); the coordinator's start resumes it.
    wait(&c, out, "opened-paused", |s| s.world == World::Paused);
    c.send(Command::StartSimulation);
    wait(&c, out, "started", |s| s.world == World::Running);
    if bridge_enabled {
        let bridged = wait(&c, out, "bridge-connected", |s| {
            s.bridge.as_ref().is_some_and(|b| {
                b.state == "connected"
                    && b.ros["counters"].as_object().is_some_and(|counters| {
                        counters
                            .values()
                            .any(|c| c["published"].as_u64().unwrap_or(0) > 0)
                    })
            })
        });
        assert_eq!(
            bridged.bridge.as_ref().unwrap().identity,
            live.scene_identity.clone().unwrap()
        );
        let config: serde_json::Value = serde_json::from_reader(
            fs::File::open(
                PathBuf::from(bridged.bridge_evidence.as_ref().unwrap()).join("bridge.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let selected = bridged.observation_selection.as_ref().unwrap();
        assert_eq!(
            config["config"]["ros_selection"]["runtime_prefix"],
            selected["runtime_prefix"]
        );
        assert_eq!(
            config["config"]["ros_selection"]["domain"],
            selected["domain"]
        );
        assert_eq!(
            config["config"]["ros_selection"]["run"],
            serde_json::json!(bridged.bridge.as_ref().unwrap().identity.run)
        );
    }
    if let Some(topic) = &imu_topic {
        wait(&c, out, "native-observer-ready", |s| s.context.is_some());
        support::wait_for_graph(&c, out, "imu-graph", Duration::from_secs(120), |s| {
            s.graph.as_ref().is_some_and(|g| {
                g["topics"]
                    .as_array()
                    .is_some_and(|topics| topics.iter().any(|t| t["name"].as_str() == Some(topic)))
            })
        });
        c.send(Command::Sample {
            name: topic.clone(),
            kind: "sensor_msgs/msg/Imu".into(),
        });
        let inspected = wait(&c, out, "native-imu-sample", |s| {
            assert!(
                s.diagnostic
                    .as_ref()
                    .is_none_or(|d| !d.starts_with("Observation Failure")),
                "native IMU sample failed: {:?}",
                s.diagnostic
            );
            s.sample
                .as_ref()
                .is_some_and(|sample| sample["topic"].as_str() == Some(topic))
        });
        let sample = inspected.sample.unwrap();
        assert_eq!(sample["type"], "sensor_msgs/msg/Imu");
        assert!(sample["value"]["orientation"].is_object());
        assert!(sample["value"]["angular_velocity"].is_object());
        assert!(sample["value"]["linear_acceleration"].is_object());
        assert!(
            sample["value"]["header"]["stamp"]["sec"]
                .as_i64()
                .unwrap_or(0)
                > 0
                || sample["value"]["header"]["stamp"]["nanosec"]
                    .as_u64()
                    .unwrap_or(0)
                    > 0
        );
        assert!(!sample["verified_publishers"].as_array().unwrap().is_empty());
    }
    c.send(Command::Pause);
    wait(&c, out, "paused", |s| s.world == World::Paused);
    c.send(Command::Camera(CameraCommand::Orbit { x: 40., y: 10. }));
    c.send(Command::Camera(CameraCommand::Resize {
        width: 640,
        height: 360,
    }));
    wait(&c, out, "resized", |s| {
        s.frame_descriptor
            .as_ref()
            .is_some_and(|f| f.width == 640 && f.height == 360)
    });
    c.send(Command::Resume);
    wait(&c, out, "resumed", |s| s.world == World::Running);
    let fault_proof = std::env::var_os("ROSM_CHECK_BRIDGE_SUPERVISOR_DEATH").is_some();
    let mut cleanup_path = None;
    if fault_proof {
        assert!(bridge_enabled);
        let snapshot = c.snapshot();
        let evidence =
            PathBuf::from(snapshot.bridge_evidence.as_ref().unwrap()).join("ros/supervision");
        let journal = fs::read_to_string(evidence.join("supervisor.jsonl")).unwrap();
        let events = journal
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .collect::<Vec<_>>();
        let supervisor = events
            .iter()
            .find(|e| e["kind"] == "journal_clock")
            .unwrap()["value"]["pid"]
            .as_u64()
            .unwrap();
        let worker = events
            .iter()
            .find(|e| e["kind"] == "event" && e["value"]["event"]["type"] == "started")
            .unwrap()["value"]["event"]["worker_pid"]
            .as_u64()
            .unwrap();
        assert!(
            std::process::Command::new("/bin/kill")
                .args(["-KILL", &supervisor.to_string()])
                .status()
                .unwrap()
                .success()
        );
        fs::write(
            out.join("supervisor-death.json"),
            serde_json::to_vec_pretty(
                &serde_json::json!({"supervisor":supervisor,"worker":worker,"evidence":evidence}),
            )
            .unwrap(),
        )
        .unwrap();
        cleanup_path = Some(evidence.join("cleanup.json"));
    }
    let records_clock = configuration["record_topics"]
        .as_array()
        .is_some_and(|topics| topics.iter().any(|t| t == "/clock"));
    if records_clock {
        // A Reset before the first stored record finalizes a valid empty
        // bag (reset.md); the bag assertion below needs one (#301).
        let started = Instant::now();
        while recorded_clock(out) == 0 {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "no recorded /clock record 30 s after Start"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }
    c.send(Command::Reset);
    if let Some(path) = cleanup_path {
        let started = Instant::now();
        loop {
            let complete = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .is_some_and(|r| r["complete"] == true);
            if complete {
                break;
            }
            let snapshot = c.snapshot();
            assert_eq!(
                snapshot.world.display(),
                "running",
                "reset dispatched before authoritative cleanup receipt"
            );
            assert!(
                snapshot
                    .scene_identity
                    .as_ref()
                    .and_then(|i| i.run.as_ref())
                    .is_none_or(|r| r.generation == generation),
                "reset raced the still-active guardian cleanup"
            );
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "guardian cleanup did not finish"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let delay_child = path
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("cleanup-delay-child.json");
        if delay_child.exists() {
            assert!(
                started.elapsed() > Duration::from_secs(5),
                "delayed owned descendant did not exercise cleanup barrier"
            );
        }
        fs::write(out.join("cleanup-confirmed.json"), fs::read(path).unwrap()).unwrap();
    }
    wait(&c, out, "reset", |s| {
        s.world == World::Paused
            && s.frame_descriptor
                .as_ref()
                .is_some_and(|f| f.run_generation == generation + 1)
    });
    if bridge_enabled {
        let reset = c.snapshot();
        assert_eq!(reset.bridge.as_ref().unwrap().state, "stopped");
        if fault_proof {
            assert!(
                reset.bridge.as_ref().unwrap().error.is_some(),
                "transport fault was erased after cleanup"
            );
        }
        assert_eq!(
            reset
                .bridge
                .as_ref()
                .unwrap()
                .identity
                .run
                .as_ref()
                .unwrap()
                .generation,
            generation
        );
        thread::sleep(Duration::from_millis(300));
        assert_eq!(
            c.snapshot().bridge.as_ref().unwrap().state,
            "stopped",
            "reset must not restart bridge"
        );
        assert!(
            c.snapshot().can_start_simulation(),
            "confirmed reset must enable the same explicit Start action as the UI"
        );
        c.send(Command::StartSimulation);
        wait(&c, out, "bridge-explicit-restart", |s| {
            s.bridge.as_ref().is_some_and(|b| {
                b.state == "connected"
                    && b.identity
                        .run
                        .as_ref()
                        .is_some_and(|r| r.generation == generation + 1)
            })
        });
    }
    c.send(Command::Stop);
    let stopped = wait(&c, out, "stopped", |s| {
        !s.is_busy()
            && s.frame.is_none()
            && (!bridge_enabled || s.bridge.as_ref().is_some_and(|b| b.state == "stopped"))
    });
    assert!(stopped.scene_identity.is_none());
    assert!(stopped.context.is_none());
    let historical = wait(&c, out, "history-stopped", |s| {
        s.runs
            .first()
            .is_some_and(|r| r["status"] == "stopped" && r["historical"] == true)
    });
    assert!(
        historical.runs[0]["bags"]["current"].is_null(),
        "historical recording presented as current"
    );
    assert!(
        historical.runs[0]["bags"]["observation_context"]
            .as_str()
            .unwrap()
            .starts_with("historical")
    );
    if records_clock {
        let directory = fs::read_dir(out.join("runs"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.is_dir()
                    && path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("simulation-")
            })
            .unwrap()
            .join("coordinator");
        // The coordinator's inspection lands in the history, not the recorder's exit record (#250).
        let history: serde_json::Value =
            serde_json::from_reader(fs::File::open(directory.join("history-g1.json")).unwrap())
                .unwrap();
        let recorded = &history["recording"];
        assert_eq!(
            recorded["inspection_exit_code"], 0,
            "recorded native Clock bag was not inspectable"
        );
        assert_eq!(
            recorded["bag"]["types"]["/clock"],
            "rosgraph_msgs/msg/Clock"
        );
        assert!(recorded["bag"]["topics"]["/clock"].as_u64().unwrap() > 0);
        assert!(recorded["bag"]["last"]["/clock"]["fields"]["clock"]["sec"].is_number());
        fs::write(
            out.join("recorded-clock-bag.json"),
            serde_json::to_vec_pretty(&recorded).unwrap(),
        )
        .unwrap();
    }
    drop(c);
    let mut passed = vec![
        "authoritative native frame",
        "observed pause/resume",
        "camera and resize",
        "reset generation",
        "stop clears pixels",
        "final stopped history",
    ];
    if bridge_enabled {
        passed.extend([
            "configured bridge identity and typed publication",
            "bridge reset stop and explicit restart",
        ]);
    }
    if fault_proof {
        passed.push("supervisor SIGKILL waits for guardian cleanup before reset and retains fault");
    }
    if imu_topic.is_some() {
        passed.push("real graph and typed IMU sample with verified publisher and source stamp");
    }
    fs::write(
        out.join("result.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"passed":passed})).unwrap(),
    )
    .unwrap();
    println!("{}", out.display());
}
