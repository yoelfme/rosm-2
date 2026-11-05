//! Verb routing: which first word is native and which passes through.
use std::path::PathBuf;

/// The native verbs. Every other first word is a passthrough verb.
pub const NATIVE_VERBS: [&str; 4] = ["open", "sim", "version", "help"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verb {
    /// `rosm2 open [workspace]` (#98).
    Open(Vec<String>),
    /// `rosm2 sim from-launch ...` (#323).
    Sim(Vec<String>),
    /// `rosm2 version`.
    Version,
    /// `rosm2 help`, `--help`, `-h`, or no verb at all.
    Help,
    /// Everything else, handed to `ros2` unchanged.
    Passthrough(Vec<String>),
}

/// One parsed command line. Options are read only before the verb; from the
/// verb on, every word belongs to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub selection: Option<PathBuf>,
    pub dry_run: bool,
    pub daemon: bool,
    pub verb: Verb,
}

/// Parse the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Invocation, String> {
    let mut invocation = Invocation {
        selection: None,
        dry_run: false,
        daemon: false,
        verb: Verb::Help,
    };
    let mut rest = args;
    loop {
        match rest {
            [option, path, tail @ ..] if option == "--selection" => {
                invocation.selection = Some(PathBuf::from(path));
                rest = tail;
            }
            [option] if option == "--selection" => return Err(SELECTION_NEEDS_PATH.into()),
            [option, tail @ ..] if option == "--dry-run" => {
                invocation.dry_run = true;
                rest = tail;
            }
            [option, tail @ ..] if option == "--daemon" => {
                invocation.daemon = true;
                rest = tail;
            }
            [option, ..] if option == "--help" || option == "-h" => break,
            [option, ..] if option.starts_with('-') => {
                return Err(format!("unknown option {option}; {OPTIONS}"));
            }
            _ => break,
        }
    }
    invocation.verb = match rest {
        [] => Verb::Help,
        [verb, ..] if verb == "help" || verb == "--help" || verb == "-h" => Verb::Help,
        [verb, ..] if verb == "version" => Verb::Version,
        [verb, tail @ ..] if verb == "open" => Verb::Open(tail.to_vec()),
        [verb, tail @ ..] if verb == "sim" => Verb::Sim(tail.to_vec()),
        _ => Verb::Passthrough(rest.to_vec()),
    };
    Ok(invocation)
}

pub const SELECTION_NEEDS_PATH: &str = "--selection needs a path";
pub const OPTIONS: &str =
    "options come before the verb and are --selection <path>, --dry-run and --daemon";

/// The one sentence that states the passthrough rule. The help text and the
/// verb document `docs/development/rosm2-cli.md` both carry it (#99).
pub const PASSTHROUGH_RULE: &str = "Every other verb passes through to ros2 unchanged, under the selected runtime context, with the daemon off by default.";

/// `rosm2 help`. Native verbs are listed one per line after two spaces.
pub const HELP: &str = concat!(
    "rosm2 [--selection <path>] [--dry-run] [--daemon] <verb> [arguments...]
Native verbs:
  open [workspace]    Open the window binary rosm2-app, on that workspace when one is given.
  sim from-launch <package> <launch file> [name:=value ...] -o <file.sim.yaml> [--record <topic> ...] [--evaluate]
                      Convert a launch file into a simulation configuration version 3 without running it, and print what it converted, dropped, skipped and refused. With --evaluate, run the workspace's Python launch file to read it; Gazebo, the bridge, the spawn and robot_state_publisher do not start.
  version             Print the version, the selection and its source, and the selected context ID.
  help                Print this text.
",
    "Every other verb passes through to ros2 unchanged, under the selected runtime context, with the daemon off by default.",
    "
Options before the verb:
  --selection <path>  The runtime selection JSON. Otherwise the ROSM2_SELECTION environment variable, then the selection entry the window wrote to the application settings for the workspace that contains the current directory.
  --dry-run           Print the executable, arguments, working directory and environment as JSON instead of executing.
  --daemon            Keep the ros2 daemon: do not append --no-daemon to the verbs that accept it."
);

/// The words of `rosm2 sim` (#323).
pub const SIM_USAGE: &str = "usage: rosm2 sim from-launch <package> <launch file> [name:=value ...] -o <file.sim.yaml> [--record <topic> ...] [--evaluate]";

/// One `rosm2 sim from-launch` request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromLaunch {
    pub package: String,
    pub file: String,
    pub arguments: Vec<(String, String)>,
    pub output: PathBuf,
    pub record: Vec<String>,
    /// Run the launch file to read it (#324).
    pub evaluate: bool,
}

/// Parse the words after `sim`. `--record` takes the topics up to the next
/// option or `name:=value` pair.
pub fn parse_from_launch(words: &[String]) -> Result<FromLaunch, String> {
    let Some(rest) = words.strip_prefix(&["from-launch".to_owned()]) else {
        return Err(SIM_USAGE.into());
    };
    let (mut positional, mut arguments, mut output, mut record) =
        (Vec::new(), Vec::new(), None, Vec::new());
    let (mut recording, mut evaluate) = (false, false);
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if word == "-o" {
            output = Some(PathBuf::from(words.next().ok_or(SIM_USAGE)?));
            recording = false;
        } else if word == "--record" {
            recording = true;
        } else if word == "--evaluate" {
            evaluate = true;
            recording = false;
        } else if let Some((name, value)) = word.split_once(":=") {
            arguments.push((name.to_owned(), value.to_owned()));
            recording = false;
        } else if word.starts_with('-') {
            return Err(format!("unknown option {word}; {SIM_USAGE}"));
        } else if recording {
            if !word.starts_with('/') {
                return Err(format!("record topic {word} must start with /"));
            }
            record.push(word.clone());
        } else {
            positional.push(word.clone());
        }
    }
    let [package, file] = <[String; 2]>::try_from(positional).map_err(|_| SIM_USAGE.to_owned())?;
    let output = output
        .ok_or_else(|| format!("rosm2 sim from-launch needs -o <file.sim.yaml>; {SIM_USAGE}"))?;
    if !output.to_string_lossy().ends_with(".sim.yaml") {
        return Err(format!(
            "the output file {} must end with .sim.yaml",
            output.display()
        ));
    }
    Ok(FromLaunch {
        package,
        file,
        arguments,
        output,
        record,
        evaluate,
    })
}
