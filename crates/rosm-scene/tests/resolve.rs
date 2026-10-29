//! The mesh URI resolver of the scene worker (#183) is one header of plain
//! C++17 with no renderer or simulator library, so its check compiles and
//! runs here without a GPU: `model://`, relative, `file://` and absolute
//! URIs against the server's resource path list, and a missing file.
use std::{
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn the_resolver_searches_the_server_s_resource_path_list_for_model_uris_and_names_nothing_for_a_missing_file()
 {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let scene = root.join("workers/scene");
    let binary = std::env::temp_dir().join(format!(
        "rosm-resolve-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let compiled = Command::new("c++")
        .args(["-std=c++17", "-Wall", "-Wextra", "-Werror", "-o"])
        .arg(&binary)
        .arg(scene.join("resolve_test.cc"))
        .status()
        .expect("a C++ compiler, as the workspace's native crates already need");
    assert!(compiled.success(), "resolve_test.cc does not compile");
    let run = Command::new(&binary)
        .arg(scene.join("fixtures"))
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&binary);
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}
