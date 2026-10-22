//! Public Controller operation polling, with quiet process-backed protocol peers.
//! The runtime tree is inert metadata; this does not qualify ROS or supervision.
use rosm_workbench::backend::{Command, Controller, Startup, StateRevision};
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn wait_for(
    controller: &Controller,
    predicate: impl Fn(&rosm_workbench::state::WorkbenchState) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let state = controller.snapshot();
        if predicate(&state) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "operation={}, diagnostic={:?}",
            state.owned.display(),
            state.diagnostic
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn measure_quiet_operation(controller: &Controller, operation: &str) -> usize {
    let mut revision = StateRevision::default();
    let initial = controller.snapshot_if_changed(&mut revision).unwrap();
    assert!(initial.is_busy());
    assert_eq!(initial.owned.display(), operation);
    let started = Instant::now();
    let mut polls = 0;
    let mut copies = 0;
    while started.elapsed() < Duration::from_millis(600) {
        thread::sleep(Duration::from_millis(16));
        polls += 1;
        if let Some(state) = controller.snapshot_if_changed(&mut revision) {
            copies += 1;
            assert!(state.is_busy());
            assert_eq!(state.owned, initial.owned);
            assert_eq!(state.log, initial.log, "fixture was not quiet");
        }
    }
    assert!(controller.snapshot().is_busy());
    let payload_bytes: usize = initial
        .runs
        .iter()
        .filter_map(|record| record["payload"].as_str())
        .map(str::len)
        .sum();
    println!(
        "quiet_active_snapshot: operation={operation:?} polls={polls} copied_states={copies} history_rows={} history_payload_bytes={payload_bytes} elapsed_ms={:.3}",
        initial.runs.len(),
        started.elapsed().as_secs_f64() * 1000.
    );
    copies
}

#[test]
fn quiet_owned_build_and_program_do_not_publish_unchanged_snapshots() {
    let root = std::env::temp_dir().join(format!(
        "rosm-quiet-active-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for path in [
        "workspace/pkg",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "runs",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/pkg/package.xml"),"<package><name>fixture</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    fs::write(
        root.join("workspace/program.py"),
        "# original program path; protocol peer handles this fixture",
    )
    .unwrap();
    for helper in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(
            root.join("assets/workers").join(helper),
            "# selected fixture asset",
        )
        .unwrap();
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(
        root.join("prefix/bin/colcon"),
        "# not executed by protocol peer",
    )
    .unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; not loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    let selection = root.join("selection.json");
    fs::write(&selection,json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":root.join("workspace"),"context_generation":1,"run":null}).to_string()).unwrap();
    for index in 0..100 {
        let record = root.join("runs").join(format!("old-{index}-1"));
        fs::create_dir(&record).unwrap();
        fs::write(
            record.join("workbench-run.json"),
            json!({"id":format!("old-{index}-1"),"status":"stopped","payload":"x".repeat(12000)})
                .to_string(),
        )
        .unwrap();
    }
    let supervisor = root.join("supervisor");
    fs::write(&supervisor,r#"#!/usr/bin/python3
import json,pathlib,sys,threading,time
root=pathlib.Path(__file__).parent
if sys.argv[1]=='ros-context':
 selection=json.loads(pathlib.Path(sys.argv[2]).read_text())
 identity={'context_id':'fixture-observer','context_generation':1,'run':None}
 stamp={'identity':identity,'origin':'fixture','observed_ns':1,'simulation_ns':None}
 def emit(event): print(json.dumps({'stamp':stamp,'event':event}),flush=True)
 emit({'type':'ready','hello':{'major':1,'minor':0,'role':'fixture','identity':identity,'operations':['graph'],'dependencies':{}}})
 for line in sys.stdin:
  request=json.loads(line)
  if request['type']=='stop': break
  emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':{'nodes':[],'topics':[]}})
else:
 launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
 kind=json.loads((directory/'operation.json').read_text())['kind']
 for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
 stopping=threading.Event()
 def controls():
  for line in sys.stdin:
   if json.loads(line)['type']=='stop': break
  stopping.set()
 threading.Thread(target=controls,daemon=True).start()
 (root/('started-'+kind)).write_text('quiet process active')
 finished=False;emitted=False
 def terminal():
  temporary=directory/'exit.pending';temporary.write_text('{"returncode":0}');temporary.rename(directory/'exit.json')
 while not stopping.is_set():
  if (root/('finish-'+kind)).exists() and not finished:
   if kind=='build': (directory/'install').mkdir()
   terminal();finished=True
  if (root/('emit-'+kind)).exists() and not emitted:
   with (directory/'stdout.log').open('a') as output: output.write('new visible output\n')
   emitted=True
  time.sleep(.005)
 if not finished: terminal()
"#).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let controller = Controller::start(Startup {
        workspace: Some(root.join("workspace")),
        selection: Some(selection),
        program: Some(root.join("workspace/program.py")),
        repository: Some(root.join("assets")),
        supervisor: Some(supervisor),
        evidence_root: Some(root.join("runs")),
        ..Default::default()
    });
    // The window observes by itself once the runtime is selected (#148), so
    // the quiet measurement starts after the first graph arrived.
    wait_for(&controller, |state| {
        state.preview.is_some()
            && state.runs.len() == 100
            && state.entrypoint.is_some()
            && state.graph.is_some()
    });
    controller.send(Command::Build);
    wait_for(&controller, |state| {
        state.is_busy()
            && state.owned.display() == "Building workspace…"
            && root.join("started-build").exists()
    });
    let build_copies = measure_quiet_operation(&controller, "Building workspace…");
    fs::write(root.join("finish-build"), "complete build").unwrap();
    wait_for(&controller, |state| !state.is_busy() && state.build_ready);
    controller.send(Command::Start);
    wait_for(&controller, |state| {
        state.is_busy()
            && state.owned.display() == "Owned program active"
            && state.graph.is_some()
            && root.join("started-run").exists()
    });
    let run_copies = measure_quiet_operation(&controller, "Owned program active");
    let mut cursor = StateRevision::default();
    let _ = controller.snapshot_if_changed(&mut cursor);
    fs::write(root.join("emit-run"), "emit real stdout change").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(state) = controller.snapshot_if_changed(&mut cursor)
            && state
                .log
                .iter()
                .any(|line| line.text == "new visible output")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "new program output was not published"
        );
        thread::sleep(Duration::from_millis(5));
    }
    controller.send(Command::Stop);
    wait_for(&controller, |state| {
        !state.is_busy()
            && state
                .runs
                .first()
                .is_some_and(|record| record["kind"] == "run" && record["status"] == "stopped")
    });
    assert!(
        controller.snapshot().context.is_some(),
        "ordinary Stop lost independent observation"
    );
    drop(controller);
    assert_eq!(
        (build_copies, run_copies),
        (0, 0),
        "unchanged owned-operation polls published full state snapshots"
    );
    // Retain process-backed protocol evidence for asynchronous observer owner cleanup.
}
