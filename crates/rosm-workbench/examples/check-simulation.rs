//! Native controller proof; no synthetic scene or ROS observations.
use rosm_scene::CameraCommand;
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    state::WorkbenchState,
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
fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    assert_eq!(args.len(), 3, "startup simulation output");
    let out = &args[2];
    fs::create_dir(out).unwrap();
    let mut startup: Startup = serde_json::from_reader(fs::File::open(&args[0]).unwrap()).unwrap();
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
    c.send(Command::Pause);
    wait(&c, out, "paused", |s| s.world_state == "paused");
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
    wait(&c, out, "resumed", |s| s.world_state == "running");
    c.send(Command::Reset);
    wait(&c, out, "reset", |s| {
        s.world_state == "paused"
            && s.frame_descriptor
                .as_ref()
                .is_some_and(|f| f.run_generation == generation + 1)
    });
    c.send(Command::Stop);
    wait(&c, out, "stopped", |s| !s.owned_active && s.frame.is_none());
    drop(c);
    fs::write(out.join("result.json"),b"{\"passed\":[\"authoritative native frame\",\"observed pause/resume\",\"camera and resize\",\"reset generation\",\"stop clears pixels\"]}").unwrap();
    println!("{}", out.display());
}
