//! The native library step before workers start (#60): it imports what the
//! worker scripts import, runs each native once, loads the server's world
//! only when forced or found cold, keeps its own limit and names a failure.
use rosm_runtime::{assets::RuntimeAssets, warmup};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SCRIPTS: [&str; 6] = [
    "workers/ros_observer.py",
    "workers/reset/process.py",
    "workers/bridge/ros.py",
    "workers/harmonic/worker.py",
    "workers/scene/worker.py",
    "workers/bridge/harmonic.py",
];

fn executable(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A repository whose worker scripts import `imports` beside a sibling
/// module, a prefix whose interpreters are the host's Python, one native
/// and a `gz` that records its run.
fn fixture(name: &str, imports: &str) -> (PathBuf, RuntimeAssets, PathBuf) {
    let root = std::env::temp_dir().join(format!("rosm-warm-up-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let repository = root.join("repository");
    let warm_up = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workers/warm_up.py");
    for folder in ["workers", "scripts", "runtime-inputs"] {
        fs::create_dir_all(repository.join(folder)).unwrap();
    }
    fs::copy(warm_up, repository.join("workers/warm_up.py")).unwrap();
    for script in SCRIPTS {
        let path = repository.join(script);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("import sibling\n{imports}\n")).unwrap();
    }
    // A repository module is read for its imports, never run.
    fs::write(
        repository.join("workers/bridge/sibling.py"),
        "import json\nraise SystemExit('a sibling module ran')\n",
    )
    .unwrap();
    let prefix = root.join("prefix");
    for python in ["bin/python", "bin/python3.12"] {
        executable(
            &prefix.join(python),
            "#!/bin/sh\nexec /usr/bin/python3 \"$@\"\n",
        );
    }
    executable(
        &prefix.join("bin/gz"),
        "#!/bin/sh\ntouch \"$HOME/server-ran\"\n",
    );
    fs::create_dir_all(prefix.join("share/gz/gz-sim8/worlds")).unwrap();
    fs::write(prefix.join("share/gz/gz-sim8/worlds/empty.sdf"), "<sdf/>").unwrap();
    executable(&root.join("natives/x-native"), "#!/bin/sh\nexit 2\n");
    let assets = RuntimeAssets::resolve(Some(&repository)).unwrap();
    (root, assets, prefix)
}

#[test]
fn the_step_loads_each_set_and_native_and_the_server_only_when_forced_or_cold() {
    let (root, assets, prefix) = fixture("loads", "import json, hashlib");
    let logs = root.join("logs");
    let plan = warmup::plan(
        &assets,
        &prefix,
        &prefix,
        Some(&root.join("natives")),
        None,
        &logs,
    )
    .unwrap();
    let labels: Vec<&str> = plan.loads.iter().map(|load| load.label.as_str()).collect();
    assert_eq!(labels, ["ROS workers", "Harmonic workers", "x-native"]);
    let mut seen = vec![];
    let report = warmup::run(&plan, false, warmup::LIMIT, &logs, &mut |label| {
        seen.extend(label.map(str::to_owned));
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, labels);
    assert_eq!(report.loaded.len(), 3, "a warm set skips the server");
    assert!(!logs.join("server-ran").exists());
    let ros = fs::read_to_string(logs.join("ROS-workers.log")).unwrap();
    assert!(ros.contains("\"modules\": 2"), "{ros}");
    assert!(report.summary().starts_with("Native libraries loaded in "));

    // Install packages forces the server's first world.
    let report = warmup::run(&plan, true, warmup::LIMIT, &logs, &mut |_| Ok(())).unwrap();
    assert_eq!(report.loaded.last().unwrap().0, "Harmonic server");
    assert!(logs.join("server-ran").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_module_that_does_not_load_or_a_native_that_aborts_is_a_named_failure() {
    let (root, assets, prefix) = fixture("fails", "import rosm_no_such_module");
    let logs = root.join("logs");
    let plan = warmup::plan(&assets, &prefix, &prefix, None, None, &logs).unwrap();
    let error = warmup::run(&plan, false, warmup::LIMIT, &logs, &mut |_| Ok(()))
        .unwrap_err()
        .to_string();
    assert!(
        error
            .starts_with("Loading native libraries failed: ROS workers ended with exit status: 1;"),
        "{error}"
    );
    assert!(error.contains("rosm_no_such_module"), "{error}");

    let (root, assets, prefix) = fixture("aborts", "import json");
    executable(&root.join("natives/y-native"), "#!/bin/sh\nkill -ABRT $$\n");
    let plan = warmup::plan(
        &assets,
        &prefix,
        &prefix,
        Some(&root.join("natives")),
        None,
        &logs,
    )
    .unwrap();
    let error = warmup::run(&plan, false, warmup::LIMIT, &root.join("logs"), &mut |_| {
        Ok(())
    })
    .unwrap_err()
    .to_string();
    assert!(
        error.starts_with("Loading native libraries failed: y-native ended with signal: 6"),
        "{error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_step_ends_at_its_own_limit_or_an_owner_stop_and_reaps_its_process() {
    let (root, assets, prefix) = fixture("limit", "import json");
    executable(
        &prefix.join("bin/python"),
        "#!/bin/sh\nexec /bin/sleep 30\n",
    );
    let logs = root.join("logs");
    let plan = warmup::plan(&assets, &prefix, &prefix, None, None, &logs).unwrap();
    let started = Instant::now();
    let error = warmup::run(&plan, false, Duration::from_secs(1), &logs, &mut |_| Ok(()))
        .unwrap_err()
        .to_string();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(
        error,
        "Loading native libraries failed: ROS workers did not end within the step's 1 s limit; "
    );

    let started = Instant::now();
    let error = warmup::run(&plan, false, warmup::LIMIT, &logs, &mut |label| {
        if label.is_none() && started.elapsed() > Duration::from_millis(200) {
            return Err("owner requested stop during operation".into());
        }
        Ok(())
    })
    .unwrap_err()
    .to_string();
    assert_eq!(error, "owner requested stop during operation");
    assert!(started.elapsed() < Duration::from_secs(5));
    fs::remove_dir_all(root).unwrap();
}
