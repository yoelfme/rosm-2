//! Context identity must survive independently built consumers and JSON feature unification.
use rosm_runtime::context::{Discovery, Selection, resolve};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
#[test]
fn resolved_identity_uses_canonical_object_order_across_consumers() {
    let root = std::env::temp_dir().join(format!(
        "rosm-identity-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    // Inert metadata fixture: resolve reads bytes, and this test never launches ROS.
    for path in ["bin", "conda-meta", "lib/python3.12/site-packages/rclpy"] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    fs::write(root.join("bin/python"), b"inert fixture, never executed").unwrap();
    fs::write(
        root.join("lib/librmw_fastrtps_cpp.dylib"),
        b"inert fixture, never loaded",
    )
    .unwrap();
    fs::write(root.join("lock"), b"version: 6\n").unwrap();
    let resolved = resolve(Selection {
        runtime_prefix: root.clone(),
        runtime_lock: root.join("lock"),
        overlays: vec![],
        domain: 98,
        discovery: Discovery {
            range: "LOCALHOST".into(),
            static_peers: vec![],
        },
        cwd: root.clone(),
        context_generation: 1,
        run: None,
    })
    .unwrap();
    // Independent standard-library serializer, including recursively nested objects.
    let mut reference=Command::new("/usr/bin/python3").args(["-c","import json,sys;sys.stdout.write(json.dumps(json.load(sys.stdin),sort_keys=True,separators=(',',':'),ensure_ascii=False))"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    reference
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&resolved.effective).unwrap())
        .unwrap();
    let output = reference.wait_with_output().unwrap();
    assert!(output.status.success());
    let expected = format!("ros-{:x}", Sha256::digest(&output.stdout));
    assert_eq!(
        resolved.identity.context_id, expected,
        "JSON map insertion order leaked into public context identity"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A worked example's `runtime.json` names its environment relative to the
/// file (#188): the reader resolves `runtime_prefix`, `runtime_lock` and
/// `cwd` and every overlay against the file's folder, leaves absolute paths
/// alone, and both spellings of one environment have one identity.
#[test]
fn relative_selection_paths_resolve_against_the_file_and_share_the_absolute_identity() {
    let root = std::env::temp_dir().join(format!(
        "rosm-relative-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for path in [
        "prefix/bin",
        "prefix/conda-meta",
        "prefix/lib/python3.12/site-packages/rclpy",
        "overlay",
    ] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    fs::write(
        root.join("prefix/bin/python"),
        b"inert fixture, never executed",
    )
    .unwrap();
    fs::write(
        root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
        b"inert fixture, never loaded",
    )
    .unwrap();
    fs::write(root.join("pixi.lock"), b"version: 6\n").unwrap();
    let selection = |prefix: &str, lock: &str, cwd: &str, overlay: &str| {
        serde_json::json!({
            "runtime_prefix": prefix, "runtime_lock": lock, "overlays": [overlay], "domain": 98,
            "discovery": {"range": "LOCALHOST", "static_peers": []},
            "cwd": cwd, "context_generation": 1, "run": null
        })
        .to_string()
    };
    let relative = root.join("relative/runtime.json");
    fs::create_dir(root.join("relative")).unwrap();
    fs::write(
        &relative,
        selection("../prefix", "../pixi.lock", "..", "../overlay"),
    )
    .unwrap();
    let absolute = root.join("absolute.json");
    let root_text = root.to_str().unwrap();
    fs::write(
        &absolute,
        selection(
            &format!("{root_text}/prefix"),
            &format!("{root_text}/pixi.lock"),
            root_text,
            &format!("{root_text}/overlay"),
        ),
    )
    .unwrap();
    let read_relative = Selection::read(&relative).unwrap();
    assert_eq!(
        read_relative.runtime_prefix,
        root.join("relative/../prefix")
    );
    assert_eq!(
        read_relative.runtime_lock,
        root.join("relative/../pixi.lock")
    );
    assert_eq!(read_relative.cwd, root.join("relative/.."));
    assert_eq!(read_relative.overlays, [root.join("relative/../overlay")]);
    let read_absolute = Selection::read(&absolute).unwrap();
    assert_eq!(read_absolute.runtime_prefix, root.join("prefix"));
    assert_eq!(read_absolute.runtime_lock, root.join("pixi.lock"));
    assert_eq!(read_absolute.cwd, root);
    assert_eq!(read_absolute.overlays, [root.join("overlay")]);
    assert_eq!(
        resolve(read_relative).unwrap().identity.context_id,
        resolve(read_absolute).unwrap().identity.context_id,
        "the relative and the absolute spelling of one environment differ in identity"
    );
    fs::remove_dir_all(root).unwrap();
}
