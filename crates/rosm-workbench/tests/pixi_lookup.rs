//! The pixi lookup for an install (#121): the login shell's `PATH`, and the
//! first `pixi` file on it.
use rosm_workbench::console::{
    LOGIN_SHELL_TIMEOUT, PIXI_NOT_FOUND, find_on_path, login_path, login_path_within,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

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

#[test]
fn a_profile_that_blocks_is_killed_at_the_deadline_and_gives_none() {
    assert_eq!(LOGIN_SHELL_TIMEOUT, Duration::from_secs(5));
    let root = std::env::temp_dir().join(format!("rosm-login-timeout-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let shell = root.join("shell");
    fs::write(&shell, "#!/bin/sh\nsleep 30\n").unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    let started = Instant::now();
    let path = login_path_within(
        [("SHELL".to_string(), shell.display().to_string())].into_iter(),
        Duration::from_millis(300),
    );
    assert_eq!(path, None);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    fs::remove_dir_all(root).unwrap();
}
