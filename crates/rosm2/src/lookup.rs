//! Where the runtime selection comes from: the `--selection` argument, then
//! the `ROSM2_SELECTION` environment variable, then the selection entry the
//! window wrote to the application settings for the workspace that contains
//! the current directory (#97, #98).
use std::path::{Path, PathBuf};

/// The environment variable a window-owned shell exports (#100).
pub const SELECTION_VARIABLE: &str = "ROSM2_SELECTION";

/// The version of the settings file this build reads; the window writes the
/// same one.
pub const SETTINGS_VERSION: u64 = 1;

/// Shown when none of the three places holds a selection.
pub const NO_SELECTION: &str = "No runtime selection was found. Pass --selection <path>, set ROSM2_SELECTION, or select a runtime in the window for the workspace that contains the current directory.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Argument,
    Environment,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    pub path: PathBuf,
    pub source: Source,
}

/// The first place that holds a selection. The settings file is read only
/// when the argument and the variable are both absent, so a broken file never
/// stops an explicit selection.
pub fn find_selection(
    argument: Option<PathBuf>,
    environment: Option<PathBuf>,
    settings: impl FnOnce() -> Result<Option<PathBuf>, String>,
) -> Result<Selected, String> {
    if let Some(path) = argument {
        return Ok(Selected {
            path,
            source: Source::Argument,
        });
    }
    if let Some(path) = environment {
        return Ok(Selected {
            path,
            source: Source::Environment,
        });
    }
    match settings()? {
        Some(path) => Ok(Selected {
            path,
            source: Source::Settings,
        }),
        None => Err(NO_SELECTION.into()),
    }
}

/// The `selection` entry of the nearest workspace root that contains
/// `directory`, read from the settings file text. The file is keyed by the
/// canonical absolute root, so the caller passes a canonical directory.
pub fn settings_selection(text: &str, directory: &Path) -> Result<Option<PathBuf>, String> {
    let file: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("settings file: {e}"))?;
    let version = file["version"].as_u64().unwrap_or(0);
    if version != SETTINGS_VERSION {
        return Err(format!(
            "settings version {version} is not supported; this build reads version {SETTINGS_VERSION}"
        ));
    }
    let workspaces = &file["workspaces"];
    Ok(directory.ancestors().find_map(|root| {
        workspaces[root.display().to_string()]["selection"]
            .as_str()
            .map(PathBuf::from)
    }))
}

/// Shown when the selection file does not read or does not resolve. `error`
/// is the runtime crate's own text, the same words the window shows.
pub fn invalid_selection(path: &Path, error: &str) -> String {
    format!("Runtime selection {} is not valid: {error}", path.display())
}

impl Source {
    /// The place a `version` line names.
    pub fn label(self) -> &'static str {
        match self {
            Source::Argument => "argument",
            Source::Environment => SELECTION_VARIABLE,
            Source::Settings => "settings",
        }
    }
}
