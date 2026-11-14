//! Static declared-world metadata. Reading an SDF never executes its plugins.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InitialPose {
    pub name: String,
    pub position: [f64; 3],
    /// Quaternion x, y, z, w in the world frame.
    pub orientation: [f64; 4],
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub position: [f64; 3],
    /// Quaternion x, y, z, w in the world frame.
    pub orientation: [f64; 4],
}
/// A model the coordinator spawns after the world is observed (#200, spec
/// #182): `source` is an absolute SDF path or a `model://` URI.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    pub source: String,
    pub pose: Pose,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldDescription {
    pub world: String,
    pub world_path: PathBuf,
    pub world_sha256: String,
    pub initial_state: Vec<InitialPose>,
    /// Spawned after observe, not part of the worker's `initial_state` check.
    #[serde(default)]
    pub models: Vec<Model>,
}
/// Gazebo reads SDF with tinyxml2, which ends a comment at the first `-->`
/// and accepts `--` inside it; strict XML refuses that (#337). This turns the
/// hyphens of each closed comment into spaces, so error positions stay the
/// same. A comment that never closes stays, and the parser refuses it.
// shortcut: `<!--` inside CDATA starts a comment here; skip CDATA when a world carries one.
pub fn gazebo_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        let (head, tail) = rest.split_at(start + 4);
        out.push_str(head);
        rest = tail;
        let Some(end) = tail.find("-->") else {
            break;
        };
        out.extend(tail[..end].chars().map(|c| if c == '-' { ' ' } else { c }));
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}
/// Assert explicit poses for worlds whose SDFormat frames cannot be inferred statically.
/// Otherwise derive direct model poses in the world frame, without resolving includes.
/// Declared `models` need the world to load the UserCommands system, which
/// serves `/world/<name>/create` (#198).
pub fn describe(
    path: &Path,
    expected_name: Option<&str>,
    assertions: Option<Vec<InitialPose>>,
    models: Vec<Model>,
) -> Result<WorldDescription> {
    if !path.is_absolute() {
        return Err("world path must be absolute".into());
    }
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let xml = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let xml = gazebo_comments(xml);
    let document = roxmltree::Document::parse(&xml).map_err(|e| format!("invalid SDF: {e}"))?;
    let root = document.root_element();
    if !root.has_tag_name("sdf") {
        return Err("selected world must be an SDF document".into());
    }
    let worlds: Vec<_> = root
        .children()
        .filter(|n| n.has_tag_name("world"))
        .collect();
    if worlds.len() != 1 {
        return Err("select an SDF containing exactly one world".into());
    }
    let world = worlds[0];
    let name = world.attribute("name").ok_or("SDF world lacks a name")?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err("world name must contain only ASCII letters, digits and underscores".into());
    }
    if expected_name.is_some_and(|expected| expected != name) {
        return Err("declared world_name does not match selected SDF world".into());
    }
    if !models.is_empty()
        && !world.children().any(|n| {
            n.has_tag_name("plugin")
                && n.attribute("name") == Some("gz::sim::systems::UserCommands")
        })
    {
        return Err(format!(
            "world {name} does not load the UserCommands system, which spawn needs"
        ));
    }
    let declared: Vec<_> = world
        .children()
        .filter(|n| n.has_tag_name("model"))
        .collect();
    let initial_state = if let Some(assertions) = assertions {
        assertions
    } else {
        if world.children().any(|n| n.has_tag_name("include")) {
            return Err(
                "world includes require explicit initial_state world-frame assertions".into(),
            );
        }
        let mut poses = Vec::new();
        for model in &declared {
            let name = model
                .attribute("name")
                .ok_or("model lacks name")?
                .to_owned();
            let pose = model.children().find(|n| n.has_tag_name("pose"));
            if pose.is_some_and(|p| {
                p.attribute("relative_to")
                    .is_some_and(|r| !r.is_empty() && r != "world")
                    || p.attribute("rotation_format")
                        .is_some_and(|f| f != "euler_rpy")
                    || p.attribute("degrees").is_some_and(|d| d != "false")
            }) {
                return Err(format!(
                    "model {name} requires explicit world-frame initial_state assertion"
                ));
            }
            let values = pose
                .and_then(|n| n.text())
                .unwrap_or("0 0 0 0 0 0")
                .split_whitespace()
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            if values.len() != 6 || values.iter().any(|v| !v.is_finite()) {
                return Err(format!("model {name} pose must contain six finite values"));
            }
            let (sr, cr) = (values[3] / 2.0).sin_cos();
            let (sp, cp) = (values[4] / 2.0).sin_cos();
            let (sy, cy) = (values[5] / 2.0).sin_cos();
            poses.push(InitialPose {
                name,
                position: [values[0], values[1], values[2]],
                orientation: [
                    sr * cp * cy - cr * sp * sy,
                    cr * sp * cy + sr * cp * sy,
                    cr * cp * sy - sr * sp * cy,
                    cr * cp * cy + sr * sp * sy,
                ],
            });
        }
        poses
    };
    let mut names = std::collections::BTreeSet::new();
    for pose in &initial_state {
        if pose.name.is_empty()
            || !names.insert(&pose.name)
            || pose
                .position
                .iter()
                .chain(&pose.orientation)
                .any(|v| !v.is_finite())
            || (pose.orientation.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() > 1e-6
        {
            return Err(
                "initial_state needs unique named finite positions and normalized quaternions"
                    .into(),
            );
        }
    }
    for model in declared {
        if !names.contains(
            &model
                .attribute("name")
                .ok_or("model lacks name")?
                .to_owned(),
        ) {
            return Err(
                "initial_state must include each explicitly declared top-level model".into(),
            );
        }
    }
    Ok(WorldDescription {
        world: name.into(),
        world_path: path,
        world_sha256: format!("{:x}", Sha256::digest(bytes)),
        initial_state,
        models,
    })
}
