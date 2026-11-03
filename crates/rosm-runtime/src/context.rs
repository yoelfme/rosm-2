//! Resolve an explicit native ROS observation context without activating a shell.
use crate::protocol::{Identity, RunIdentity};
use crate::supervision::{LaunchSpec, NativeClosure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Discovery {
    pub range: String,
    pub static_peers: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub runtime_prefix: PathBuf,
    pub runtime_lock: PathBuf,
    /// First prefix wins, for both Python imports and the ament resource index.
    pub overlays: Vec<PathBuf>,
    pub domain: u16,
    pub discovery: Discovery,
    pub cwd: PathBuf,
    pub context_generation: u64,
    pub run: Option<RunIdentity>,
}

impl Selection {
    /// Read a selection file. A `runtime_prefix`, `runtime_lock` or `cwd`
    /// that is not absolute resolves against the file's folder, so a worked
    /// example's selection works as cloned (#188).
    pub fn read(file: &Path) -> Result<Selection> {
        let selected: Selection = serde_json::from_reader(File::open(file)?)?;
        selected.anchored(file)
    }
    /// The selection as read from `file`, with its relative paths, the
    /// overlays included, resolved against the file's folder.
    pub fn anchored(mut self, file: &Path) -> Result<Selection> {
        for path in [
            &mut self.runtime_prefix,
            &mut self.runtime_lock,
            &mut self.cwd,
        ]
        .into_iter()
        .chain(&mut self.overlays)
        {
            *path = anchor(std::mem::take(path), file)?;
        }
        Ok(self)
    }
}

/// `path` as written in `file`: a relative path resolves against the file's
/// folder, an absolute one is returned as it is (#188, #189).
pub fn anchor(path: PathBuf, file: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path);
    }
    Ok(std::path::absolute(file)?
        .parent()
        .ok_or("file has no folder")?
        .join(path))
}

/// The SHA-256 of a file, streamed; the one digest the crate uses.
pub(crate) fn digest(path: &Path) -> Result<String> {
    let mut input = File::open(path)?;
    let mut hash = Sha256::new();
    let mut bytes = [0; 64 * 1024];
    loop {
        let n = input.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn tree(path: &Path) -> Result<BTreeMap<String, String>> {
    fn visit(base: &Path, path: &Path, entries: &mut BTreeMap<String, String>) -> Result<()> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_name() == "__pycache__" || path.extension().is_some_and(|x| x == "pyc") {
                continue;
            }
            if path.is_dir() {
                if entry.file_type()?.is_symlink() {
                    return Err("directory symlinks in overlays are not supported".into());
                }
                visit(base, &path, entries)?;
            } else {
                entries.insert(
                    path.strip_prefix(base)?.to_string_lossy().into(),
                    digest(&path)?,
                );
            }
        }
        Ok(())
    }
    let mut entries = BTreeMap::new();
    visit(path, path, &mut entries)?;
    Ok(entries)
}

fn absolute(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err("context paths must be absolute".into());
    }
    Ok(fs::canonicalize(path)?)
}

/// Validated, content-identified native environment shared by CLI and workbench.
#[derive(Clone, Debug, Serialize)]
pub struct ResolvedContext {
    pub selection: Selection,
    pub identity: Identity,
    pub effective: serde_json::Value,
    pub environment: BTreeMap<String, String>,
    pub runtime_lock_sha256: String,
}

// serde_json's preserve_order feature can be enabled by an unrelated consumer
// (e.g. GPUI). Identity bytes must not depend on Cargo feature unification.
fn canonical_json(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(entries) => {
            let ordered: BTreeMap<_, _> = entries
                .iter()
                .map(|(key, value)| (key.clone(), canonical_json(value)))
                .collect();
            serde_json::Value::Object(ordered.into_iter().collect())
        }
        serde_json::Value::Array(values) => {
            serde_json::Value::Array(values.iter().map(canonical_json).collect())
        }
        other => other.clone(),
    }
}

/// Resolve without launching project code or modifying the selected installation.
pub fn resolve(mut selected: Selection) -> Result<ResolvedContext> {
    if selected.domain > 232
        || !["LOCALHOST", "SUBNET", "OFF"].contains(&selected.discovery.range.as_str())
        || selected
            .discovery
            .static_peers
            .iter()
            .any(|p| p.is_empty() || p.contains([';', '\n', '\0']))
    {
        return Err("invalid ROS domain/discovery selection".into());
    }
    selected.runtime_prefix = absolute(&selected.runtime_prefix)?;
    selected.runtime_lock = absolute(&selected.runtime_lock)?;
    selected.cwd = absolute(&selected.cwd)?;
    selected.overlays = selected
        .overlays
        .iter()
        .map(|p| absolute(p))
        .collect::<Result<_>>()?;
    let python = selected.runtime_prefix.join("bin/python");
    if !python.is_file() {
        return Err("selected Python dependency unavailable".into());
    }
    let lock = digest(&selected.runtime_lock)?;
    let lock_text = fs::read_to_string(&selected.runtime_lock)?;
    for entry in fs::read_dir(selected.runtime_prefix.join("conda-meta"))? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let package: serde_json::Value = serde_json::from_reader(File::open(&path)?)?;
        let url = package["url"]
            .as_str()
            .ok_or("installed package lacks URL")?;
        let sha = package["sha256"]
            .as_str()
            .ok_or("installed package lacks checksum")?;
        // Match a top-level `- conda:` package record of a Pixi lock version 7,
        // not an indented environment reference or a substring of another
        // dependency's pin; the version line itself is not read (#119).
        let marker = format!("\n- conda: {url}\n");
        let record = lock_text
            .split_once(&marker)
            .map(|(_, tail)| tail.split("\n- conda:").next().unwrap_or(""));
        if !record.is_some_and(|r| r.lines().any(|line| line == format!("  sha256: {sha}"))) {
            return Err(format!(
                "runtime lock does not contain installed package {}",
                path.display()
            )
            .into());
        }
    }
    let installed = tree(&selected.runtime_prefix.join("conda-meta"))?;
    let rclpy_relative = Path::new("lib/python3.12/site-packages/rclpy");
    let mut runtime_artifacts: BTreeMap<String, String> =
        tree(&selected.runtime_prefix.join(rclpy_relative))?
            .into_iter()
            .map(|(path, hash)| (rclpy_relative.join(path).to_string_lossy().into(), hash))
            .collect();
    for path in ["bin/python", "lib/librmw_fastrtps_cpp.dylib"] {
        runtime_artifacts.insert(path.into(), digest(&selected.runtime_prefix.join(path))?);
    }
    let overlays = selected
        .overlays
        .iter()
        .map(|p| Ok(serde_json::json!({"prefix":p,"files":tree(p)?})))
        .collect::<Result<Vec<_>>>()?;
    let effective = serde_json::json!({
        "runtime_prefix":selected.runtime_prefix, "runtime_lock_sha256":lock,
        "installed_packages":installed, "runtime_artifacts":runtime_artifacts, "overlays":overlays, "domain":selected.domain,
        "discovery":selected.discovery
    });
    let context_id = format!(
        "ros-{:x}",
        Sha256::digest(serde_json::to_vec(&canonical_json(&effective))?)
    );
    let identity = Identity {
        context_id,
        context_generation: selected.context_generation,
        run: selected.run.clone(),
    };
    let prefixes: Vec<_> = selected
        .overlays
        .iter()
        .chain(std::iter::once(&selected.runtime_prefix))
        .collect();
    let joined = |suffix: &str| -> Result<String> {
        Ok(
            std::env::join_paths(prefixes.iter().map(|p| p.join(suffix)))?
                .into_string()
                .map_err(|_| "non-UTF8 prefix")?,
        )
    };
    let environment = BTreeMap::from([
        (
            "PATH".into(),
            format!(
                "{}:/usr/bin:/bin",
                selected.runtime_prefix.join("bin").display()
            ),
        ),
        ("AMENT_PREFIX_PATH".into(), joined("")?),
        ("DYLD_LIBRARY_PATH".into(), joined("lib")?),
        ("ROS_DISTRO".into(), "jazzy".into()),
        ("ROS_VERSION".into(), "2".into()),
        ("ROS_DOMAIN_ID".into(), selected.domain.to_string()),
        ("RMW_IMPLEMENTATION".into(), "rmw_fastrtps_cpp".into()),
        (
            "ROS_AUTOMATIC_DISCOVERY_RANGE".into(),
            selected.discovery.range.clone(),
        ),
        (
            "ROS_STATIC_PEERS".into(),
            selected.discovery.static_peers.join(";"),
        ),
        ("SKIP_DEFAULT_XML".into(), "1".into()),
        ("PYTHONUNBUFFERED".into(), "1".into()),
        ("RCUTILS_LOGGING_USE_STDOUT".into(), "0".into()),
        ("RCUTILS_LOGGING_BUFFERED_STREAM".into(), "0".into()),
    ]);
    Ok(ResolvedContext {
        selection: selected,
        identity,
        effective,
        environment,
        runtime_lock_sha256: lock,
    })
}

/// Persist the effective non-secret inputs and launch one fresh isolated process.
pub fn observe(source: &Path, directory: &Path) -> Result<()> {
    observe_with_repository(source, directory, None)
}
pub fn observe_with_repository(
    source: &Path,
    directory: &Path,
    repository: Option<&Path>,
) -> Result<()> {
    let assets = crate::assets::RuntimeAssets::resolve(repository)?;
    let worker = assets.file("workers/ros_observer.py")?;
    let resolved = resolve(Selection::read(source)?)?;
    let ResolvedContext {
        selection: selected,
        identity,
        effective,
        mut environment,
        runtime_lock_sha256: lock,
    } = resolved;
    let python = selected.runtime_prefix.join("bin/python");
    // The outer directory owns immutable context provenance; supervisor creates its own child.
    fs::create_dir(directory)?;
    let directory = fs::canonicalize(directory)?;
    environment.insert(
        "ROS_LOG_DIR".into(),
        directory.join("ros-logs").to_string_lossy().into(),
    );
    let context_path = directory.join("context.json");
    serde_json::to_writer_pretty(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&context_path)?,
        &serde_json::json!({"identity":identity,"selection":selected,"effective":effective}),
    )?;
    let spec = LaunchSpec {
        identity,
        role: "ros_observer".into(),
        // The workbench sends these to the observer, so a worker that lacks
        // one fails the handshake with the existing diagnostic (#79, #81).
        required_operations: [
            "graph",
            "sample",
            "release",
            "list_parameters",
            "get_parameters",
            "set_parameters",
            "set_parameters_atomically",
            "get_lifecycle_state",
            "get_available_transitions",
            "change_lifecycle_state",
        ]
        .map(String::from)
        .into(),
        executable: python,
        args: vec![
            "-I".into(),
            "-B".into(),
            worker.to_string_lossy().into(),
            context_path.to_string_lossy().into(),
        ],
        secret_argument_indices: Default::default(),
        cwd: selected.cwd,
        environment,
        runtime_lock_sha256: lock,
        closure: NativeClosure::Ros,
        launch: None,
    };
    let launch = directory.join("selected-launch.json");
    serde_json::to_writer_pretty(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&launch)?,
        &crate::diagnostics::public_launch(&spec),
    )?;
    crate::supervision::supervise_launch(spec, &directory.join("supervisor"))
}
