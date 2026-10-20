//! Application settings stored outside the workspace (#85). The runtime
//! architecture records application settings outside source files, so the
//! file lives in the application support directory under the user's Library
//! and is never written inside a workspace. One versioned JSON file maps each
//! canonical absolute workspace root to its layout.
use crate::layout::Layout;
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
    workspaces: BTreeMap<String, Layout>,
}

/// One settings file. `read_layout` and `write_layout` act on one workspace
/// root and leave every other root as it was.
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
            .copied()
            .unwrap_or_default())
    }

    /// Remember `layout` for `workspace_root`. The file is read first so other
    /// roots are kept, and it is replaced atomically. A file that cannot be
    /// read is left in place and the write is an error.
    pub fn write_layout(&self, workspace_root: &Path, layout: Layout) -> Result<(), String> {
        let mut file = self.load()?;
        file.version = SETTINGS_VERSION;
        file.workspaces.insert(key(workspace_root), layout);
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
