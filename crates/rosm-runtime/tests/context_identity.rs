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
