//! Drives the same controller used by GPUI against a selected native workspace.
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::{View, WorkbenchState},
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
fn wait(
    controller: &Controller,
    output: &std::path::Path,
    name: &str,
    predicate: impl Fn(&WorkbenchState) -> bool,
) -> WorkbenchState {
    let start = Instant::now();
    loop {
        let state = controller.snapshot();
        if predicate(&state) {
            fs::write(
                output.join(format!("{name}.json")),
                serde_json::to_vec_pretty(&state).unwrap(),
            )
            .unwrap();
            return state;
        }
        if start.elapsed() > Duration::from_secs(180) {
            fs::write(
                output.join(format!("{name}-failure.json")),
                serde_json::to_vec_pretty(&state).unwrap(),
            )
            .unwrap();
            panic!("timed out {name}: {:?}", state.diagnostic);
        }
        thread::sleep(Duration::from_millis(100));
    }
}
struct ExternalPeer(std::process::Child);
impl Drop for ExternalPeer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    assert_eq!(
        args.len(),
        5,
        "workspace selection program supervisor evidence"
    );
    let output = &args[4];
    fs::create_dir(output).unwrap();
    let startup = Startup {
        workspace: Some(args[0].clone()),
        selection: Some(args[1].clone()),
        program: Some(args[2].clone()),
        supervisor: Some(args[3].clone()),
        evidence_root: Some(output.join("runs")),
        ..Default::default()
    };
    fs::write(
        output.join("startup.json"),
        serde_json::to_vec_pretty(&startup).unwrap(),
    )
    .unwrap();
    fs::write(output.join("provenance.json"),serde_json::to_vec_pretty(&json!({"revision":std::process::Command::new("git").args(["rev-parse","HEAD"]).output().unwrap().stdout,"qualification":"local native controller; GUI walkthrough separately required"})).unwrap()).unwrap();
    let controller = Controller::start(startup.clone());
    let opened = wait(&controller, output, "opened", |s| {
        s.preview.is_some() && s.entrypoint.is_some()
    });
    let build_preview = opened.preview.unwrap()["build"].clone();
    assert!(
        !PathBuf::from(build_preview["evidence"].as_str().unwrap()).exists(),
        "preview launched a build"
    );
    controller.send(Command::Build);
    let built = wait(&controller, output, "built", |s| {
        s.build_ready && !s.owned_active
    });
    let build_command: serde_json::Value = serde_json::from_reader(
        fs::File::open(
            PathBuf::from(build_preview["evidence"].as_str().unwrap()).join("command.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        build_preview["command"], build_command,
        "build differs from reviewed command"
    );
    let build_context =
        PathBuf::from(build_preview["evidence"].as_str().unwrap()).join("built-context.json");
    let context: serde_json::Value =
        serde_json::from_reader(fs::File::open(&build_context).unwrap()).unwrap();
    let peer_source = output.join("external_peer.py");
    fs::write(&peer_source,"import rclpy\nrclpy.init()\nnode=rclpy.create_node('workbench_independent_peer')\nrclpy.spin(node)\n").unwrap();
    let environment = context["environment"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str().unwrap()))
        .collect::<Vec<_>>();
    let mut peer = ExternalPeer(
        std::process::Command::new(
            PathBuf::from(context["selection"]["runtime_prefix"].as_str().unwrap())
                .join("bin/python"),
        )
        .args(["-I", "-B", "-u"])
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../workers/workspace_program.py"))
        .arg(build_context)
        .arg(&peer_source)
        .env_clear()
        .envs(environment)
        .env("ROS_LOG_DIR", output.join("external-ros-logs"))
        .current_dir(&args[0])
        .stdin(std::process::Stdio::null())
        .stdout(fs::File::create(output.join("external.stdout")).unwrap())
        .stderr(fs::File::create(output.join("external.stderr")).unwrap())
        .spawn()
        .unwrap(),
    );
    let run_preview = built.preview.unwrap()["program"].clone();
    assert!(
        !PathBuf::from(run_preview["evidence"].as_str().unwrap()).exists(),
        "preview launched the program"
    );
    controller.send(Command::Start);
    wait(&controller, output, "started", |s| {
        s.owned_active && s.log.iter().any(|l| l.contains("published custom reading"))
    });
    wait(&controller, output, "connected", |s| s.context.is_some());
    for _ in 0..30 {
        controller.send(Command::Graph);
        thread::sleep(Duration::from_millis(250));
        if controller
            .snapshot()
            .graph
            .as_ref()
            .is_some_and(|g| g.to_string().contains("ordinary_reading"))
        {
            break;
        }
    }
    wait(&controller, output, "graph", |s| {
        s.graph
            .as_ref()
            .is_some_and(|g| g.to_string().contains("ordinary_reading"))
    });
    controller.send(Command::Sample {
        name: "/ordinary_reading".into(),
        kind: "ordinary_interfaces/msg/Reading".into(),
    });
    wait(&controller, output, "sample", |s| {
        s.sample
            .as_ref()
            .is_some_and(|v| v.to_string().contains("native custom interface"))
    });
    let run_command: serde_json::Value = serde_json::from_reader(
        fs::File::open(
            PathBuf::from(run_preview["evidence"].as_str().unwrap()).join("command.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        run_preview["command"], run_command,
        "program differs from reviewed command"
    );
    let observer_identity = controller.snapshot().context;
    controller.send(Command::Stop);
    let stopped = wait(&controller, output, "stopped", |s| {
        !s.owned_active && s.runs.iter().any(|r| r["kind"] == "run")
    });
    assert_eq!(
        stopped.context, observer_identity,
        "stopping a program closed its independent workspace observer"
    );
    controller.send(Command::Graph);
    thread::sleep(Duration::from_millis(300));
    assert!(controller.snapshot().context.is_some());
    assert!(
        controller.snapshot().diagnostic.is_none(),
        "independent graph request failed after Stop"
    );
    assert!(
        peer.0.try_wait().unwrap().is_none(),
        "Stop killed an independent ROS peer"
    );
    let discovery_deadline = Instant::now() + Duration::from_secs(15);
    loop {
        controller.send(Command::Graph);
        thread::sleep(Duration::from_millis(250));
        let snapshot = controller.snapshot();
        if snapshot.graph.as_ref().is_some_and(|g| {
            g.to_string().contains("workbench_independent_peer")
                && !g.to_string().contains("ordinary_owned_program")
        }) {
            fs::write(
                output.join("independent-observer-after-stop.json"),
                serde_json::to_vec_pretty(&snapshot).unwrap(),
            )
            .unwrap();
            break;
        }
        assert!(
            Instant::now() < discovery_deadline,
            "independent graph did not refresh after Stop"
        );
    }
    let id = stopped.runs.iter().find(|r| r["kind"] == "run").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    controller.send(Command::History(id));
    wait(&controller, output, "historical", |s| {
        s.view == View::Runs && s.historical.is_some() && !s.can_stop()
    });
    drop(controller);
    let reopened = Controller::start(startup);
    wait(&reopened, output, "reopened", |s| {
        s.runs.len() >= 2 && s.runs.iter().all(|r| r["historical"] == true)
    });
    fs::write(output.join("result.json"),b"{\"passed\":[\"open\",\"exact build/program preview and reserved paths\",\"build\",\"owned Python\",\"graph\",\"custom message\",\"stop preserves observer and independent native peer\",\"historical reload\"]}").unwrap();
    println!("{}", output.display());
}
