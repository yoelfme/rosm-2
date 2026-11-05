//! The `rosm2` binary: reads the process environment, decides through the
//! library, then prints or executes.
use rosm_runtime::assets::RuntimeAssets;
use rosm_runtime::context::{self, ResolvedContext, Selection};
use rosm_workspace::from_launch::{Environment, convert, evaluate};
use rosm_workspace::launch::evaluate_python_launch_file;
use rosm2::{
    command::{HELP, OPTIONS, Verb, parse, parse_from_launch},
    lookup::{SELECTION_VARIABLE, Selected, find_selection, invalid_selection, settings_selection},
    open::{
        OPEN_TAKES_ONE_WORKSPACE, STARTUP_FILE_PREFIX, WINDOW_VARIABLE, Window,
        cannot_open_workspace, find_window,
    },
    passthrough::plan,
};
use std::{
    fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

/// An exit code and the text for stderr.
struct Failure(u8, String);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure(code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    let invocation = parse(args).map_err(|error| Failure(2, format!("{error}\n{OPTIONS}")))?;
    match invocation.verb {
        Verb::Help => println!("{HELP}"),
        Verb::Open(words) => return open(&words, invocation.selection, invocation.dry_run),
        Verb::Sim(words) => return sim(&words, invocation.selection),
        Verb::Version => {
            println!("rosm2 {}", env!("CARGO_PKG_VERSION"));
            let selected = select(invocation.selection)?;
            println!(
                "selection {} ({})",
                selected.path.display(),
                selected.source.label()
            );
            let resolved = resolve(&selected.path)?;
            println!("context {}", resolved.identity.context_id);
        }
        Verb::Passthrough(words) => {
            let selected = select(invocation.selection)?;
            let resolved = resolve(&selected.path)?;
            let command = plan(&resolved, &words, invocation.daemon);
            if invocation.dry_run {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&command)
                        .map_err(|error| Failure(1, error.to_string()))?
                );
                return Ok(());
            }
            fs::create_dir_all(&command.environment["ROS_LOG_DIR"])
                .map_err(|error| Failure(1, format!("log directory: {error}")))?;
            let error = Command::new(&command.executable)
                .args(&command.args)
                .env_clear()
                .envs(&command.environment)
                .current_dir(&command.cwd)
                .exec();
            return Err(Failure(
                1,
                format!(
                    "ros2 could not start: {}: {error}",
                    command.executable.display()
                ),
            ));
        }
    }
    Ok(())
}

/// `rosm2 open [workspace]`: find the window binary, write the startup JSON
/// under the temporary directory (the window removes it once read), start the
/// window in its own process group with no terminal, and return at once. The workspace is canonicalized first, so the window
/// gets an absolute path whatever the current directory is.
fn open(words: &[String], selection: Option<PathBuf>, dry_run: bool) -> Result<(), Failure> {
    let workspace = match words {
        [] => None,
        [workspace] => {
            let absolute = std::env::current_dir()
                .map(|directory| directory.join(workspace))
                .unwrap_or_else(|_| PathBuf::from(workspace));
            Some(fs::canonicalize(&absolute).map_err(|error| {
                Failure(1, cannot_open_workspace(&absolute, &error.to_string()))
            })?)
        }
        _ => return Err(Failure(2, OPEN_TAKES_ONE_WORKSPACE.into())),
    };
    let window = window().map_err(|error| Failure(1, error))?;
    let startup = rosm2::open::startup(
        workspace.as_deref(),
        selection.as_deref(),
        &window.path,
        |path| path.is_file(),
    );
    if dry_run {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "executable": window.path,
                "source": window.source.label(),
                "startup": startup,
            }))
            .map_err(|error| Failure(1, error.to_string()))?
        );
        return Ok(());
    }
    let mut command = Command::new(&window.path);
    if !startup.as_object().is_some_and(|object| object.is_empty()) {
        let path = std::env::temp_dir().join(format!(
            "{STARTUP_FILE_PREFIX}{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ));
        fs::write(&path, startup.to_string())
            .map_err(|error| Failure(1, format!("startup file {}: {error}", path.display())))?;
        command.arg(path);
    }
    // The window is a GUI process: it gets no terminal, so a shell that
    // captures the output of `rosm2 open` is not held open by it.
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
        .map_err(|error| {
            Failure(
                1,
                format!("{} could not start: {error}", window.path.display()),
            )
        })
}

/// `rosm2 sim from-launch` (#323): read the launch file of the selected
/// runtime as text, or run it with `--evaluate` (#324), write version 3 and
/// the files beside it, and print the report. xacro runs from the runtime
/// prefix under the context environment. The workspace's last Build,
/// `<cwd>/.rosm/install`, is the first overlay, as in the window.
fn sim(words: &[String], selection: Option<PathBuf>) -> Result<(), Failure> {
    let request = parse_from_launch(words).map_err(|error| Failure(2, error))?;
    let selected = select(selection)?;
    let mut resolved = resolve(&selected.path)?;
    let link = resolved.selection.cwd.join(".rosm/install");
    let mut install = None;
    if let Ok(target) = fs::canonicalize(&link) {
        let mut selection = resolved.selection.clone();
        selection.overlays.insert(0, target.clone());
        resolved = context::resolve(selection)
            .map_err(|error| Failure(1, invalid_selection(&selected.path, &error.to_string())))?;
        install = Some(target);
    }
    let prefix = resolved.selection.runtime_prefix.clone();
    let mut environment = resolved.environment.clone();
    // The written paths go through the link, so they stay valid after the next Build.
    if let Some(target) = &install {
        let (target, link) = (target.to_string_lossy(), link.to_string_lossy());
        for value in environment.values_mut() {
            *value = value.replace(target.as_ref(), link.as_ref());
        }
    }
    let xacro = |file: &Path, arguments: &[String]| -> Result<String, String> {
        let output = Command::new(prefix.join("bin/xacro"))
            .arg(file)
            .args(arguments)
            .env_clear()
            .envs(&environment)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| format!("xacro could not start: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "xacro {} failed: {}",
                file.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let converter = Environment {
        prefixes: environment
            .get("AMENT_PREFIX_PATH")
            .map(|paths| {
                paths
                    .split(':')
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default(),
        runtime_prefix: prefix.clone(),
        environment: environment.clone(),
        xacro: &xacro,
    };
    let launch = converter
        .launch_file(&request.package, &request.file)
        .map_err(|error| Failure(1, error))?;
    let conversion = if request.evaluate {
        let assets = RuntimeAssets::resolve(None).map_err(|error| Failure(1, error.to_string()))?;
        let context_file = std::env::temp_dir().join(format!(
            "rosm2-evaluate-{}-context.json",
            std::process::id()
        ));
        let text =
            serde_json::to_string(&resolved).map_err(|error| Failure(1, error.to_string()))?;
        fs::write(&context_file, text)
            .map_err(|error| Failure(1, format!("{}: {error}", context_file.display())))?;
        let evaluator = |file: &Path, arguments: &[(String, String)]| {
            evaluate_python_launch_file(
                &prefix.join("bin/python"),
                &assets,
                &context_file,
                file,
                arguments,
                &environment,
            )
        };
        let result = evaluate(
            &launch,
            &request.arguments,
            &request.record,
            &converter,
            &resolved.selection.cwd,
            &evaluator,
        );
        let _ = fs::remove_file(&context_file);
        result
    } else {
        convert(&launch, &request.arguments, &request.record, &converter)
    }
    .map_err(|error| Failure(1, error))?;
    let folder = request.output.parent().unwrap_or(Path::new(""));
    let write = |path: &Path, text: &str| {
        fs::write(path, text).map_err(|error| Failure(1, format!("{}: {error}", path.display())))
    };
    write(&request.output, &conversion.configuration)?;
    for (name, text) in &conversion.files {
        write(&folder.join(name), text)?;
    }
    print!("{}", conversion.report.text());
    println!("wrote {}", request.output.display());
    for (name, _) in &conversion.files {
        println!("wrote {}", folder.join(name).display());
    }
    Ok(())
}

/// The window binary from the three places: the sibling of this executable,
/// `ROSM2_APP`, then the bundle under `~/Applications` and `/Applications`.
fn window() -> Result<Window, String> {
    let executable_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let environment = std::env::var_os(WINDOW_VARIABLE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let home = std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join("Applications"));
    let applications: Vec<PathBuf> = home
        .into_iter()
        .chain([PathBuf::from("/Applications")])
        .collect();
    find_window(
        executable_dir.as_deref(),
        environment,
        &applications,
        |path| path.is_file(),
    )
}

/// The selection from the three places, in order.
fn select(argument: Option<PathBuf>) -> Result<Selected, Failure> {
    let environment = std::env::var_os(SELECTION_VARIABLE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    find_selection(argument, environment, settings_entry).map_err(|error| Failure(1, error))
}

/// The selection entry of the workspace that contains the current directory,
/// from `~/Library/Application Support/ROSM-2/settings.json`. No home, no
/// file or no entry is no selection; a file that does not read is an error.
fn settings_entry() -> Result<Option<PathBuf>, String> {
    let Some(home) = std::env::var_os("HOME").filter(|home| !home.is_empty()) else {
        return Ok(None);
    };
    let path = PathBuf::from(home).join("Library/Application Support/ROSM-2/settings.json");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let directory = std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("current directory: {error}"))?;
    settings_selection(&text, &directory).map_err(|error| format!("{}: {error}", path.display()))
}

/// Read and validate the selection with the runtime crate, so a failure
/// shows the words the window shows.
fn resolve(path: &Path) -> Result<ResolvedContext, Failure> {
    let read = || -> Result<ResolvedContext, String> {
        let selected = Selection::read(path).map_err(|e| e.to_string())?;
        context::resolve(selected).map_err(|e| e.to_string())
    };
    read().map_err(|error| Failure(1, invalid_selection(path, &error)))
}
