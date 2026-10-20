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
