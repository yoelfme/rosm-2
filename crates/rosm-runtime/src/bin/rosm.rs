//! Unsigned development assembly launcher. Owned-run supervision remains in
//! rosm-supervisor; this exec boundary qualifies relocation, not that lifecycle.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    qualification: String,
    app_version: String,
    app_index_sha256: String,
    ros_version: String,
    ros_index_sha256: String,
    runtime_lock_sha256: String,
    architecture: String,
    python_abi: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    sha256: Option<String>,
    symlink: Option<String>,
    mode: u32,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn relative(value: &str) -> Result<&Path> {
    let path = Path::new(value);
    if value.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("invalid relative artifact path: {value}").into());
    }
    Ok(path)
}

fn list_files(root: &Path, path: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if fs::symlink_metadata(&path)?.is_dir() {
            list_files(root, &path, files)?;
        } else {
            files.insert(path.strip_prefix(root)?.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

fn verify(root: &Path, index: &Path, expected: &str, excluded: &[&str]) -> Result<()> {
    let bytes = fs::read(index).map_err(|e| {
        format!(
            "selected artifact index is unavailable: {}: {e}; restore this exact payload",
            index.display()
        )
    })?;
    if digest(&bytes) != expected {
        return Err(format!(
            "artifact index digest mismatch: {}; restore this exact payload",
            index.display()
        )
        .into());
    }
    let entries: BTreeMap<String, Entry> = serde_json::from_slice(&bytes)?;
    let mut actual = BTreeSet::new();
    list_files(root, root, &mut actual)?;
    for path in excluded {
        actual.remove(*path);
    }
    if actual != entries.keys().cloned().collect() {
        return Err("artifact file set changed; restore the exact selected artifact".into());
    }
    for (name, entry) in entries {
        let path = root.join(relative(&name)?);
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.permissions().mode() & 0o777 != entry.mode {
            return Err(format!("artifact permissions changed: {name}").into());
        }
        match (&entry.symlink, &entry.sha256) {
            (Some(target), None) => {
                if !metadata.file_type().is_symlink()
                    || fs::read_link(&path)? != Path::new(target)
                    || !fs::canonicalize(&path)?.starts_with(root)
                {
                    return Err(format!("artifact symlink escaped or changed: {name}").into());
                }
            }
            (None, Some(expected)) if metadata.is_file() => {
                if digest(&fs::read(&path)?) != *expected {
                    return Err(format!(
                        "artifact digest mismatch: {name}; restore this exact payload"
                    )
                    .into());
                }
            }
            _ => return Err(format!("invalid artifact entry: {name}").into()),
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 9
        || args[1] != "--manifest"
        || args[3] != "--payload-root"
        || args[5] != "--state-dir"
        || args[7] != "exec"
    {
        return Err("development usage: rosm --manifest <release.json> --payload-root <runtimes> --state-dir <new-run-directory> exec <selected-payload-command> [args...]".into());
    }
    let manifest_bytes = fs::read(&args[2]).map_err(|e| format!("selected release manifest is unavailable: {e}; restore the selected development assembly or choose an existing manifest"))?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    if manifest.schema_version != 1
        || manifest.qualification != "unsigned-development-only"
        || manifest.python_abi != "3.12"
        || manifest.architecture != std::env::consts::ARCH
        || manifest.app_version.is_empty()
    {
        return Err(
            "unsupported development manifest schema, qualification, Python ABI or architecture"
                .into(),
        );
    }
    let app = fs::canonicalize(
        Path::new(&args[2])
            .parent()
            .ok_or("manifest has no parent")?
            .join(".."),
    )?;
    if fs::canonicalize(std::env::current_exe()?)? != app.join("MacOS/rosm") {
        return Err("selected app manifest does not belong to this executable".into());
    }
    verify(
        &app,
        &app.join("Resources/app-index.json"),
        &manifest.app_index_sha256,
        &["Resources/app-index.json", "Resources/release.json"],
    )?;
    let root = Path::new(&args[4]).join(relative(&manifest.ros_version)?);
    let root = fs::canonicalize(&root).map_err(|e| format!("selected ROS payload is unavailable: {}: {e}; install the exact manifest-selected ROS version {}", root.display(), manifest.ros_version))?;
    verify(
        &root,
        &root.join("rosm-artifact-index.json"),
        &manifest.ros_index_sha256,
        &["rosm-artifact-index.json"],
    )?;
    if digest(&fs::read(root.join("rosm-provenance/pixi.lock"))?) != manifest.runtime_lock_sha256 {
        return Err("selected runtime lock digest mismatch".into());
    }
    let command = relative(&args[8])?;
    if command.components().count() != 1 {
        return Err("exec selects a command name from the payload bin directory".into());
    }
    let executable = root.join("bin").join(command);
    if !executable.exists() {
        return Err(format!("command {} is missing from the selected ROS payload; select a payload that supplies it", args[8]).into());
    }
    let state = PathBuf::from(&args[6]);
    fs::create_dir(&state)
        .map_err(|e| format!("state directory must be new with an existing parent: {e}"))?;
    let state = fs::canonicalize(state)?;
    for directory in ["home", "logs"] {
        fs::create_dir(state.join(directory))?;
    }
    let environment = BTreeMap::from([
        ("HOME", state.join("home").to_string_lossy().into_owned()),
        (
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        ),
        ("AMENT_PREFIX_PATH", root.to_string_lossy().into_owned()),
        ("COLCON_PREFIX_PATH", root.to_string_lossy().into_owned()),
        ("ROS_DISTRO", "jazzy".into()),
        ("ROS_VERSION", "2".into()),
        ("ROS_PYTHON_VERSION", "3".into()),
        ("RMW_IMPLEMENTATION", "rmw_fastrtps_cpp".into()),
        ("ROS_DOMAIN_ID", "83".into()),
        ("ROS_AUTOMATIC_DISCOVERY_RANGE", "LOCALHOST".into()),
        ("SKIP_DEFAULT_XML", "1".into()),
        ("PYTHONDONTWRITEBYTECODE", "1".into()),
        (
            "ROS_LOG_DIR",
            state.join("logs").to_string_lossy().into_owned(),
        ),
        ("DYLD_PRINT_LIBRARIES", "1".into()),
        ("LC_ALL", "C.UTF-8".into()),
        ("ROSM_SELECTED_PREFIX", root.to_string_lossy().into_owned()),
    ]);
    let launch = serde_json::json!({"schema_version": 1, "scope": "unsigned-development-exec-relocation", "manifest_sha256": digest(&manifest_bytes), "app_version": manifest.app_version, "ros_version": manifest.ros_version, "executable": executable, "args": &args[9..], "cwd": state, "environment": environment});
    fs::write(
        state.join("selected-launch.json"),
        serde_json::to_vec_pretty(&launch)?,
    )?;
    let error = Command::new(&executable)
        .args(&args[9..])
        .env_clear()
        .envs(&environment)
        .current_dir(&state)
        .exec();
    Err(format!("selected payload command could not start: {}: {error}; restore the exact payload or inspect loader diagnostics", executable.display()).into())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
