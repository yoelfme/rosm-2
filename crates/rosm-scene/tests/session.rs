//! The session against a fake supervisor speaking the framed protocol: no
//! Harmonic environment, the Rust lease and replay rules only (audit 16).
use rosm_runtime::protocol::{Identity, RunIdentity};
use rosm_scene::{SceneConfig, SceneSession};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::Mutex};

/// A supervisor whose `frame` answers depend on a word in the evidence path:
/// `rejected` gives a descriptor of a stale size generation, `replay` gives
/// sequence 1 every time. Every `scene` answer is preceded by a completion
/// for a request the session never sent. Requests are logged beside the
/// launch specification.
const FAKE: &str = r#"#!/usr/bin/python3
import sys,json,pathlib
launch=pathlib.Path(sys.argv[2]);spec=json.loads(launch.read_text());identity=spec['identity']
pathlib.Path(sys.argv[3]).mkdir()
stamp={'identity':identity,'origin':'scene','observed_ns':1,'simulation_ns':None}
def emit(event): sys.stdout.write(json.dumps({'stamp':stamp,'event':event})+'\n');sys.stdout.flush()
emit({'type':'ready','hello':{'major':1,'minor':0,'role':'scene','identity':identity,'operations':['frame','release','camera','scene'],'dependencies':{}}})
frame={'version':1,'slot':0,'lease':1,'sequence':1,'run_generation':1,'size_generation':2 if 'rejected' in str(launch) else 1,
       'width':2,'height':2,'stride':8,'length':16,'format':'BGRA8','color_space':'sRGB','alpha':'opaque','capture_ns':100,'dropped':0}
with (launch.parent/'requests.jsonl').open('a') as log:
    for line in sys.stdin:
        request=json.loads(line)
        if request['type']=='stop': break
        log.write(line);log.flush()
        if request['operation']=='scene':
            emit({'type':'completed','request_id':'999','outcome':'success','detail':{'world':'stale'}})
        detail={'scene':{'world':'fixture'},'frame':{'frame':frame},'release':{}}[request['operation']]
        emit({'type':'completed','request_id':request['request_id'],'outcome':'success','detail':detail})
"#;

fn session(case: &str) -> (SceneSession, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "rosm-scene-{case}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let supervisor = root.join("supervisor");
    fs::write(&supervisor, FAKE).unwrap();
    fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
    let evidence = root.join(case);
    // The shared ring is named by the microsecond: one start at a time.
    static START: Mutex<()> = Mutex::new(());
    let serial = START.lock().unwrap();
    let session = SceneSession::start(SceneConfig {
        supervisor,
        harmonic_prefix: root.join("prefix"),
        native: root.join("native"),
        repository: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap(),
        evidence: evidence.clone(),
        identity: Identity {
            context_id: "fixture".into(),
            context_generation: 1,
            run: Some(RunIdentity {
                id: "run".into(),
                generation: 1,
            }),
        },
        partition: "fixture".into(),
        world: "fixture".into(),
        width: 2,
        height: 2,
        resource_paths: vec![],
    })
    .unwrap();
    drop(serial);
    (session, evidence)
}

fn requests(evidence: &std::path::Path) -> Vec<serde_json::Value> {
    fs::read_to_string(evidence.join("requests.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn a_completion_for_an_unsent_request_id_is_ignored() {
    let (mut session, _) = session("stale");
    assert_eq!(
        session.scene().unwrap(),
        serde_json::json!({"world":"fixture"})
    );
}

#[test]
fn a_rejected_descriptor_is_still_released_and_ends_the_session() {
    let (mut session, evidence) = session("rejected");
    assert!(session.frame().is_err());
    let sent = requests(&evidence);
    let release = sent.last().unwrap();
    assert_eq!(release["operation"], "release");
    assert_eq!(
        release["arguments"],
        serde_json::json!({"slot":0,"lease":1})
    );
    assert!(
        session.scene().is_err(),
        "a rejected frame ends the session"
    );
    assert_eq!(requests(&evidence).len(), sent.len(), "nothing sent after");
}

#[test]
fn a_replayed_sequence_ends_the_session() {
    let (mut session, _) = session("replay");
    assert_eq!(session.frame().unwrap().unwrap().descriptor.sequence, 1);
    assert!(session.frame().is_err());
    assert!(session.scene().is_err());
}

/// The worker against a fake native adapter: hello, one forwarded request,
/// a refused operation and stop; the cases live in the Python check.
#[test]
fn the_scene_worker_forwards_requests_and_refuses_an_unlisted_operation() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = std::process::Command::new("python3")
        .arg(root.join("scripts/test_scene_worker.py"))
        .status()
        .unwrap();
    assert!(status.success());
}
