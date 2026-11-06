//! Application settings stored outside the workspace (#85). The runtime
//! architecture records application settings outside source files, so the
//! file lives in the application support directory under the user's Library
//! and is never written inside a workspace. One versioned JSON file maps each
//! canonical absolute workspace root to its layout, per program to the
//! remembered arguments text (#91), to the window's current runtime
//! selection while a window shows that workspace (#98), and per launch file
//! to its digest when the user chose to evaluate it (#335).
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
    /// The View → Appearance choice, for the whole application (#356).
    #[serde(default)]
    appearance: Appearance,
}

/// View → Appearance (#356): follow macOS, or keep one palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    /// True when the window paints the light palette, given whether macOS
    /// shows a light appearance now.
    pub fn is_light(self, system_is_light: bool) -> bool {
        match self {
            Appearance::System => system_is_light,
            Appearance::Light => true,
            Appearance::Dark => false,
        }
    }

    /// The menu item text.
    pub fn label(self) -> &'static str {
        match self {
            Appearance::System => "System",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }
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
    /// The selection path the window applied, present only while a window
    /// shows this workspace with a selected runtime (#98). The command line
    /// reads it for the workspace that contains its current directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selection: Option<PathBuf>,
    /// The launch files the user chose to evaluate (spec #320 Q10), each with
    /// its digest at that moment: the choice holds until the file changes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    evaluations: BTreeMap<String, String>,
}

/// One write the selection entry tracker asks for (#98).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionWrite {
    Set { root: PathBuf, selection: PathBuf },
    Remove { root: PathBuf },
}

/// What the window has written for the selection entry (#98): the root and
/// the selection path the file holds now, so each change is written once.
/// The entry exists only while a window shows a workspace with a selected
/// runtime, so a command line in an external terminal follows the window
/// and never a window that is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionEntry {
    written: Option<(PathBuf, PathBuf)>,
}

impl SelectionEntry {
    /// The writes that make the file match the published workspace root and
    /// selection path: nothing while either is absent or both are unchanged,
    /// a set when the selection changes, and a remove of the old root before
    /// the set when the workspace changes.
    pub fn follow(&mut self, root: Option<&Path>, selection: Option<&Path>) -> Vec<SelectionWrite> {
        let wanted = root.zip(selection);
        if self
            .written
            .as_ref()
            .map(|(r, s)| (r.as_path(), s.as_path()))
            == wanted
        {
            return Vec::new();
        }
        let mut writes = Vec::new();
        if let Some((old_root, _)) = self.written.take()
            && wanted.is_none_or(|(root, _)| root != old_root)
        {
            writes.push(SelectionWrite::Remove { root: old_root });
        }
        if let Some((root, selection)) = wanted {
            writes.push(SelectionWrite::Set {
                root: root.to_path_buf(),
                selection: selection.to_path_buf(),
            });
            self.written = Some((root.to_path_buf(), selection.to_path_buf()));
        }
        writes
    }

    /// The window closes: the entry it wrote is removed.
    pub fn close(&mut self) -> Vec<SelectionWrite> {
        self.follow(None, None)
    }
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

/// The arguments text the backend holds, as the window knows it, so a change
/// of the field is sent once (#91). A program change replaces the backend's
/// text: it clears it and can fill it with `use_sim_time` (#194). The window
/// then sets the known text to the text the backend published, so the field
/// text is sent when it differs from that text (#282).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SentArguments {
    text: String,
}

impl SentArguments {
    /// The text to send for the field `text`, once: `None` when the backend
    /// already holds it.
    pub fn send(&mut self, text: &str) -> Option<String> {
        (self.text != text).then(|| {
            self.text = text.to_owned();
            self.text.clone()
        })
    }

    /// The backend published `text` after a change it made itself.
    pub fn backend_holds(&mut self, text: &str) {
        self.text = text.to_owned();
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

    /// The selection path remembered for `workspace_root`, or none when the
    /// file, the root or the entry is absent (#98).
    pub fn read_selection(&self, workspace_root: &Path) -> Result<Option<PathBuf>, String> {
        let file = self.load()?;
        Ok(file
            .workspaces
            .get(&key(workspace_root))
            .and_then(|workspace| workspace.selection.clone()))
    }

    /// Remember `selection` for `workspace_root`, or remove the entry when it
    /// is none. The layout and the arguments of that root are kept, and
    /// removing an absent entry is not an error (#98).
    pub fn write_selection(
        &self,
        workspace_root: &Path,
        selection: Option<&Path>,
    ) -> Result<(), String> {
        let mut file = self.load()?;
        file.workspaces
            .entry(key(workspace_root))
            .or_default()
            .selection = selection.map(Path::to_path_buf);
        self.save(file)
    }

    /// The View → Appearance choice, or System when the file is absent.
    pub fn read_appearance(&self) -> Result<Appearance, String> {
        Ok(self.load()?.appearance)
    }

    /// Remember the View → Appearance choice. Every workspace is kept.
    pub fn write_appearance(&self, appearance: Appearance) -> Result<(), String> {
        let mut file = self.load()?;
        file.appearance = appearance;
        self.save(file)
    }

    /// Remember that the user chose to evaluate the launch `file` under
    /// `workspace_root`, with the file's digest now (#335).
    pub fn approve_evaluation(&self, workspace_root: &Path, file: &Path) -> Result<(), String> {
        let digest = rosm_runtime::evidence::digest_file(file).map_err(|e| e.to_string())?;
        let mut file_settings = self.load()?;
        file_settings
            .workspaces
            .entry(key(workspace_root))
            .or_default()
            .evaluations
            .insert(key(file), digest);
        self.save(file_settings)
    }

    /// Whether the user chose to evaluate the launch `file` under
    /// `workspace_root` and the file has not changed since (#335).
    pub fn evaluation_approved(&self, workspace_root: &Path, file: &Path) -> Result<bool, String> {
        let settings = self.load()?;
        Ok(settings
            .workspaces
            .get(&key(workspace_root))
            .and_then(|workspace| workspace.evaluations.get(&key(file)))
            .is_some_and(|digest| {
                rosm_runtime::evidence::digest_file(file).is_ok_and(|now| now == *digest)
            }))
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
                    ..SettingsFile::default()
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
