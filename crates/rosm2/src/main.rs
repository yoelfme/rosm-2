//! The `rosm2` binary: reads the process environment, decides through the
//! library, then prints or executes.
use rosm_runtime::context::{self, ResolvedContext, Selection};
use rosm2::{
    command::{HELP, OPEN_UNAVAILABLE, OPTIONS, Verb, parse},
    lookup::{SELECTION_VARIABLE, Selected, find_selection, invalid_selection, settings_selection},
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
        Verb::Open(_) => return Err(Failure(2, OPEN_UNAVAILABLE.into())),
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
        let selected: Selection =
            serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        context::resolve(selected).map_err(|e| e.to_string())
    };
    read().map_err(|error| Failure(1, invalid_selection(path, &error)))
}
