//! Application settings stored outside the workspace (#85). The runtime
//! architecture records application settings outside source files, so the
//! file lives in the application support directory under the user's Library
//! and is never written inside a workspace. One versioned JSON file maps each
//! canonical absolute workspace root to its layout and, per program, to the
//! remembered arguments text (#91).
use crate::{
    layout::Layout,
    state::{ProgramIdentity, split_arguments},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// The format version written to the file. A file with another version is an
/// error, never a partial read.
pub const SETTINGS_VERSION: u64 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct SettingsFile {
    version: u64,
    #[serde(default)]
    workspaces: BTreeMap<String, WorkspaceSettings>,
}

/// What the file remembers for one workspace root. The layout fields sit
/// directly under the root, as the first version of the file wrote them, and
/// the arguments map is optional with an empty default, so an older file
/// without it reads as empty text and the version stays (#91).
#[derive(Debug, Default, Serialize, Deserialize)]
struct WorkspaceSettings {
    #[serde(flatten)]
    layout: Layout,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    arguments: BTreeMap<String, String>,
}

/// The arguments text waiting for its write moment (#91). The window marks
/// each change of the field pending and takes the text once at a write
/// moment: when the field loses focus, when Start is pressed, when the
/// program selection changes, and when the workspace or the window closes.
/// A keystroke never writes the file, so an IME composition in progress is
/// never remembered. The text is given only when it parses, so an unbalanced
/// quote is never remembered either; empty text is given, because it removes
/// the entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingArguments {
    text: Option<String>,
}

impl PendingArguments {
    /// Mark `text` as the latest change. Only the latest one is written.
    pub fn edit(&mut self, text: &str) {
        self.text = Some(text.to_owned());
    }

    /// The text to write now, once, or nothing when no change is pending or
    /// the pending text does not parse.
    pub fn take(&mut self) -> Option<String> {
        self.text
            .take()
            .filter(|text| split_arguments(text).is_ok())
    }
}

/// One settings file. Each read and write acts on one workspace root and
/// leaves every other root, and the other values of that root, as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    /// A store at an explicit file path. Tests use a directory under the
    /// system temporary directory.
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The store at `~/Library/Application Support/ROSM-2/settings.json`.
    pub fn in_application_support() -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .ok_or("HOME is not set, so the application support directory is unknown")?;
        Ok(Self::at(
            PathBuf::from(home).join("Library/Application Support/ROSM-2/settings.json"),
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The layout remembered for `workspace_root`, or the default when the
    /// file or the root is absent. The caller passes the canonical absolute
    /// root, because the file is keyed by that exact string.
    pub fn read_layout(&self, workspace_root: &Path) -> Result<Layout, String> {
        let file = self.load()?;
        Ok(file
            .workspaces
            .get(&key(workspace_root))
            .map(|workspace| workspace.layout)
            .unwrap_or_default())
    }

    /// The arguments text remembered for `program` under `workspace_root`,
    /// or empty text when the file, the root, the map or the program is
    /// absent (#91).
    pub fn read_arguments(
        &self,
        workspace_root: &Path,
        program: &ProgramIdentity,
    ) -> Result<String, String> {
        let file = self.load()?;
        Ok(file
            .workspaces
            .get(&key(workspace_root))
            .and_then(|workspace| workspace.arguments.get(&program_key(program)))
            .cloned()
            .unwrap_or_default())
    }

    /// Remember `text` for `program` under `workspace_root`. The layout and
    /// the other programs of that root are kept. An empty text removes the
    /// entry, so it reads back as the absent one does.
    pub fn write_arguments(
        &self,
        workspace_root: &Path,
        program: &ProgramIdentity,
        text: &str,
    ) -> Result<(), String> {
        let mut file = self.load()?;
        let workspace = file.workspaces.entry(key(workspace_root)).or_default();
        if text.is_empty() {
            workspace.arguments.remove(&program_key(program));
        } else {
            workspace
                .arguments
                .insert(program_key(program), text.to_owned());
        }
        self.save(file)
    }

    /// Remember `layout` for `workspace_root`. The file is read first so other
    /// roots are kept, and it is replaced atomically. A file that cannot be
    /// read is left in place and the write is an error.
    pub fn write_layout(&self, workspace_root: &Path, layout: Layout) -> Result<(), String> {
        let mut file = self.load()?;
        file.workspaces
            .entry(key(workspace_root))
            .or_default()
            .layout = layout;
        self.save(file)
    }

    /// Replace the file atomically with `file`.
    fn save(&self, mut file: SettingsFile) -> Result<(), String> {
        file.version = SETTINGS_VERSION;
        let text = serde_json::to_string_pretty(&file).map_err(|e| self.describe(e))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| self.describe(e))?;
        }
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        fs::write(&temporary, text).map_err(|e| self.describe(e))?;
        fs::rename(&temporary, &self.path).map_err(|e| {
            let _ = fs::remove_file(&temporary);
            self.describe(e)
        })
    }

    fn load(&self) -> Result<SettingsFile, String> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(SettingsFile {
                    version: SETTINGS_VERSION,
                    workspaces: BTreeMap::new(),
                });
            }
            Err(error) => return Err(self.describe(error)),
        };
        let file: SettingsFile = serde_json::from_str(&text).map_err(|e| self.describe(e))?;
        if file.version != SETTINGS_VERSION {
            return Err(self.describe(format!(
                "settings version {} is not supported; this build writes version {SETTINGS_VERSION}",
                file.version
            )));
        }
        Ok(file)
    }

    fn describe(&self, error: impl std::fmt::Display) -> String {
        format!("{}: {error}", self.path.display())
    }
}

fn key(workspace_root: &Path) -> String {
    workspace_root.display().to_string()
}

/// The map key of one program: the kind first, so an entry point and a file
/// never share a key.
fn program_key(program: &ProgramIdentity) -> String {
    match program {
        ProgramIdentity::EntryPoint { package, name } => format!("entry_point:{package}:{name}"),
        ProgramIdentity::File { relative_path } => format!("file:{relative_path}"),
    }
}
