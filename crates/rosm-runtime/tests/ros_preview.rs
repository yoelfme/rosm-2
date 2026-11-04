//! The observer's preview durability against the real Jazzy prefix (#138).
//! It starts fixture publishers that published before the request, runs the
//! real worker through the supervisor, and retains evidence under the target
//! directory: transient local everywhere gives the kept message at once,
//! volatile gives nothing, and mixed publishers fall back to volatile.
#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX (and ROSM_NATIVE_LOCK for a workspace environment)"]
fn native_preview_durability_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let output = root.join("target/ros-preview-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut check = std::process::Command::new("python3");
    check.arg(root.join("scripts/check-preview-durability.py"));
    // A workspace environment such as the examples' has its own lock.
    if let Ok(lock) = std::env::var("ROSM_NATIVE_LOCK") {
        check.arg("--lock").arg(lock);
    }
    let status = check
        .args([
            "--binary",
            env!("CARGO_BIN_EXE_rosm-supervisor"),
            "--prefix",
            &prefix,
        ])
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native evidence retained at {}",
        output.display()
    );
}

/// The drawn topics' rates against the real Jazzy prefix (#170, #104): a
/// LaserScan with infinite ranges, drawn and selected among 15 drawn topics,
/// keeps the observer running, which keeps 12 rate subscriptions and reports
/// a rate for it and for a 640x480 Image (#299). Evidence is retained under
/// the target directory.
#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX (and ROSM_NATIVE_LOCK for a workspace environment)"]
fn native_drawn_rates_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let output = root.join("target/ros-rates-evidence").join(format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut check = std::process::Command::new("python3");
    check.arg(root.join("scripts/check-drawn-rates.py"));
    if let Ok(lock) = std::env::var("ROSM_NATIVE_LOCK") {
        check.arg("--lock").arg(lock);
    }
    let status = check
        .args([
            "--binary",
            env!("CARGO_BIN_EXE_rosm-supervisor"),
            "--prefix",
            &prefix,
        ])
        .arg("--output")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "native evidence retained at {}",
        output.display()
    );
}
