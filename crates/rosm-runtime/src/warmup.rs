//! Loading native libraries before workers start (#60, owner decision of
//! 2026-11-04). The first load of each Mach-O file makes dyld register its
//! code signature, 0.1 to 0.5 s per file on a new environment, and that cost
//! returns on a new copy and partly after about 40 minutes. This step loads,
//! in each worker's own environment and with its own interpreter, the modules
//! the worker scripts import (`workers/warm_up.py` reads them from the
//! sources) and the native executables' linked libraries. It runs at the end
//! of Install packages and as the visible step before a simulation's workers
//! start. The worker limits (12 s Hello, 10 s native start, first request)
//! count only after it.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// The step's own limit. The #60 first-load maxima of one session on a new
/// copy, measured in pairs at host load up to 27, sum to 70 s: observer
/// imports 11.4 s, bridge ROS adapter 8.6 s and the Harmonic server's first
/// world 50.3 s. One new copy at load 9 took 29 s for the ROS worker set and
/// 44 s for the server's first world. 180 s covers two sessions that load two
/// new copies at the same time, as the 6-of-6 failing pairs did.
pub const LIMIT: Duration = Duration::from_secs(180);
/// A warm environment loads the worker set in 0.3 s (#60: the observer set in
/// 0.14 to 0.20 s). Above 1 s its files were cold, so the server's are too.
pub const WARM: Duration = Duration::from_secs(1);
/// The stage the coordinator reports while the step runs, then when it ends.
pub const STAGE: &str = "loading_native_libraries";
pub const DONE: &str = "native_libraries_loaded";
/// The window's text for the step.
pub const LABEL: &str = "Loading native libraries…";

/// One process of the step: a worker set, a native executable or the server.
#[derive(Debug)]
pub struct Load {
    pub label: String,
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

/// What the step loads: the worker sets and natives always, the server's
/// first world only when the environment was found cold.
#[derive(Debug)]
pub struct Plan {
    pub loads: Vec<Load>,
    pub server: Option<Load>,
}

/// The ROS-side and Harmonic-side worker scripts a simulation starts.
const ROS_WORKERS: [&str; 3] = [
    "workers/ros_observer.py",
    "workers/reset/process.py",
    "workers/bridge/ros.py",
];
const HARMONIC_WORKERS: [&str; 3] = [
    "workers/harmonic/worker.py",
    "workers/scene/worker.py",
    "workers/bridge/harmonic.py",
];

/// The plan for one runtime. `natives` is the folder of the native workers
/// (`scripts/build-natives.py` puts every `*-native` there); `world` is the
/// world the server loads, the Harmonic prefix's empty world when `None`.
pub fn plan(
    assets: &crate::assets::RuntimeAssets,
    ros_prefix: &Path,
    harmonic_prefix: &Path,
    natives: Option<&Path>,
    world: Option<&Path>,
    logs: &Path,
) -> Result<Plan> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let scripts = |list: &[&str]| -> Result<Vec<String>> {
        let mut args = vec![
            "-I".into(),
            "-B".into(),
            text(&assets.file("workers/warm_up.py")?),
        ];
        for script in list {
            args.push(text(&assets.file(script)?));
        }
        Ok(args)
    };
    // As the ROS workers get it (reset.rs `ros_environment`): rclpy.init
    // writes its log, and the middleware loads from the prefix.
    let ros = BTreeMap::from([
        (
            "PATH".into(),
            format!("{}:/usr/bin:/bin", text(&ros_prefix.join("bin"))),
        ),
        ("AMENT_PREFIX_PATH".into(), text(ros_prefix)),
        ("DYLD_LIBRARY_PATH".into(), text(&ros_prefix.join("lib"))),
        ("ROS_DISTRO".into(), "jazzy".into()),
        ("RMW_IMPLEMENTATION".into(), "rmw_fastrtps_cpp".into()),
        ("SKIP_DEFAULT_XML".into(), "1".into()),
        ("ROS_LOG_DIR".into(), text(&logs.join("ros-logs"))),
        ("HOME".into(), text(logs)),
    ]);
    // As the Harmonic worker and its server get it, on a partition of its own.
    let partition = format!("rosm-warm-up-{}", std::process::id());
    let mut harmonic =
        crate::reset::server_environment(harmonic_prefix, ros_prefix, logs, &partition, &[]);
    harmonic.insert("HOME".into(), text(logs));
    let mut loads = vec![
        Load {
            label: "ROS workers".into(),
            executable: ros_prefix.join("bin/python"),
            args: scripts(&ROS_WORKERS)?,
            environment: ros,
        },
        Load {
            label: "Harmonic workers".into(),
            executable: harmonic_prefix.join("bin/python3.12"),
            args: scripts(&HARMONIC_WORKERS)?,
            environment: harmonic.clone(),
        },
    ];
    // A native with no arguments prints its usage and exits after dyld has
    // loaded every library it links.
    let mut found: Vec<PathBuf> = natives
        .and_then(|folder| fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with("-native"))
                && path.is_file()
        })
        .collect();
    found.sort();
    for native in found {
        loads.push(Load {
            label: native.file_name().unwrap().to_string_lossy().into_owned(),
            executable: native,
            args: vec![],
            environment: harmonic.clone(),
        });
    }
    let world = world
        .map(Path::to_path_buf)
        .unwrap_or_else(|| harmonic_prefix.join("share/gz/gz-sim8/worlds/empty.sdf"));
    // The command the Harmonic worker runs (workers/harmonic/worker.py), for
    // one iteration: it loads the server, its plugins and the world's.
    let server = (harmonic_prefix.join("bin/gz").is_file() && world.is_file()).then(|| Load {
        label: "Harmonic server".into(),
        executable: harmonic_prefix.join("bin/gz"),
        args: vec![
            "sim".into(),
            "-s".into(),
            "-r".into(),
            "--iterations".into(),
            "1".into(),
            "-v".into(),
            "1".into(),
            text(&world),
        ],
        environment: harmonic,
    });
    Ok(Plan { loads, server })
}

/// What the step did: each load's label and seconds, in order.
#[derive(Debug, Default)]
pub struct Report {
    pub loaded: Vec<(String, f64)>,
}
impl Report {
    pub fn summary(&self) -> String {
        let total: f64 = self.loaded.iter().map(|(_, seconds)| seconds).sum();
        let parts: Vec<String> = self
            .loaded
            .iter()
            .map(|(label, seconds)| format!("{label} {seconds:.1} s"))
            .collect();
        format!(
            "Native libraries loaded in {total:.1} s ({})",
            parts.join(", ")
        )
    }
}

/// Run the plan inside `limit`. `server` forces the server's load (Install
/// packages); otherwise it runs only when the worker sets took over `WARM`.
/// `watch` gets each load's label before it starts, then `None` every 20 ms;
/// an error from it (the owner stopped) ends the step. Each process writes its output to
/// `<logs>/<label>.log`. A failure names the load and its last output line.
pub fn run(
    plan: &Plan,
    server: bool,
    limit: Duration,
    logs: &Path,
    watch: &mut dyn FnMut(Option<&str>) -> Result<()>,
) -> Result<Report> {
    fs::create_dir_all(logs.join("ros-logs"))?;
    let deadline = Instant::now() + limit;
    let mut report = Report::default();
    let started = Instant::now();
    for load in &plan.loads {
        report.loaded.push(one(load, deadline, limit, logs, watch)?);
    }
    if let Some(load) = &plan.server
        && (server || started.elapsed() > WARM)
    {
        report.loaded.push(one(load, deadline, limit, logs, watch)?);
    }
    Ok(report)
}

fn one(
    load: &Load,
    deadline: Instant,
    limit: Duration,
    logs: &Path,
    watch: &mut dyn FnMut(Option<&str>) -> Result<()>,
) -> Result<(String, f64)> {
    watch(Some(&load.label))?;
    let log = logs.join(format!("{}.log", load.label.replace(' ', "-")));
    let output = File::create(&log)?;
    let started = Instant::now();
    let mut child = Command::new(&load.executable)
        .args(&load.args)
        .env_clear()
        .envs(&load.environment)
        .current_dir(logs)
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output)
        .spawn()
        .map_err(|e| format!("{}: {e}", load.label))?;
    let failure = |text: String| -> Box<dyn std::error::Error + Send + Sync> {
        let last = fs::read_to_string(&log)
            .ok()
            .and_then(|text| {
                text.lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        format!(
            "Loading native libraries failed: {} {text}; {last}",
            load.label
        )
        .into()
    };
    // Only this exact child is killed, and it is always reaped.
    loop {
        if let Some(status) = child.try_wait()? {
            // A native, run with no arguments, exits with its usage code:
            // only a signal (dyld's abort on a missing library) fails it.
            let native = load.args.is_empty();
            if status.signal().is_some() || (!native && !status.success()) {
                return Err(failure(format!("ended with {status}")));
            }
            return Ok((load.label.clone(), started.elapsed().as_secs_f64()));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failure(format!(
                "did not end within the step's {} s limit",
                limit.as_secs()
            )));
        }
        if let Err(error) = watch(None) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        thread::sleep(Duration::from_millis(20));
    }
}
