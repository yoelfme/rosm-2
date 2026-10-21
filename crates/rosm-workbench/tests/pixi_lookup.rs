//! The pixi lookup for an install (#121): the login shell's `PATH`, and the
//! first `pixi` file on it.
use rosm_workbench::console::{PIXI_NOT_FOUND, find_on_path, login_path};
use std::fs;

#[test]
fn the_login_shell_prints_its_path_and_an_absent_shell_gives_none() {
    let path = login_path([("SHELL".to_string(), "/bin/sh".to_string())].into_iter()).unwrap();
    assert!(path.contains("/bin"), "{path}");
    assert!(
        login_path([("SHELL".to_string(), "/nonexistent/shell".to_string())].into_iter()).is_none()
    );
}

#[test]
fn the_first_pixi_file_on_the_path_is_found_and_folders_are_skipped() {
    let root = std::env::temp_dir().join(format!("rosm-pixi-lookup-{}", std::process::id()));
    fs::create_dir_all(root.join("first/pixi")).unwrap();
    fs::create_dir_all(root.join("second")).unwrap();
    fs::write(root.join("second/pixi"), "").unwrap();
    let path = format!(
        "{}::{}:{}",
        root.join("first").display(),
        root.join("second").display(),
        root.join("third").display()
    );
    assert_eq!(find_on_path(&path, "pixi"), Some(root.join("second/pixi")));
    assert_eq!(find_on_path(&path, "conda"), None);
    assert_eq!(PIXI_NOT_FOUND, "pixi not found on the path");
    fs::remove_dir_all(root).unwrap();
}
