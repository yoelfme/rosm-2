//! The binary this crate builds is `rosm2-app` (#95). Cargo only defines
//! `CARGO_BIN_EXE_rosm2-app` when a bin of that name exists, so this test
//! fails to compile if the binary is renamed.
#[cfg(target_os = "macos")]
#[test]
fn the_window_binary_is_rosm2_app_and_prints_its_usage() {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_rosm2-app"));
    assert_eq!(exe.file_name().unwrap(), "rosm2-app");
    let output = std::process::Command::new(exe)
        .arg("--help")
        .output()
        .expect("run rosm2-app --help");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.trim_end(), rosm_workbench::state::usage());
}

/// The startup file `rosm2 open` writes under the temporary directory is
/// read once and removed by the window, by its name prefix; a file of any
/// other name is read and kept (#94).
#[test]
fn a_startup_file_named_by_the_open_prefix_is_removed_once_read() {
    use rosm_workbench::backend::{STARTUP_FILE_PREFIX, read_startup};
    let root = std::env::temp_dir().join(format!(
        "rosm-startup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let text = r#"{"workspace":"/w","selection":"/s.json"}"#;
    let temporary = root.join(format!("{STARTUP_FILE_PREFIX}1-2.json"));
    std::fs::write(&temporary, text).unwrap();
    let startup = read_startup(&temporary).unwrap();
    assert_eq!(
        startup.workspace.as_deref(),
        Some(std::path::Path::new("/w"))
    );
    assert_eq!(
        startup.selection.as_deref(),
        Some(std::path::Path::new("/s.json"))
    );
    assert!(!temporary.exists(), "the open file is removed once read");

    let kept = root.join("startup.json");
    std::fs::write(&kept, text).unwrap();
    let startup = read_startup(&kept).unwrap();
    assert_eq!(
        startup.workspace.as_deref(),
        Some(std::path::Path::new("/w"))
    );
    assert!(kept.exists(), "a file of another name stays");

    let missing = read_startup(&root.join("absent.json")).unwrap_err();
    assert!(missing.contains("No such file"), "{missing}");
    std::fs::write(&kept, "{\"unknown\":1}").unwrap();
    assert!(read_startup(&kept).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}
