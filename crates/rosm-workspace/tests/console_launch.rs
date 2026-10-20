//! `PreparedWorkspace::start_console` launches the console session worker
//! under the supervisor with the console role, the replica path and the
//! shell command, and records the operation as a console record (#100).
use rosm_runtime::context::{Discovery, Selection};
use rosm_runtime::supervision::{CONSOLE_ROLE, LaunchSpec};
use rosm_workspace::CommandPreview;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-console-launch-{}-{}",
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
        "runs",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let root = fs::canonicalize(root).unwrap();
    fs::write(root.join("workspace/src/pkg/package.xml"),"<package><name>pkg</name><version>1</version><export><build_type>ament_python</build_type></export></package>").unwrap();
    for name in ["workspace_operation.py", "workspace_program.py"] {
        fs::write(root.join("assets/workers").join(name), "# selected asset").unwrap();
    }
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::copy(
        repository.join("workers/console_session.py"),
        root.join("assets/workers/console_session.py"),
    )
    .unwrap();
    symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
    fs::write(root.join("prefix/bin/colcon"), "# metadata-only fixture").unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        "inert metadata; never loaded",
    )
    .unwrap();
    fs::write(root.join("runtime.lock"), "version: 6\n").unwrap();
    root
}

#[test]
fn the_console_launch_carries_the_role_the_replica_and_the_shell_command() {
    let root = fixture();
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
    // The fixture supervisor keeps the private launch frame for the test
    // and waits for the owner's stop.
    let supervisor = root.join("supervisor");
    fs::write(
        &supervisor,
        r#"#!/usr/bin/python3
import json,pathlib,sys
frame=sys.stdin.readline()
directory=pathlib.Path(sys.argv[2]).parent
(directory/'private-launch.json').write_text(frame)
for line in sys.stdin:
    if json.loads(line)['type']=='stop': break
"#,
    )
    .unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let evidence = root.join("runs/console-1-1");
    let shell = CommandPreview {
        executable: "/bin/zsh".into(),
        args: vec!["-l".into()],
        cwd: root.join("workspace"),
        environment: BTreeMap::from([
            ("HOME".to_string(), "/Users/me".to_string()),
            ("TERM".to_string(), "xterm-256color".to_string()),
        ]),
    };
    let mut operation = prepared
        .start_console(
            &supervisor,
            &evidence,
            "console-1-1",
            shell,
            Path::new("/dev/ttys999"),
        )
        .unwrap();
    assert_eq!(operation.identity().run.as_ref().unwrap().id, "console-1-1");
    let deadline = Instant::now() + Duration::from_secs(3);
    let launch = loop {
        if let Ok(text) = fs::read_to_string(evidence.join("private-launch.json")) {
            break text;
        }
        assert!(Instant::now() < deadline, "no launch frame arrived");
        std::thread::sleep(Duration::from_millis(5));
    };
    let spec: LaunchSpec = serde_json::from_str(&launch).unwrap();
    assert_eq!(spec.role, CONSOLE_ROLE);
    assert_eq!(spec.required_operations, ["console".to_string()].into());
    assert_eq!(spec.executable, root.join("prefix/bin/python"));
    assert_eq!(
        spec.args,
        [
            "-I".to_string(),
            "-B".into(),
            root.join("assets/workers/console_session.py")
                .to_string_lossy()
                .into_owned(),
            evidence.to_string_lossy().into_owned(),
            "/dev/ttys999".into(),
        ]
    );
    assert_eq!(spec.cwd, root.join("workspace"));
    let command: CommandPreview =
        serde_json::from_str(&spec.environment["ROSM_CONSOLE_COMMAND"]).unwrap();
    assert_eq!(command.executable, Path::new("/bin/zsh"));
    assert_eq!(command.environment["HOME"], "/Users/me");
    let operation_record: serde_json::Value =
        serde_json::from_slice(&fs::read(evidence.join("operation.json")).unwrap()).unwrap();
    assert_eq!(operation_record["kind"], "console");
    // The public command keeps the shell and redacts its environment values.
    let public: serde_json::Value =
        serde_json::from_slice(&fs::read(evidence.join("command.json")).unwrap()).unwrap();
    assert_eq!(public["executable"], "/bin/zsh");
    assert_eq!(public["environment"]["HOME"], "<redacted>");
    operation.stop().unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if operation.poll().unwrap().finished {
            break;
        }
        assert!(Instant::now() < deadline, "fixture did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}
