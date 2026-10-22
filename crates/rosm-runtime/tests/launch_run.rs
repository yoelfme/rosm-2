//! The supervisor executes a launch description (#130, spec #126): the
//! guardian starts every process itself, keeps a log pair and an exit file per
//! process under `processes/<name>/`, writes one merged stream with `[name]`
//! prefixes, applies on-exit shutdown and stops the whole set on one schedule.
//! The processes are shell scripts that print, sleep and exit.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn fixture(case: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-launch-run-{case}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    fs::canonicalize(root).unwrap()
}

fn script(root: &Path, name: &str, body: &str) -> String {
    let path = root.join(format!("{name}.sh"));
    fs::write(&path, body).unwrap();
    path.to_string_lossy().into_owned()
}

/// Start the real supervisor with a launch specification of `processes`; the
/// record is `root` and the supervisor folder is `root/supervisor`.
fn start(root: &Path, processes: serde_json::Value) -> (Child, ChildStdin) {
    let spec = serde_json::json!({
        "identity": {"context_id":"launch-fixture","context_generation":1,"run":{"id":"launch-1","generation":1}},
        "role": "launch_run",
        "required_operations": ["execute"],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin", "CONTEXT": "context"},
        "runtime_lock_sha256": "a".repeat(64),
        "closure": "ros",
        "launch": {"processes": processes}
    });
    start_spec(root, spec)
}

/// Start the real supervisor with `spec`.
fn start_spec(root: &Path, spec: serde_json::Value) -> (Child, ChildStdin) {
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_rosm-supervisor"))
        .arg("run-private")
        .arg(root.join("supervisor"))
        .stdin(Stdio::piped())
        .stdout(fs::File::create(root.join("events.jsonl")).unwrap())
        .stderr(fs::File::create(root.join("supervisor.stderr")).unwrap())
        .spawn()
        .unwrap();
    let mut input = supervisor.stdin.take().unwrap();
    writeln!(input, "{spec}").unwrap();
    input.flush().unwrap();
    (supervisor, input)
}

fn wait_for(root: &Path, path: &Path, seconds: u64) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "{} never appeared: {:?} {:?}",
            path.display(),
            fs::read_to_string(root.join("supervisor.stderr")),
            fs::read_to_string(root.join("supervisor/guardian.stderr")),
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn stop(input: &mut ChildStdin) {
    writeln!(input, "{{\"type\":\"stop\"}}").unwrap();
    input.flush().unwrap();
}

fn returncode(path: &Path) -> i64 {
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    value["returncode"].as_i64().unwrap()
}

fn journal(root: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(root.join("supervisor/guardian.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The record paths the supervision evidence document lists for a launch run.
fn documented_layout() -> Vec<String> {
    let document = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/supervision-evidence.md"),
    )
    .unwrap();
    let section = document
        .split("## Launch runs")
        .nth(1)
        .expect("the launch runs section is missing");
    section
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|line| line.split('`').next())
        .map(str::to_owned)
        .collect()
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn three_processes_start_in_order_with_their_own_logs_exit_files_and_one_merged_stream() {
    let root = fixture("order");
    let printer = |name: &str| {
        script(
            &root,
            name,
            &format!(
                "echo \"{name} one $CONTEXT $ADDED\"\nsleep 0.3\necho \"{name} two\"\necho \"{name} error\" >&2\nsleep 0.3\necho \"{name} three\"\n"
            ),
        )
    };
    let processes = serde_json::json!([
        {"name": "alpha-1", "argv": ["/bin/sh", printer("alpha")], "environment": [["ADDED", "first"], ["ADDED", "added"]]},
        {"name": "beta-2", "argv": ["/bin/sh", printer("beta")]},
        {"name": "gamma-3", "argv": ["/bin/sh", printer("gamma")]},
    ]);
    let (mut supervisor, mut input) = start(&root, processes);
    wait_for(&root, &root.join("exit.json"), 10);
    assert_eq!(returncode(&root.join("exit.json")), 0);
    stop(&mut input);
    assert!(supervisor.wait().unwrap().success());

    let started: Vec<_> = journal(&root)
        .into_iter()
        .filter(|row| row["kind"] == "launch_process_started")
        .map(|row| row["value"]["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(started, ["alpha-1", "beta-2", "gamma-3"]);
    for (name, short) in [
        ("alpha-1", "alpha"),
        ("beta-2", "beta"),
        ("gamma-3", "gamma"),
    ] {
        let folder = root.join("processes").join(name);
        let stdout = fs::read_to_string(folder.join("stdout.log")).unwrap();
        assert_eq!(
            stdout.lines().skip(1).collect::<Vec<_>>(),
            [format!("{short} two"), format!("{short} three")]
        );
        assert_eq!(
            fs::read_to_string(folder.join("stderr.log")).unwrap(),
            format!("{short} error\n")
        );
        assert_eq!(returncode(&folder.join("exit.json")), 0);
    }
    // The context environment plus the process's additions, in order.
    assert_eq!(
        fs::read_to_string(root.join("processes/alpha-1/stdout.log"))
            .unwrap()
            .lines()
            .next(),
        Some("alpha one context added")
    );
    // The public launch record redacts the description's additions too.
    let public = fs::read_to_string(root.join("supervisor/launch.json")).unwrap();
    assert!(
        public.contains("alpha-1") && !public.contains("\"added\""),
        "{public}"
    );
    // The record holds every path the document lists, and nothing under
    // `processes/` that it does not list.
    let layout = documented_layout();
    assert_eq!(layout.len(), 5, "{layout:?}");
    for name in ["alpha-1", "beta-2", "gamma-3"] {
        for path in &layout {
            let path = root.join(path.replace("<name>", name));
            assert!(path.is_file(), "{} is missing", path.display());
        }
        for entry in fs::read_dir(root.join("processes").join(name)).unwrap() {
            let file = entry.unwrap().file_name().into_string().unwrap();
            let documented = format!("processes/<name>/{file}");
            assert!(
                layout.contains(&documented),
                "{documented} is not documented"
            );
        }
    }
    let merged = fs::read_to_string(root.join("stdout.log")).unwrap();
    let lines: Vec<_> = merged.lines().collect();
    assert_eq!(lines.len(), 12, "{merged}");
    for line in [
        "[alpha-1] alpha two",
        "[beta-2] beta error",
        "[gamma-3] gamma three",
    ] {
        assert!(lines.contains(&line), "{merged}");
    }
    // Interleaved: every process's first line comes before any third line.
    let position = |text: &str| lines.iter().position(|l| l.contains(text)).unwrap();
    let firsts = ["alpha one", "beta one", "gamma one"].map(|t| position(&format!("{t} context")));
    let thirds = ["alpha three", "beta three", "gamma three"].map(position);
    assert!(firsts.iter().max() < thirds.iter().min(), "{merged}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_shutdown_process_that_exits_3_ends_the_run_and_the_others_get_the_schedule() {
    let root = fixture("shutdown");
    let failing = script(&root, "failing", "sleep 0.5\nexit 3\n");
    // The stubborn process outlives the interrupt and ends on the terminate.
    let stubborn = script(
        &root,
        "stubborn",
        "trap 'echo INT' INT\ntrap 'echo TERM; exit 0' TERM\necho ready\nwhile :; do sleep 0.05; done\n",
    );
    // One process, no loop: a sleep forked after the interrupt's process
    // snapshot lets sh survive to the terminate (sh waits out its child).
    let plain = script(&root, "plain", "exec sleep 60\n");
    let processes = serde_json::json!([
        {"name": "stubborn", "argv": ["/bin/sh", stubborn]},
        {"name": "plain", "argv": ["/bin/sh", plain]},
        {"name": "failing", "argv": ["/bin/sh", failing], "on_exit": "shutdown"},
    ]);
    let started = Instant::now();
    let (mut supervisor, mut input) = start(&root, processes);
    wait_for(&root, &root.join("exit.json"), 15);
    let elapsed = started.elapsed();
    assert_eq!(returncode(&root.join("exit.json")), 3);
    // The interrupt at once, the terminate at five seconds; no kill was needed.
    assert!(elapsed >= Duration::from_secs(5), "{elapsed:?}");
    assert_eq!(
        fs::read_to_string(root.join("processes/stubborn/stdout.log"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["ready", "INT", "TERM"]
    );
    assert_eq!(returncode(&root.join("processes/failing/exit.json")), 3);
    assert_eq!(
        returncode(&root.join("processes/plain/exit.json")),
        -libc::SIGINT as i64
    );
    stop(&mut input);
    supervisor.wait().unwrap();
    let events = fs::read_to_string(root.join("events.jsonl")).unwrap();
    assert!(events.contains("\"terminate\""), "{events}");
    assert!(!events.contains("\"kill\""), "{events}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stop_interrupts_every_process_at_once_and_kills_a_survivor_and_its_descendants() {
    let root = fixture("stop");
    // The deaf process ignores the interrupt and the terminate, and starts a
    // descendant that ignores them too.
    let deaf = script(
        &root,
        "deaf",
        &format!(
            "trap '' INT TERM\nsleep 1000 &\necho $! > {}\nwhile :; do sleep 0.05; done\n",
            root.join("descendant.pid").display()
        ),
    );
    let quiet = script(&root, "quiet", "while :; do sleep 0.05; done\n");
    let processes = serde_json::json!([
        {"name": "deaf", "argv": ["/bin/sh", deaf]},
        {"name": "quiet", "argv": ["/bin/sh", quiet]},
    ]);
    let (mut supervisor, mut input) = start(&root, processes);
    wait_for(&root, &root.join("descendant.pid"), 5);
    std::thread::sleep(Duration::from_millis(100));
    let descendant: i32 = fs::read_to_string(root.join("descendant.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(alive(descendant));
    let stopped_at = Instant::now();
    stop(&mut input);
    let status = supervisor.wait().unwrap();
    let elapsed = stopped_at.elapsed();
    assert!(!status.success(), "an escalated stop is not a clean stop");
    assert!(
        elapsed >= Duration::from_secs(10) && elapsed < Duration::from_secs(14),
        "{elapsed:?}"
    );
    assert!(!alive(descendant), "the descendant survived the set");
    let events = fs::read_to_string(root.join("events.jsonl")).unwrap();
    assert!(events.contains("\"kill\""), "{events}");
    // The interrupt reached both processes before anything else was sent.
    let signals: Vec<_> = journal(&root)
        .into_iter()
        .filter(|row| row["kind"] == "signal_result" && row["value"]["dispatched"] == true)
        .map(|row| row["value"]["signal"].as_i64().unwrap())
        .collect();
    let interrupts = signals
        .iter()
        .take_while(|s| **s == libc::SIGINT as i64)
        .count();
    assert!(interrupts >= 2, "{signals:?}");
    assert_eq!(
        returncode(&root.join("processes/quiet/exit.json")),
        -libc::SIGINT as i64
    );
    assert_eq!(
        returncode(&root.join("processes/deaf/exit.json")),
        -libc::SIGKILL as i64
    );
    // A stop ends no process first: the run has the first nonzero code in
    // start order.
    assert_eq!(returncode(&root.join("exit.json")), -libc::SIGKILL as i64);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_process_name_that_is_not_one_folder_name_is_refused() {
    let root = fixture("refused");
    let (mut supervisor, _input) = start(
        &root,
        serde_json::json!([{"name": "../escape", "argv": ["/bin/true"]}]),
    );
    assert!(!supervisor.wait().unwrap().success());
    assert!(
        fs::read_to_string(root.join("supervisor.stderr"))
            .unwrap()
            .contains("invalid launch")
    );
    assert!(!root.join("escape").exists() && !root.join("processes").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_install_run_with_no_context_runs_one_fake_pixi_and_records_its_exit() {
    // The specification `rosm_workspace::start_install` sends (#140): no ROS
    // context, no lock, no launcher, only the window's names in the environment.
    let root = fixture("install");
    let pixi = script(
        &root,
        "pixi",
        "echo \"solved $1 $2 $3 $HOME $ROS_DOMAIN_ID\"\nexit 3\n",
    );
    let spec = serde_json::json!({
        "identity": {"context_id":"no context","context_generation":0,"run":null},
        "role": "install",
        "required_operations": ["execute"],
        "cwd": root,
        "environment": {"PATH": "/usr/bin:/bin", "HOME": "/home/fixture"},
        "runtime_lock_sha256": "0".repeat(64),
        "closure": "infrastructure",
        "launch": {"processes": [{"name": "pixi", "argv": ["/bin/sh", pixi, "install", "--manifest-path", "/m/pixi.toml"]}]}
    });
    let (mut supervisor, mut input) = start_spec(&root, spec);
    wait_for(&root, &root.join("exit.json"), 10);
    assert_eq!(returncode(&root.join("exit.json")), 3);
    assert_eq!(returncode(&root.join("processes/pixi/exit.json")), 3);
    stop(&mut input);
    assert!(supervisor.wait().unwrap().success());
    assert_eq!(
        fs::read_to_string(root.join("stdout.log")).unwrap(),
        "[pixi] solved install --manifest-path /m/pixi.toml /home/fixture \n"
    );
    fs::remove_dir_all(root).unwrap();
}
