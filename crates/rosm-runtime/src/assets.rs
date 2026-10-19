//! Runtime worker assets selected independently of the checkout used to compile Rust.
use std::{
    env, fs, io,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct RuntimeAssets {
    root: PathBuf,
}
impl RuntimeAssets {
    /// Explicit selection wins over the environment and never falls back on error.
    /// Otherwise search only the executable's ancestors and bundle Resources.
    pub fn resolve(repository: Option<&Path>) -> io::Result<Self> {
        let environment = env::var_os("ROSM_REPOSITORY");
        let explicit = repository.or_else(|| environment.as_deref().map(Path::new));
        if let Some(root) = explicit {
            return Self::explicit(root);
        }
        Self::from_executable(&env::current_exe()?)
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn file(&self, relative: impl AsRef<Path>) -> io::Result<PathBuf> {
        let relative = relative.as_ref();
        if relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::other(
                "asset path must be relative to the selected asset root",
            ));
        }
        let path = fs::canonicalize(self.root.join(relative)).map_err(|error| {
            io::Error::other(format!(
                "selected asset {}: {error}",
                self.root.join(relative).display()
            ))
        })?;
        if !path.starts_with(&self.root) || !path.is_file() {
            return Err(io::Error::other(format!(
                "selected asset is not a file inside {}: {}",
                self.root.display(),
                relative.display()
            )));
        }
        Ok(path)
    }
    fn explicit(root: &Path) -> io::Result<Self> {
        if !root.is_absolute() {
            return Err(io::Error::other(
                "explicit asset repository must be absolute",
            ));
        }
        let root = fs::canonicalize(root).map_err(|error| {
            io::Error::other(format!(
                "selected asset repository {}: {error}",
                root.display()
            ))
        })?;
        if !Self::has_layout(&root) {
            return Err(io::Error::other(format!(
                "selected asset repository {} must contain workers, scripts and runtime-inputs directories",
                root.display()
            )));
        }
        Ok(Self { root })
    }
    fn has_layout(root: &Path) -> bool {
        ["workers", "scripts", "runtime-inputs"]
            .iter()
            .all(|name| root.join(name).is_dir())
    }
    fn from_executable(executable: &Path) -> io::Result<Self> {
        for ancestor in executable.parent().into_iter().flat_map(Path::ancestors) {
            for root in [ancestor.to_path_buf(), ancestor.join("Resources")] {
                if Self::has_layout(&root) {
                    return Self::explicit(&root);
                }
            }
        }
        Err(io::Error::other(
            "runtime assets unavailable beside the executable; select an absolute repository with ROSM_REPOSITORY or startup.repository",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layout(name: &str) -> PathBuf {
        let root = env::temp_dir().join(format!(
            "rosm-assets-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for path in ["workers", "scripts", "runtime-inputs"] {
            fs::create_dir_all(root.join(path)).unwrap();
        }
        fs::write(root.join("workers/canary.py"), "# selected asset").unwrap();
        fs::canonicalize(root).unwrap()
    }
    #[test]
    fn selected_root_is_absolute_validated_and_asset_paths_stay_inside_it() {
        let root = layout("explicit");
        let selected = RuntimeAssets::resolve(Some(&root)).unwrap();
        assert_eq!(
            selected.file("workers/canary.py").unwrap(),
            root.join("workers/canary.py")
        );
        assert!(RuntimeAssets::resolve(Some(Path::new("relative"))).is_err());
        assert!(RuntimeAssets::resolve(Some(&root.join("missing"))).is_err());
        assert!(selected.file("../workers/canary.py").is_err());
        assert!(selected.file("workers/missing.py").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn moved_checkout_and_bundle_resources_discover_only_executable_relative_assets() {
        let moved = layout("moved");
        assert_eq!(
            RuntimeAssets::from_executable(&moved.join("target/debug/rosm-supervisor"))
                .unwrap()
                .root(),
            moved
        );
        let bundle = layout("bundle");
        let resources = bundle.join("Example.app/Contents/Resources");
        fs::create_dir_all(&resources).unwrap();
        for name in ["workers", "scripts", "runtime-inputs"] {
            fs::rename(bundle.join(name), resources.join(name)).unwrap();
        }
        assert_eq!(
            RuntimeAssets::from_executable(
                &bundle.join("Example.app/Contents/MacOS/rosm-supervisor")
            )
            .unwrap()
            .root(),
            resources
        );
        assert!(
            RuntimeAssets::from_executable(Path::new("/no-such-application/bin/rosm-supervisor"))
                .is_err()
        );
        fs::remove_dir_all(moved).unwrap();
        fs::remove_dir_all(bundle).unwrap();
    }
}
