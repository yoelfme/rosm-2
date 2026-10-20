//! Verb routing: which first word is native and which passes through.
use std::path::PathBuf;

/// The native verbs. Every other first word is a passthrough verb.
pub const NATIVE_VERBS: [&str; 3] = ["open", "version", "help"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verb {
    /// `rosm2 open [workspace]` (#98).
    Open(Vec<String>),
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
        _ => Verb::Passthrough(rest.to_vec()),
    };
    Ok(invocation)
}

pub const SELECTION_NEEDS_PATH: &str = "--selection needs a path";
pub const OPTIONS: &str =
    "options come before the verb and are --selection <path>, --dry-run and --daemon";
