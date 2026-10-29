//! The scene worker resolves `model://` meshes through the resource path list
//! the coordinator resolved for the simulation (#183): the session hands the
//! list to the worker as `GZ_SIM_RESOURCE_PATH`, the server's own variable.
use rosm_runtime::protocol::{Identity, RunIdentity};
use rosm_scene::{SceneConfig, SceneSession};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn the_launch_spec_hands_the_resource_path_list_to_the_worker_in_the_server_s_variable() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let evidence = std::env::temp_dir().join(format!(
        "rosm-scene-env-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let config = SceneConfig {
        supervisor: "/usr/bin/true".into(),
        harmonic_prefix: "/opt/harmonic".into(),
        native: "/opt/scene-native".into(),
        repository: root,
        evidence: evidence.clone(),
        identity: Identity {
            context_id: "ctx".into(),
            context_generation: 1,
            run: Some(RunIdentity {
                id: "lab".into(),
                generation: 1,
            }),
        },
        partition: "rosm-reset-1-2".into(),
        world: "obstacles".into(),
        width: 8,
        height: 8,
        resource_paths: vec![
            "/opt/harmonic/share/gz/gz-sim8/worlds".into(),
            "/ws/models".into(),
        ],
    };
    // A supervisor that exits at once never reports Ready; the spec is on disk before that.
    assert!(SceneSession::start(config).is_err());
    let spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(evidence.join("launch.json")).unwrap()).unwrap();
    assert_eq!(
        spec["environment"]["GZ_SIM_RESOURCE_PATH"],
        "/opt/harmonic/share/gz/gz-sim8/worlds:/ws/models"
    );
    // A configuration without the field, as the check scripts write, still parses.
    let legacy: SceneConfig = serde_json::from_value(serde_json::json!({
        "supervisor":"/s","harmonic_prefix":"/h","native":"/n","repository":"/r","evidence":"/e",
        "identity":{"context_id":"c","context_generation":1,"run":{"id":"r","generation":1}},
        "partition":"p","world":"w","width":1,"height":1
    }))
    .unwrap();
    assert!(legacy.resource_paths.is_empty());
}
