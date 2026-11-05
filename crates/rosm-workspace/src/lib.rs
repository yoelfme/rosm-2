//! Static workspace discovery and explicit, owned local build/run operations.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};
pub type Result<T> = std::result::Result<T, String>;
pub mod entry_points;
pub mod from_launch;
pub mod launch;
pub use entry_points::{
    ARGUMENTS_NOT_READABLE, ENTRY_POINTS_NOT_READABLE, EntryPoint, EntryPointKind, LaunchArgument,
    is_launch_file,
};
pub use launch::{LaunchDescription, LaunchProcess, read_launch_file, read_python_launch_file};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
    pub build_type: String,
    /// The blocking keys: `depend`, `build_depend`, `build_export_depend` and
    /// the buildtool tags. A missing one refuses the Build (#120).
    pub dependencies: Vec<String>,
    /// The warning keys: `exec_depend`, `test_depend` and `doc_depend`. A
    /// missing one is a warning line and never stops the Build (#120, #308).
    #[serde(default)]
    pub warning_dependencies: Vec<String>,
    /// The declared entry points, sorted by kind then name (#82).
    #[serde(default)]
    pub entry_points: Vec<EntryPoint>,
    /// Readability notes: what discovery could not read without running
    /// project code.
    #[serde(default)]
    pub notes: Vec<String>,
}
impl Package {
    /// Rerun entry point discovery with the install space of the current
    /// successful build, or without one.
    pub fn discover_entry_points(&mut self, install: Option<&Path>) {
        let found = entry_points::discover(&self.name, &self.path, install);
        self.entry_points = found.entry_points;
        self.notes = found.notes;
    }
    /// The manifest fields alone, for a comparison that ignores entry points.
    fn manifest(&self) -> (&str, &str, &Path, &str, &[String], &[String]) {
        (
            &self.name,
            &self.version,
            &self.path,
            &self.build_type,
            &self.dependencies,
            &self.warning_dependencies,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    pub root: PathBuf,
    pub packages: Vec<Package>,
}
impl Workspace {
    /// The one addition to the cleared environment of an owned run (#129):
    /// `HOME` under the workspace's `.rosm/`, shared between runs, so a
    /// window program keeps its layout and writes nothing into the real home.
    fn run_home(&self) -> PathBuf {
        self.root.join(".rosm/home")
    }
    /// Read manifests and declared entry points as text. Setup and launch
    /// programs are never evaluated. Install-space executables need
    /// `with_install`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        let mut packages = Vec::new();
        discover(&root, &mut packages)?;
        for package in &mut packages {
            package.discover_entry_points(None);
        }
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        let mut names = BTreeSet::new();
        for p in &packages {
            if !names.insert(&p.name) {
                return Err(format!("duplicate package: {}", p.name));
            }
        }
        if packages.is_empty() {
            return Err("no ROS package.xml manifests found".into());
        }
        Ok(Self { root, packages })
    }
    /// The same workspace with entry points discovered against the install
    /// space of the current successful build, or against none.
    pub fn with_install(mut self, install: Option<&Path>) -> Self {
        for package in &mut self.packages {
            package.discover_entry_points(install);
        }
        self
    }
    /// True when both workspaces describe the same manifests. Entry points
    /// are ignored because they change with the install space.
    fn same_manifests(&self, other: &Self) -> bool {
        self.root == other.root
            && self.packages.len() == other.packages.len()
            && self
                .packages
                .iter()
                .zip(&other.packages)
                .all(|(a, b)| a.manifest() == b.manifest())
    }
}
/// The dependency tag rule (#120): from `package.xml` tags and their keys to
/// the sorted blocking keys and the sorted warning keys. `exec_depend`,
/// `test_depend` and `doc_depend` warn, as colcon does not need them to build
/// (#308); every other `depend` tag blocks. A key under both kinds of tag
/// blocks.
pub fn dependency_keys<'a>(
    tags: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (Vec<String>, Vec<String>) {
    let (mut blocking, mut warning) = (BTreeSet::new(), BTreeSet::new());
    for (tag, key) in tags {
        match tag {
            "exec_depend" | "test_depend" | "doc_depend" => warning.insert(key.to_owned()),
            "depend" => blocking.insert(key.to_owned()),
            tag if tag.ends_with("_depend") => blocking.insert(key.to_owned()),
            _ => continue,
        };
    }
    let warning = warning.difference(&blocking).cloned().collect();
    (blocking.into_iter().collect(), warning)
}
/// The RoboStack name rule (#120): a ROS package name (a lowercase letter,
/// then lowercase letters, digits and underscores) maps to `ros-jazzy-` plus
/// the key with underscores as dashes; a system key such as `python3-pytest`
/// maps to none, because the window never guesses a conda name.
pub fn robostack_name(key: &str) -> Option<String> {
    let ros_name = key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    ros_name.then(|| format!("ros-jazzy-{}", key.replace('_', "-")))
}
fn discover(path: &Path, packages: &mut Vec<Package>) -> Result<()> {
    if path.join("COLCON_IGNORE").exists() {
        return Ok(());
    }
    let manifest = path.join("package.xml");
    if manifest.is_file() {
        let xml = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
        let document =
            roxmltree::Document::parse(&xml).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let root = document.root_element();
        if root.tag_name().name() != "package" {
            return Err(format!("{}: expected package element", manifest.display()));
        }
        let field = |name| {
            root.children()
                .find(|n| n.has_tag_name(name))
                .and_then(|n| n.text())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| format!("{}: missing {name}", manifest.display()))
        };
        let name = field("name")?;
        if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("invalid package name".into());
        }
        let (dependencies, warning_dependencies) = dependency_keys(
            root.children()
                .filter(|n| n.is_element())
                .filter_map(|n| Some((n.tag_name().name(), n.text()?.trim()))),
        );
        let build_type = root
            .children()
            .find(|n| n.has_tag_name("export"))
            .and_then(|n| n.children().find(|n| n.has_tag_name("build_type")))
            .and_then(|n| n.text())
            .unwrap_or("catkin")
            .trim()
            .to_owned();
        packages.push(Package {
            name,
            version: field("version")?,
            path: path.to_owned(),
            build_type,
            dependencies,
            warning_dependencies,
            entry_points: Vec::new(),
            notes: Vec::new(),
        });
        return Ok(());
    }
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.')
            || ["build", "install", "log", "target"]
                .iter()
                .any(|n| name == *n)
        {
            continue;
        }
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            discover(&entry.path(), packages)?;
        }
    }
    Ok(())
}

/// The keys of one package that the selected prefixes do not provide (#120).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingDependencies {
    pub package: String,
    pub blocking: Vec<String>,
    pub warning: Vec<String>,
}
/// The workspace manifest: the `pixi.toml` beside the selected `runtime.json`,
/// when it exists (#120).
pub fn manifest_path(selection_file: &Path) -> Option<PathBuf> {
    Some(selection_file.with_file_name("pixi.toml")).filter(|p| p.is_file())
}
/// The manifest label the package row and the Build refusal share (#120).
pub const NO_MANIFEST: &str = "no manifest";
pub fn manifest_label(manifest: Option<&Path>) -> String {
    match manifest {
        Some(path) => format!("manifest {}", path.display()),
        None => NO_MANIFEST.into(),
    }
}
/// The Build refusal for a missing blocking dependency: its sentence, then
/// the manifest label (#120).
pub fn missing_dependency_refusal(package: &str, key: &str, manifest: Option<&Path>) -> String {
    format!(
        "dependency {key} required by {package} is unavailable in the selected environment; provision it explicitly before building; {}",
        manifest_label(manifest)
    )
}
use rosm_runtime::assets::RuntimeAssets;
use rosm_runtime::context::{self, ResolvedContext, Selection};
use rosm_runtime::protocol::{
    Event, EventEnvelope, Identity, MAX_FRAME_BYTES, RunIdentity, StopPhase,
};
use rosm_runtime::supervision::{LaunchSpec, NativeClosure};
use std::os::unix::fs::DirBuilderExt;
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom, Write},
    process::{Child, ChildStdin, Command, Stdio},
};
/// The index in a program command's `args` where the user's arguments begin:
/// after `-I`, `-B`, `-u`, the program worker, the context record and the
/// script. Everything from here on is redacted in the record's public command
/// metadata, and the Runs view reads its arguments line from here (#90).
pub const PROGRAM_ARGUMENTS_START: usize = 6;
/// The file beside a script or console script run's `context.json` where
/// `workers/workspace_program.py` writes, one JSON string per line, the fully
/// qualified name of each node the program creates. The window owns those
/// nodes by this report (#162).
pub const PROGRAM_NODES_FILE: &str = "nodes.jsonl";
/// The record kind of an install operation (#121): `pixi install` on the
/// manifest beside the runtime selection.
pub const INSTALL_KIND: &str = "install";
/// The context of a run that has none (#140): an install runs before the
/// workspace environment's prefix exists, so its record names no ROS context.
pub const NO_CONTEXT: &str = "no context";
/// Start an install run (#121, #140): `pixi install` on `manifest` as a
/// one-process run that the supervisor starts itself (ADR 0005), with the
/// manifest's folder as working directory, `environment` alone and no ROS
/// context, recorded under `INSTALL_KIND`. `pixi` is the executable the caller
/// resolved; nothing here searches a path.
pub fn start_install(
    supervisor: &Path,
    evidence: &Path,
    manifest: &Path,
    pixi: &Path,
    environment: BTreeMap<String, String>,
) -> Result<OwnedOperation> {
    let cwd = manifest
        .parent()
        .filter(|folder| manifest.is_absolute() && !folder.as_os_str().is_empty())
        .ok_or("manifest path must be absolute")?;
    if !supervisor.is_absolute() || !evidence.is_absolute() {
        return Err("supervisor and evidence paths must be absolute".into());
    }
    let command = CommandPreview {
        executable: pixi.to_owned(),
        args: vec![
            "install".into(),
            "--manifest-path".into(),
            manifest.to_string_lossy().into_owned(),
        ],
        cwd: cwd.to_owned(),
        environment,
    };
    fs::DirBuilder::new()
        .mode(0o700)
        .create(evidence)
        .map_err(|e| e.to_string())?;
    let evidence = fs::canonicalize(evidence).map_err(|e| e.to_string())?;
    let identity = Identity {
        context_id: NO_CONTEXT.into(),
        context_generation: 0,
        run: None,
    };
    write_json(
        &evidence.join("operation.json"),
        &serde_json::json!({"kind":INSTALL_KIND,"identity":identity}),
    )?;
    let mut argv = vec![command.executable.to_string_lossy().into_owned()];
    argv.extend(command.args.iter().cloned());
    let spec = LaunchSpec {
        identity,
        role: INSTALL_KIND.into(),
        required_operations: ["execute".into()].into(),
        executable: PathBuf::new(),
        args: Vec::new(),
        secret_argument_indices: Default::default(),
        cwd: command.cwd.clone(),
        environment: command.environment.clone(),
        // No context has no lock; the field only has to be a digest.
        runtime_lock_sha256: "0".repeat(64),
        closure: NativeClosure::Infrastructure,
        launch: Some(LaunchDescription {
            processes: vec![LaunchProcess {
                name: "pixi".into(),
                argv,
                cwd: None,
                environment: Vec::new(),
                node: None,
                on_exit: None,
            }],
            ..Default::default()
        }),
    };
    OwnedOperation::spawn(
        supervisor,
        evidence,
        spec,
        command,
        INSTALL_KIND,
        Vec::new(),
    )
}
/// The record kind of a launch run (#131): the supervisor executes the
/// launch description of the selected launch file.
pub const LAUNCH_KIND: &str = "launch";
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandPreview {
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub environment: BTreeMap<String, String>,
}
#[derive(Clone, Debug)]
pub struct PreparedWorkspace {
    pub workspace: Workspace,
    resolved: ResolvedContext,
    assets: RuntimeAssets,
}
#[derive(Clone, Debug)]
pub struct BuiltWorkspace {
    pub workspace: Workspace,
    resolved: ResolvedContext,
    pub build_evidence: PathBuf,
    assets: RuntimeAssets,
}
impl Workspace {
    pub fn prepare(&self, selection: Selection) -> Result<PreparedWorkspace> {
        self.prepare_with_repository(selection, None)
    }
    pub fn prepare_with_repository(
        &self,
        selection: Selection,
        repository: Option<&Path>,
    ) -> Result<PreparedWorkspace> {
        self.prepare_with_manifest(selection, repository, None)
    }
    /// The keys of each package that no selected prefix provides, by the
    /// tag rule: a blocking key refuses the Build, a warning key is shown
    /// only. Another discovered workspace package satisfies a key (#120).
    pub fn missing_dependencies(&self, prefixes: &[PathBuf]) -> Vec<MissingDependencies> {
        let missing = |keys: &[String]| {
            keys.iter()
                .filter(|key| !self.packages.iter().any(|p| p.name == **key))
                .filter(|key| {
                    !prefixes.iter().any(|prefix| {
                        prefix
                            .join("share/ament_index/resource_index/packages")
                            .join(key)
                            .is_file()
                    })
                })
                .cloned()
                .collect()
        };
        self.packages
            .iter()
            .map(|package| MissingDependencies {
                package: package.name.clone(),
                blocking: missing(&package.dependencies),
                warning: missing(&package.warning_dependencies),
            })
            .collect()
    }
    /// Prepare with the workspace manifest, the `pixi.toml` beside the
    /// selected `runtime.json`, named in a dependency refusal (#120).
    pub fn prepare_with_manifest(
        &self,
        mut selection: Selection,
        repository: Option<&Path>,
        manifest: Option<&Path>,
    ) -> Result<PreparedWorkspace> {
        selection.cwd = self.root.clone();
        selection.run = None;
        let resolved = context::resolve(selection).map_err(|e| e.to_string())?;
        if !resolved
            .selection
            .runtime_prefix
            .join("bin/colcon")
            .is_file()
        {
            return Err("selected colcon dependency unavailable".into());
        }
        for package in &self.packages {
            if !["ament_cmake", "ament_python"].contains(&package.build_type.as_str()) {
                return Err(format!(
                    "unsupported build type {} in {}",
                    package.build_type, package.name
                ));
            }
        }
        let mut prefixes = resolved.selection.overlays.clone();
        prefixes.push(resolved.selection.runtime_prefix.clone());
        if let Some(missing) = self
            .missing_dependencies(&prefixes)
            .iter()
            .find(|m| !m.blocking.is_empty())
        {
            return Err(missing_dependency_refusal(
                &missing.package,
                &missing.blocking[0],
                manifest,
            ));
        }
        let assets = RuntimeAssets::resolve(repository).map_err(|e| e.to_string())?;
        assets
            .file("workers/workspace_operation.py")
            .map_err(|e| e.to_string())?;
        assets
            .file("workers/workspace_program.py")
            .map_err(|e| e.to_string())?;
        Ok(PreparedWorkspace {
            workspace: self.clone(),
            resolved,
            assets,
        })
    }
}
impl PreparedWorkspace {
    pub fn repository(&self) -> &Path {
        self.assets.root()
    }
    /// Reopen retained successful build evidence; revalidate all selected native artifacts.
    pub fn open_build(&self, evidence: &Path) -> Result<BuiltWorkspace> {
        let record: serde_json::Value = serde_json::from_reader(
            fs::File::open(evidence.join("built-context.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let exit: serde_json::Value = serde_json::from_reader(
            fs::File::open(evidence.join("exit.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if exit["returncode"] != 0 {
            return Err("retained build did not succeed".into());
        }
        let mut selection = self.resolved.selection.clone();
        selection.overlays.insert(
            0,
            fs::canonicalize(evidence.join("install")).map_err(|e| e.to_string())?,
        );
        let resolved = context::resolve(selection).map_err(|e| e.to_string())?;
        if record["identity"]["context_id"] != resolved.identity.context_id
            || record["selection"]["cwd"] != self.workspace.root.to_string_lossy().as_ref()
        {
            return Err(
                "retained build environment changed or belongs to another workspace".into(),
            );
        }
        Ok(BuiltWorkspace {
            workspace: self.workspace.clone(),
            resolved,
            build_evidence: evidence.to_owned(),
            assets: self.assets.clone(),
        })
    }
    pub fn selection(&self) -> &Selection {
        &self.resolved.selection
    }
    pub fn identity(&self) -> &Identity {
        &self.resolved.identity
    }
    /// The exact environment of the selected context, as owned programs
    /// and the console session get it.
    pub fn environment(&self) -> &std::collections::BTreeMap<String, String> {
        &self.resolved.environment
    }
    pub fn build_preview(&self, evidence: &Path) -> Result<CommandPreview> {
        if !evidence.is_absolute() {
            return Err("evidence directory must be absolute".into());
        }
        let prefix = &self.resolved.selection.runtime_prefix;
        let mut environment = self.resolved.environment.clone();
        environment.insert(
            "ROS_LOG_DIR".into(),
            evidence.join("ros-logs").to_string_lossy().into(),
        );
        environment.insert(
            "CMAKE_PREFIX_PATH".into(),
            environment["AMENT_PREFIX_PATH"].clone(),
        );
        environment.insert("CONDA_PREFIX".into(), prefix.to_string_lossy().into());
        environment.insert("PYTHONNOUSERSITE".into(), "1".into());
        environment.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
        environment.insert(
            "HOME".into(),
            self.workspace.run_home().to_string_lossy().into(),
        );
        if cfg!(target_os = "macos") {
            let sdk = Command::new("/usr/bin/xcrun")
                .args(["--sdk", "macosx", "--show-sdk-path"])
                .output()
                .map_err(|e| e.to_string())?;
            if !sdk.status.success() {
                return Err(format!(
                    "macOS SDK unavailable: {}",
                    String::from_utf8_lossy(&sdk.stderr)
                ));
            }
            environment.insert(
                "SDKROOT".into(),
                String::from_utf8_lossy(&sdk.stdout).trim().into(),
            );
        }
        let mut args = vec![
            "-I".into(),
            "-B".into(),
            prefix.join("bin/colcon").to_string_lossy().into(),
            "--log-base".into(),
            evidence.join("colcon-log").to_string_lossy().into(),
            "build".into(),
            "--merge-install".into(),
            "--build-base".into(),
            evidence.join("build").to_string_lossy().into(),
            "--install-base".into(),
            evidence.join("install").to_string_lossy().into(),
            "--base-paths".into(),
        ];
        args.extend(
            self.workspace
                .packages
                .iter()
                .map(|p| p.path.to_string_lossy().into()),
        );
        args.extend([
            "--event-handlers".into(),
            "console_direct+".into(),
            "--cmake-args".into(),
            format!(
                "-DPython_EXECUTABLE={}",
                prefix.join("bin/python").display()
            ),
            format!(
                "-DPython3_EXECUTABLE={}",
                prefix.join("bin/python").display()
            ),
            "-DPython_FIND_VIRTUALENV=ONLY".into(),
            "-DPython3_FIND_VIRTUALENV=ONLY".into(),
        ]);
        Ok(CommandPreview {
            executable: prefix.join("bin/python"),
            args,
            cwd: self.workspace.root.clone(),
            environment,
        })
    }
    /// Start a console session (#100, ADR 0004): the console worker attaches
    /// `shell` to the terminal replica at `replica` under the supervisor,
    /// recorded as a console record named `id` in `evidence`. The session is
    /// a view of the window, not an owned run, so it needs no build.
    pub fn start_console(
        &self,
        supervisor: &Path,
        evidence: &Path,
        id: &str,
        shell: CommandPreview,
        replica: &Path,
    ) -> Result<OwnedOperation> {
        let mut selection = self.resolved.selection.clone();
        selection.run = Some(RunIdentity {
            id: id.into(),
            generation: 1,
        });
        let resolved = context::resolve(selection).map_err(|e| e.to_string())?;
        OwnedOperation::start_with(
            supervisor,
            evidence,
            &resolved,
            shell,
            "console",
            &self.assets,
            Launcher::console(replica),
            None,
        )
    }
    pub fn start_build(&self, supervisor: &Path, evidence: &Path) -> Result<OwnedOperation> {
        unchanged(
            &self.resolved,
            "selected environment changed since preparation; prepare again",
        )?;
        let current = Workspace::open(&self.workspace.root)?;
        if !current.same_manifests(&self.workspace) {
            return Err("workspace manifests changed since preparation; prepare again".into());
        }
        let command = self.build_preview(evidence)?;
        fs::create_dir_all(self.workspace.run_home()).map_err(|e| e.to_string())?;
        OwnedOperation::start(
            supervisor,
            evidence,
            &self.resolved,
            command,
            "build",
            &self.assets,
        )
    }
    /// Whether the selected lock no longer digests as it did at preparation
    /// (#121): true after an install that rewrote it, and when the context
    /// can no longer be resolved at all.
    pub fn lock_changed(&self) -> bool {
        context::resolve(self.resolved.selection.clone())
            .map(|fresh| fresh.runtime_lock_sha256 != self.resolved.runtime_lock_sha256)
            .unwrap_or(true)
    }
    pub fn finish_build(&self, operation: &mut OwnedOperation) -> Result<BuiltWorkspace> {
        let update = operation.poll()?;
        if operation.kind != "build"
            || operation.identity != self.resolved.identity
            || operation.cwd != self.workspace.root
            || !update.finished
            || update.exit_code != Some(0)
        {
            return Err(
                "workspace is not ready: selected build has not completed successfully".into(),
            );
        }
        let mut selection = self.resolved.selection.clone();
        selection
            .overlays
            .insert(0, operation.evidence.join("install"));
        let resolved = context::resolve(selection).map_err(|e| e.to_string())?;
        write_json(&operation.evidence.join("built-context.json"), &resolved)?;
        Ok(BuiltWorkspace {
            workspace: self.workspace.clone(),
            resolved,
            build_evidence: operation.evidence.clone(),
            assets: self.assets.clone(),
        })
    }
}
/// The context still resolves to the identity it had at preparation or at
/// the build; `changed` is the refusal otherwise. The identity covers the
/// domain and the discovery range, so the check reads the unadjusted
/// selection.
fn unchanged(resolved: &ResolvedContext, changed: &str) -> Result<()> {
    let fresh = context::resolve(resolved.selection.clone()).map_err(|e| e.to_string())?;
    if fresh.identity.context_id != resolved.identity.context_id {
        return Err(changed.into());
    }
    Ok(())
}
impl BuiltWorkspace {
    pub fn repository(&self) -> &Path {
        self.assets.root()
    }
    pub fn selection(&self) -> &Selection {
        &self.resolved.selection
    }
    pub fn identity(&self) -> &Identity {
        &self.resolved.identity
    }
    /// The same build under the ROS context of an open simulation (#192):
    /// its domain and discovery range, the workspace overlays unchanged. The
    /// workspace must still resolve as it did at the build.
    pub fn beside(&self, domain: u16, discovery: context::Discovery) -> Result<BuiltWorkspace> {
        unchanged(
            &self.resolved,
            "workspace environment changed after build; prepare and build again",
        )?;
        let mut selection = self.resolved.selection.clone();
        selection.domain = domain;
        selection.discovery = discovery;
        Ok(BuiltWorkspace {
            resolved: context::resolve(selection).map_err(|e| e.to_string())?,
            ..self.clone()
        })
    }
    pub fn launch_python(
        &self,
        script: &Path,
        args: &[String],
        run: RunIdentity,
        supervisor: &Path,
        evidence: &Path,
    ) -> Result<OwnedOperation> {
        let (resolved, preview) = self.python_command(script, args, run, evidence)?;
        fs::create_dir_all(self.workspace.run_home()).map_err(|e| e.to_string())?;
        OwnedOperation::start(
            supervisor,
            evidence,
            &resolved,
            preview,
            "run",
            &self.assets,
        )
    }
    /// Start a launch run (#131): read the launch file's description with the
    /// given `name:=value` pairs, the description worker for a Python file and
    /// the native reader otherwise, and hand it to the supervisor, which starts
    /// every process itself. A reader refusal is returned as its sentence.
    pub fn launch_file(
        &self,
        file: &Path,
        arguments: &[(String, String)],
        run: RunIdentity,
        supervisor: &Path,
        evidence: &Path,
    ) -> Result<OwnedOperation> {
        let (resolved, mut command) = self.python_command(file, &[], run, evidence)?;
        let file = fs::canonicalize(file).map_err(|e| e.to_string())?;
        let python = command.executable.clone();
        // The reader sees the environment the processes get, HOME included.
        let environment = command.environment.clone();
        let read = |context: &Path| {
            if file.to_string_lossy().ends_with(".py") {
                read_python_launch_file(
                    &python,
                    &self.assets,
                    context,
                    &file,
                    arguments,
                    &environment,
                )
            } else {
                read_launch_file(&file, arguments, &environment)
            }
        };
        // The public command of a launch run is the file and its pairs.
        command.executable = file.clone();
        command.args = arguments
            .iter()
            .map(|(name, value)| format!("{name}:={value}"))
            .collect();
        fs::create_dir_all(self.workspace.run_home()).map_err(|e| e.to_string())?;
        OwnedOperation::start_with(
            supervisor,
            evidence,
            &resolved,
            command,
            LAUNCH_KIND,
            &self.assets,
            Launcher::workspace_operation(),
            Some(&read),
        )
    }
    /// Exact selected invocation, resolved without running project code.
    pub fn python_preview(
        &self,
        script: &Path,
        args: &[String],
        run: RunIdentity,
        evidence: &Path,
    ) -> Result<CommandPreview> {
        self.python_command(script, args, run, evidence)
            .map(|(_, command)| command)
    }
    fn python_command(
        &self,
        script: &Path,
        args: &[String],
        run: RunIdentity,
        evidence: &Path,
    ) -> Result<(context::ResolvedContext, CommandPreview)> {
        let script = fs::canonicalize(script).map_err(|e| e.to_string())?;
        // A built console script lives in this build's install space, which an
        // explicit evidence root puts outside the workspace (#221, #273).
        let inside = script.starts_with(&self.workspace.root)
            || fs::canonicalize(self.build_evidence.join("install"))
                .is_ok_and(|install| script.starts_with(install));
        if !inside || !script.is_file() {
            return Err(
                "entrypoint must be a file inside the selected workspace or its build's install space"
                    .into(),
            );
        }
        let mut selection = self.resolved.selection.clone();
        selection.run = Some(run);
        let resolved = context::resolve(selection).map_err(|e| e.to_string())?;
        if resolved.identity.context_id != self.resolved.identity.context_id {
            return Err(
                "workspace environment changed after build; prepare and build again".into(),
            );
        }
        let mut argv = vec![
            "-I".into(),
            "-B".into(),
            "-u".into(),
            self.assets
                .file("workers/workspace_program.py")
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into(),
            evidence.join("context.json").to_string_lossy().into(),
            script.to_string_lossy().into(),
        ];
        argv.extend_from_slice(args);
        let mut environment = resolved.environment.clone();
        environment.insert(
            "ROS_LOG_DIR".into(),
            evidence.join("ros-logs").to_string_lossy().into(),
        );
        environment.insert(
            "HOME".into(),
            self.workspace.run_home().to_string_lossy().into(),
        );
        let preview = CommandPreview {
            executable: resolved.selection.runtime_prefix.join("bin/python"),
            args: argv,
            cwd: self.workspace.root.clone(),
            environment,
        };
        Ok((resolved, preview))
    }
}
fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(file, value).map_err(|e| e.to_string())
}
#[derive(Clone, Debug, Serialize)]
pub struct OperationUpdate {
    pub stdout: String,
    pub stderr: String,
    pub events: String,
    /// The latest `stop_escalated` phase among the event lines drained by this
    /// poll. A line split across two polls is reported by the later poll (#77).
    pub stop_phase: Option<StopPhase>,
    pub finished: bool,
    pub exit_code: Option<i32>,
    /// True only for an explicit stop with successful supervisor cleanup.
    pub stopped: bool,
    /// True once the owner asked for the stop, whatever the cleanup did
    /// (#111). A run that ends by itself never sets it.
    pub stop_requested: bool,
}
/// Reads a launch run's description, given the run's context record (#131).
type ReadDescription<'a> = dyn Fn(&Path) -> Result<LaunchDescription> + 'a;
/// Owns the supervisor control pipe. Dropping it invokes existing owner-loss cleanup.
pub struct OwnedOperation {
    child: Option<Child>,
    input: Option<ChildStdin>,
    evidence: PathBuf,
    identity: Identity,
    kind: String,
    cwd: PathBuf,
    offsets: [u64; 4],
    /// The incomplete last event line from the previous poll.
    partial_event: Vec<u8>,
    finished: bool,
    exit_code: Option<i32>,
    stop_sent: bool,
    stop_requested: bool,
    cleanup_succeeded: bool,
    launch_nodes: Vec<(String, Option<String>)>,
}
/// Which worker the supervisor chain starts for an operation, and how the
/// selected command reaches it: the worker's asset path, its protocol role
/// and operation, the environment variable that carries the command JSON,
/// and the arguments after the evidence directory.
struct Launcher<'a> {
    worker: &'a str,
    role: &'a str,
    operation: &'a str,
    variable: &'a str,
    extra_args: Vec<String>,
}
impl Launcher<'static> {
    /// The workspace operation worker for builds and program runs.
    fn workspace_operation() -> Self {
        Self {
            worker: "workers/workspace_operation.py",
            role: "workspace_operation",
            operation: "execute",
            variable: "ROSM_WORKSPACE_COMMAND",
            extra_args: Vec::new(),
        }
    }
    /// The console session worker (#100): it attaches the shell to the
    /// terminal replica named by its last argument.
    fn console(replica: &Path) -> Self {
        Self {
            worker: "workers/console_session.py",
            role: rosm_runtime::supervision::CONSOLE_ROLE,
            operation: "console",
            variable: "ROSM_CONSOLE_COMMAND",
            extra_args: vec![replica.to_string_lossy().into_owned()],
        }
    }
}
impl OwnedOperation {
    fn start(
        supervisor: &Path,
        evidence: &Path,
        resolved: &ResolvedContext,
        command: CommandPreview,
        kind: &str,
        assets: &RuntimeAssets,
    ) -> Result<Self> {
        Self::start_with(
            supervisor,
            evidence,
            resolved,
            command,
            kind,
            assets,
            Launcher::workspace_operation(),
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn start_with(
        supervisor: &Path,
        evidence: &Path,
        resolved: &ResolvedContext,
        mut command: CommandPreview,
        kind: &str,
        assets: &RuntimeAssets,
        launcher: Launcher<'_>,
        launch: Option<&ReadDescription>,
    ) -> Result<Self> {
        if !supervisor.is_absolute() || !evidence.is_absolute() {
            return Err("supervisor and evidence paths must be absolute".into());
        }
        let worker = assets.file(launcher.worker).map_err(|e| e.to_string())?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(evidence)
            .map_err(|e| e.to_string())?;
        let evidence = fs::canonicalize(evidence).map_err(|e| e.to_string())?;
        write_json(&evidence.join("context.json"), resolved)?;
        command.environment.insert(
            "ROS_LOG_DIR".into(),
            evidence.join("ros-logs").to_string_lossy().into(),
        );

        write_json(
            &evidence.join("operation.json"),
            &serde_json::json!({"kind":kind,"identity":resolved.identity}),
        )?;
        let mut environment = command.environment.clone();
        environment.insert(
            "ROS_LOG_DIR".into(),
            evidence.join("ros-logs").to_string_lossy().into(),
        );
        environment.insert(
            launcher.variable.into(),
            serde_json::to_string(&command).map_err(|e| e.to_string())?,
        );
        let mut args = vec![
            "-I".into(),
            "-B".into(),
            worker.to_string_lossy().into(),
            evidence.to_string_lossy().into(),
        ];
        args.extend(launcher.extra_args);
        let mut spec = LaunchSpec {
            identity: resolved.identity.clone(),
            role: launcher.role.into(),
            required_operations: [launcher.operation.into()].into(),
            executable: resolved.selection.runtime_prefix.join("bin/python"),
            args,
            secret_argument_indices: Default::default(),
            cwd: command.cwd.clone(),
            environment,
            runtime_lock_sha256: resolved.runtime_lock_sha256.clone(),
            closure: NativeClosure::Ros,
            launch: None,
        };
        // A launch run has no launcher: the supervisor starts the processes
        // of the description, read after the context record exists (#131).
        let mut launch_nodes = Vec::new();
        if let Some(read) = launch {
            // The folder was created above for this run alone, so a refused
            // read leaves no record behind.
            let description = read(&evidence.join("context.json")).inspect_err(|_| {
                let _ = fs::remove_dir_all(&evidence);
            })?;
            launch_nodes = description
                .processes
                .iter()
                .map(|p| (p.name.clone(), p.node.clone()))
                .collect();
            spec.launch = Some(description);
            spec.executable = PathBuf::new();
            spec.args.clear();
            spec.environment.remove(launcher.variable);
        }
        Self::spawn(supervisor, evidence, spec, command, kind, launch_nodes)
    }
    /// Write the public command and launch records and hand the private
    /// launch to the supervisor.
    fn spawn(
        supervisor: &Path,
        evidence: PathBuf,
        spec: LaunchSpec,
        command: CommandPreview,
        kind: &str,
        launch_nodes: Vec<(String, Option<String>)>,
    ) -> Result<Self> {
        let command_spec = LaunchSpec {
            executable: command.executable.clone(),
            args: command.args.clone(),
            environment: command.environment.clone(),
            secret_argument_indices: if kind == "run" {
                (PROGRAM_ARGUMENTS_START..command.args.len()).collect()
            } else if kind == LAUNCH_KIND {
                (0..command.args.len()).collect()
            } else {
                Default::default()
            },
            ..spec.clone()
        };
        let public_command = rosm_runtime::diagnostics::public_launch(&command_spec);
        write_json(
            &evidence.join("command.json"),
            &CommandPreview {
                executable: public_command.executable,
                args: public_command.args,
                cwd: public_command.cwd,
                environment: public_command.environment,
            },
        )?;
        write_json(
            &evidence.join("launch.json"),
            &rosm_runtime::diagnostics::public_launch(&spec),
        )?;
        let mut private_launch = serde_json::to_vec(&spec).map_err(|e| e.to_string())?;
        private_launch.push(b'\n');
        if private_launch.len() > rosm_runtime::protocol::MAX_FRAME_BYTES {
            return Err("selected command exceeds bounded private launch channel".into());
        }
        let events = fs::File::create(evidence.join("events.jsonl")).map_err(|e| e.to_string())?;
        let errors =
            fs::File::create(evidence.join("supervisor.stderr")).map_err(|e| e.to_string())?;
        let mut child = Command::new(supervisor)
            .arg("run-private")
            .arg(evidence.join("supervisor"))
            .stdin(Stdio::piped())
            .stdout(events)
            .stderr(errors)
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut input = child
            .stdin
            .take()
            .ok_or("supervisor control pipe unavailable")?;
        input
            .write_all(&private_launch)
            .map_err(|e| e.to_string())?;
        let input = Some(input);
        Ok(Self {
            child: Some(child),
            input,
            evidence,
            identity: spec.identity,
            kind: kind.into(),
            cwd: command.cwd,
            offsets: [0; 4],
            partial_event: Vec::new(),
            finished: false,
            exit_code: None,
            stop_sent: false,
            stop_requested: false,
            cleanup_succeeded: false,
            launch_nodes,
        })
    }
    /// A launch run's processes, each with the full node name its
    /// description expects, if any (#132). Empty for every other kind.
    pub fn launch_nodes(&self) -> &[(String, Option<String>)] {
        &self.launch_nodes
    }
    pub fn evidence_dir(&self) -> &Path {
        &self.evidence
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    /// The record kind this operation was started under.
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn stop(&mut self) -> Result<()> {
        self.stop_requested = true;
        self.request_stop()
    }
    fn request_stop(&mut self) -> Result<()> {
        if !self.stop_sent && !self.finished {
            self.input
                .as_mut()
                .ok_or("owner control pipe unavailable")?
                .write_all(b"{\"type\":\"stop\"}\n")
                .map_err(|e| e.to_string())?;
            self.stop_sent = true;
        }
        Ok(())
    }
    pub fn poll(&mut self) -> Result<OperationUpdate> {
        // The worker remains healthy after child completion until this owner requests cleanup.
        if self.exit_code.is_none() && self.evidence.join("exit.json").is_file() {
            let value: serde_json::Value = serde_json::from_reader(
                fs::File::open(self.evidence.join("exit.json")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            self.exit_code = value["returncode"].as_i64().map(|v| v as i32);
            self.request_stop()?;
        }
        if let Some(status) = self
            .child
            .as_mut()
            .ok_or("supervisor handle unavailable")?
            .try_wait()
            .map_err(|e| e.to_string())?
        {
            self.finished = true;
            // A failed cleanup keeps the exit code the launcher recorded (#111).
            self.cleanup_succeeded = status.success();
        }
        let mut chunks = Vec::new();
        let mut stop_phase = None;
        let mut drained = true;
        for (i, name) in [
            "stdout.log",
            "stderr.log",
            "events.jsonl",
            "supervisor.stderr",
        ]
        .into_iter()
        .enumerate()
        {
            let path = self.evidence.join(name);
            let mut bytes = Vec::new();
            if path.is_file() {
                let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
                let length = file.metadata().map_err(|e| e.to_string())?.len();
                file.seek(SeekFrom::Start(self.offsets[i]))
                    .map_err(|e| e.to_string())?;
                file.take(64 * 1024)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                self.offsets[i] += bytes.len() as u64;
                drained &= self.offsets[i] >= length;
            }
            if name == "events.jsonl" {
                stop_phase = self.latest_stop_phase(&bytes);
            }
            chunks.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        let supervisor_errors = chunks.remove(3);
        Ok(OperationUpdate {
            stdout: chunks.remove(0),
            stderr: chunks.remove(0) + &supervisor_errors,
            events: chunks.remove(0),
            stop_phase,
            finished: self.finished && drained,
            exit_code: self.exit_code,
            stopped: self.finished && self.stop_requested && self.cleanup_succeeded,
            stop_requested: self.stop_requested,
        })
    }
}
impl OwnedOperation {
    /// Parse every complete event line in this chunk, prefixed by the partial
    /// line carried over from the last poll, and keep the last escalation phase.
    /// Lines that do not parse are ignored. A partial line longer than one
    /// frame can never complete, so it is dropped.
    fn latest_stop_phase(&mut self, chunk: &[u8]) -> Option<StopPhase> {
        let mut buffered = std::mem::take(&mut self.partial_event);
        buffered.extend_from_slice(chunk);
        let mut phase = None;
        let mut start = 0;
        while let Some(end) = buffered[start..].iter().position(|b| *b == b'\n') {
            if let Ok(EventEnvelope {
                event: Event::StopEscalated { phase: latest },
                ..
            }) = serde_json::from_slice::<EventEnvelope>(&buffered[start..start + end])
            {
                phase = Some(latest);
            }
            start += end + 1;
        }
        if buffered.len() - start <= MAX_FRAME_BYTES {
            self.partial_event = buffered.split_off(start);
        }
        phase
    }
}
impl Drop for OwnedOperation {
    fn drop(&mut self) {
        drop(self.input.take());
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
