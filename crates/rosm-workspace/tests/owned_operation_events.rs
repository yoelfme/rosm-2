//! `OwnedOperation::poll` reads the supervisor's `events.jsonl` in bounded
//! chunks, so a `stop_escalated` envelope can be split across two polls.
use rosm_runtime::context::{Discovery, Selection};
use rosm_runtime::protocol::StopPhase;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[test]
fn a_stop_escalated_envelope_split_across_two_polls_is_still_reported() {
    let root = std::env::temp_dir().join(format!(
        "rosm-owned-events-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for dir in [
        "workspace/src/pkg",
        "assets/workers",
        "assets/scripts",
        "assets/runtime-inputs",
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/src/pkg/package.xml"),"<package><name>pkg</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    for name in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(root.join("assets/workers").join(name), "# selected asset").unwrap();
    }
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(root.join("prefix/bin/colcon"), "# metadata-only fixture").unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; never loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    let selection = Selection {
        runtime_prefix: root.join("prefix"),
        runtime_lock: root.join("runtime.lock"),
        overlays: vec![],
        domain: 86,
        discovery: Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: root.join("workspace"),
        context_generation: 1,
        run: None,
    };
    let prepared = rosm_workspace::Workspace::open(root.join("workspace"))
        .unwrap()
        .prepare_with_repository(selection, Some(&root.join("assets")))
        .unwrap();
    // The fixture prints the first half of one envelope line, then waits for
    // the owner's stop control before it prints the rest of the line.
    let supervisor = root.join("split-supervisor");
    fs::write(&supervisor, r#"#!/usr/bin/python3
import json,sys
sys.stdin.readline()
identity={'context_id':'fixture','context_generation':1,'run':None}
line=json.dumps({'stamp':{'identity':identity,'origin':'guardian','observed_ns':1,'simulation_ns':None},'event':{'type':'stop_escalated','phase':'terminate'}})
half=len(line)//2
sys.stdout.write(line[:half]);sys.stdout.flush()
assert json.loads(sys.stdin.readline())['type']=='stop'
sys.stdout.write(line[half:]+'\n');sys.stdout.flush()
"#).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let mut operation = prepared
        .start_build(&supervisor, &root.join("build"))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    let first = loop {
        let update = operation.poll().unwrap();
        if !update.events.is_empty() {
            break update;
        }
        assert!(Instant::now() < deadline, "no partial event line arrived");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(!first.events.contains('\n'), "fixture printed a whole line");
    assert_eq!(first.stop_phase, None, "a partial line must not be parsed");
    operation.stop().unwrap();
    let mut phases = Vec::new();
    loop {
        let update = operation.poll().unwrap();
        phases.extend(update.stop_phase);
        if update.finished {
            break;
        }
        assert!(Instant::now() < deadline, "fixture did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(phases, [StopPhase::Terminate]);
}
