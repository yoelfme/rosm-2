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
    wait(&controller, output, "opened", |s| {
        s.preview.is_some() && s.entrypoint.is_some()
    });
    controller.send(Command::Build);
    wait(&controller, output, "built", |s| {
        s.build_ready && !s.owned_active
    });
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
    controller.send(Command::Stop);
    let stopped = wait(&controller, output, "stopped", |s| {
        !s.owned_active && s.runs.iter().any(|r| r["kind"] == "run")
    });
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
    fs::write(output.join("result.json"),b"{\"passed\":[\"open\",\"build\",\"owned Python\",\"graph\",\"custom message\",\"stop\",\"historical reload\"]}").unwrap();
    println!("{}", output.display());
}
