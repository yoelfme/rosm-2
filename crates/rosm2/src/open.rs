//! `rosm2 open [workspace]`: where the window binary is found and what it is
//! started with (#98). The window reads one startup JSON path; the command
//! line writes that file and starts the window on it.
use std::path::{Path, PathBuf};

/// The window binary's file name.
pub const WINDOW_BINARY: &str = "rosm2-app";

/// The environment variable that names the window binary when it is not a
/// sibling of `rosm2`.
pub const WINDOW_VARIABLE: &str = "ROSM2_APP";

/// The window executable inside an installed application bundle, relative to
/// an Applications folder.
pub const BUNDLE_EXECUTABLE: &str = "ROSM-2.app/Contents/MacOS/rosm2-app";

/// The first line shown when no place holds the window binary. The places
/// that were checked follow, one per line after two spaces.
pub const NO_WINDOW: &str = "No window binary rosm2-app was found. Build it beside rosm2, set ROSM2_APP to its path, or install the application bundle. Checked:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowSource {
    Sibling,
    Environment,
    Bundle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub path: PathBuf,
    pub source: WindowSource,
}

/// The first window binary that exists, in this order: the sibling of the
/// running `rosm2` (`executable_dir`), the `ROSM2_APP` path, then the bundle
/// executable under each Applications folder in the order given.
pub fn find_window(
    executable_dir: Option<&Path>,
    environment: Option<PathBuf>,
    applications: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Result<Window, String> {
    let sibling = executable_dir.map(|dir| dir.join(WINDOW_BINARY));
    let bundles = applications
        .iter()
        .map(|folder| folder.join(BUNDLE_EXECUTABLE));
    let candidates: Vec<Window> = sibling
        .into_iter()
        .map(|path| Window {
            path,
            source: WindowSource::Sibling,
        })
        .chain(environment.into_iter().map(|path| Window {
            path,
            source: WindowSource::Environment,
        }))
        .chain(bundles.map(|path| Window {
            path,
            source: WindowSource::Bundle,
        }))
        .collect();
    if let Some(window) = candidates.iter().find(|window| exists(&window.path)) {
        return Ok(window.clone());
    }
    let mut message = NO_WINDOW.to_owned();
    if candidates.is_empty() {
        message.push_str("\n  (nothing: no sibling, no ROSM2_APP, no bundle)");
    }
    for window in &candidates {
        message.push_str("\n  ");
        message.push_str(&window.path.display().to_string());
        if window.source == WindowSource::Environment {
            message.push_str(&format!(" ({WINDOW_VARIABLE})"));
        }
    }
    Err(message)
}

/// The native workers `open` fills in, as (startup key, file name beside the
/// window binary): the same sibling convention the window uses for its
/// supervisor (`Controller::supervisor`), so `scripts/build-natives.py` puts
/// them beside `rosm2-app` and no startup file is written by hand (#236).
pub const NATIVES: [(&str, &str); 3] = [
    ("scene_native", "scene-native"),
    ("harmonic_native", "harmonic-native"),
    ("bridge_native", "bridge-native"),
];

/// The startup JSON the window is started with: the workspace when one was
/// given, the selection only when `--selection` was given explicitly, and each
/// native worker of `NATIVES` whose file exists beside `window`. Without any
/// of them it is empty, and the window opens as it does alone.
pub fn startup(
    workspace: Option<&Path>,
    selection: Option<&Path>,
    window: &Path,
    exists: impl Fn(&Path) -> bool,
) -> serde_json::Value {
    let mut object = serde_json::Map::new();
    if let Some(workspace) = workspace {
        object.insert("workspace".into(), workspace.display().to_string().into());
    }
    if let Some(selection) = selection {
        object.insert("selection".into(), selection.display().to_string().into());
    }
    for (key, file_name) in NATIVES {
        let native = window.with_file_name(file_name);
        if exists(&native) {
            object.insert(key.into(), native.display().to_string().into());
        }
    }
    serde_json::Value::Object(object)
}

/// The name prefix of the startup JSON `open` writes under the temporary
/// directory. The window removes a startup file with this prefix once it has
/// read it, so no file is left per open (#94).
pub const STARTUP_FILE_PREFIX: &str = "rosm2-open-";

/// Shown, with exit 2, when `open` gets more than one word.
pub const OPEN_TAKES_ONE_WORKSPACE: &str = "rosm2 open takes at most one workspace path";

/// Shown, with exit 1, when the workspace path does not canonicalize.
pub fn cannot_open_workspace(path: &Path, error: &str) -> String {
    format!("Workspace {} cannot be opened: {error}", path.display())
}

impl WindowSource {
    /// The place a dry run names.
    pub fn label(self) -> &'static str {
        match self {
            WindowSource::Sibling => "sibling",
            WindowSource::Environment => WINDOW_VARIABLE,
            WindowSource::Bundle => "bundle",
        }
    }
}
