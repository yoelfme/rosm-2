//! Run record size, deletion on confirmation and one-time compression (#80).
//! Each test builds a temporary workspace with records under the runs folder,
//! starts the controller, polls the snapshot and asserts on the snapshot and
//! on the file system. No test inspects the backend's bookkeeping.
use rosm_workbench::{
    backend::{Command, Controller, Startup},
    run_record::{
        self, BUILD_RECORD_IN_USE, DELETE_CONFIRM, DELETE_TITLE, LIVE_RUN_CANNOT_BE_DELETED,
        SIZE_UNKNOWN, delete_dialog, format_size,
    },
    state::WorkbenchState,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::BufWriter,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A workspace root with one package and an empty runs folder.
fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rosm-run-records-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/example")).unwrap();
    fs::write(
        root.join("src/example/package.xml"),
        "<package><name>example</name><version>0.1.0</version></package>",
    )
    .unwrap();
    fs::create_dir_all(root.join(".rosm/runs")).unwrap();
    fs::canonicalize(root).unwrap()
}

fn runs(root: &Path) -> PathBuf {
    root.join(".rosm/runs")
}

/// Write a historical record folder with its index record and return it.
fn record(root: &Path, id: &str, extra: Value) -> PathBuf {
    let folder = runs(root).join(id);
    fs::create_dir_all(&folder).unwrap();
    let mut value = json!({"id":id,"status":"stopped","historical":true,"evidence":folder});
    if let Some(extra) = extra.as_object() {
        for (key, item) in extra {
            value[key] = item.clone();
        }
    }
    fs::write(folder.join("workbench-run.json"), value.to_string()).unwrap();
    folder
}

fn wait_for(
    controller: &Controller,
    seconds: u64,
    predicate: impl Fn(&WorkbenchState) -> bool,
) -> WorkbenchState {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        let state = controller.snapshot();
        if predicate(&state) {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "diagnostic={:?} runs={:?}",
            state.diagnostic,
            state
                .runs
                .iter()
                .map(|run| {
                    (
                        run["id"].clone(),
                        run["size_bytes"].clone(),
                        run["compression"].clone(),
                    )
                })
                .collect::<Vec<_>>()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn run<'a>(state: &'a WorkbenchState, id: &str) -> &'a Value {
    state
        .runs
        .iter()
        .find(|run| run["id"] == id)
        .unwrap_or_else(|| panic!("no record {id} in {:?}", state.runs))
}

/// The sum of regular file sizes under a folder, without following links.
fn regular_bytes(folder: &Path) -> u64 {
    let mut total = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let metadata = fs::symlink_metadata(&path).unwrap();
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            total += regular_bytes(&path);
        } else {
            total += metadata.len();
        }
    }
    total
}

/// Every regular file under a folder with its size and modification time.
fn listing(folder: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let metadata = fs::symlink_metadata(&path).unwrap();
        if metadata.is_dir() {
            files.extend(listing(&path));
        } else {
            files.insert(path, (metadata.len(), metadata.modified().unwrap()));
        }
    }
    files
}

fn compression_state(state: &WorkbenchState, id: &str) -> Option<String> {
    state
        .runs
        .iter()
        .find(|run| run["id"] == id)
        .and_then(|run| run["compression"]["state"].as_str())
        .map(str::to_owned)
}

#[test]
fn the_size_is_the_sum_of_the_files_under_the_folder_and_ignores_link_targets() {
    let root = workspace("size");
    let outside = root.join("outside.bin");
    fs::write(&outside, vec![7u8; 100 * 1024]).unwrap();
    let folder = record(&root, "run-size-1", json!({}));
    fs::write(folder.join("notes.txt"), "twelve bytes").unwrap();
    fs::create_dir_all(folder.join("nested")).unwrap();
    fs::write(folder.join("nested/data.bin"), vec![1u8; 3000]).unwrap();
    symlink(&outside, folder.join("link.bin")).unwrap();
    let unreadable = record(&root, "run-size-2", json!({}));
    fs::create_dir_all(unreadable.join("closed")).unwrap();
    fs::write(unreadable.join("closed/data.bin"), vec![1u8; 10]).unwrap();
    fs::set_permissions(unreadable.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 5, |state| state.runs.len() == 2);
    let sized = run(&state, "run-size-1");
    let bytes = sized["size_bytes"].as_u64().expect("a size in bytes");
    assert_eq!(bytes, regular_bytes(&folder));
    assert!(bytes < 100 * 1024, "the link target was counted: {bytes}");
    assert!(
        run_record::run_row(sized).contains(&format_size(bytes)),
        "{}",
        run_record::run_row(sized)
    );
    let unknown = run(&state, "run-size-2");
    assert!(unknown["size_bytes"].is_null(), "{unknown}");
    assert!(run_record::run_row(unknown).ends_with(SIZE_UNKNOWN));
    assert_eq!(format_size(512), "512 bytes");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(3 * 1024 * 1024 + 1024 * 1024 / 5), "3.2 MB");
    assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GB");
    drop(controller);
    fs::set_permissions(unreadable.join("closed"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_confirmed_delete_removes_only_the_folder_and_clears_the_selection() {
    let root = workspace("delete");
    let shared = root.join("shared/bag-x");
    fs::create_dir_all(&shared).unwrap();
    fs::write(shared.join("bag-x_0.db3"), b"outside").unwrap();
    let folder = runs(&root).join("run-del-1");
    let inside = folder.join("coordinator/bag-g1");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("bag-g1_0.db3"), b"inside").unwrap();
    symlink(&shared, folder.join("linked-bag")).unwrap();
    symlink(root.join("outside.txt"), folder.join("linked-file")).unwrap();
    fs::write(root.join("outside.txt"), b"keep").unwrap();
    record(
        &root,
        "run-del-1",
        json!({"kind":"simulation","bags":{
            "last_observed":{"active":false,"bag":inside,"historical_bag":{"path":inside,"generation":1}},
            "previous":[{"bag":shared,"messages":3}]
        }}),
    );
    record(&root, "run-del-2", json!({}));
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 5, |state| state.runs.len() == 2);
    let dialog = delete_dialog(run(&state, "run-del-1"));
    assert_eq!(dialog.title, DELETE_TITLE);
    assert_eq!(dialog.buttons, ["Cancel", DELETE_CONFIRM]);
    assert!(dialog.body.contains("run-del-1"), "{}", dialog.body);
    assert!(
        dialog
            .body
            .contains("Bags inside this record are deleted: bag-g1"),
        "{}",
        dialog.body
    );
    assert!(
        dialog
            .body
            .contains("Bags referenced outside this record stay in place: bag-x"),
        "{}",
        dialog.body
    );
    let empty = delete_dialog(run(&state, "run-del-2"));
    assert!(
        empty
            .body
            .contains("Bags inside this record are deleted: none"),
        "{}",
        empty.body
    );
    assert!(
        empty
            .body
            .contains("Bags referenced outside this record stay in place: none"),
        "{}",
        empty.body
    );
    controller.send(Command::History("run-del-1".into()));
    let state = wait_for(&controller, 5, |state| {
        state.historical.as_deref() == Some("run-del-1")
    });
    assert!(state.can_delete_record("run-del-1"));
    assert!(!state.can_delete_record("run-del-2"));
    controller.send(Command::DeleteRecord("run-del-1".into()));
    let state = wait_for(&controller, 5, |state| {
        state.runs.len() == 1 && state.historical.is_none()
    });
    assert_eq!(state.runs[0]["id"], "run-del-2");
    assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    assert!(!folder.exists(), "the folder survived the delete");
    assert_eq!(fs::read(shared.join("bag-x_0.db3")).unwrap(), b"outside");
    assert_eq!(fs::read(root.join("outside.txt")).unwrap(), b"keep");
    for id in ["../shared", "run-del-2/coordinator", "..", ""] {
        controller.send(Command::DeleteRecord(id.into()));
        let refusal = format!("Run record {id:?} is not a folder directly inside");
        let state = wait_for(&controller, 5, |state| {
            state
                .delete_failure
                .as_ref()
                .is_some_and(|(failed, text)| failed == id && text.contains(&refusal))
        });
        assert_eq!(state.runs.len(), 1, "{id}");
        assert!(state.diagnostic.is_none(), "{:?}", state.diagnostic);
    }
    assert!(root.join("shared").is_dir());
    assert!(runs(&root).join("run-del-2").is_dir());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

/// The loader lists the newest `LISTED_RECORDS` and counts the rest, so the
/// view can say that older records exist on disk (audit 14).
#[test]
fn the_history_lists_the_newest_records_and_counts_the_older_ones() {
    use rosm_workbench::state::LISTED_RECORDS;
    let root = workspace("older");
    for index in 0..LISTED_RECORDS + 2 {
        record(
            &root,
            &format!("run-{index:04}"),
            json!({"started_at_unix_ns": index}),
        );
    }
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 10, |state| state.runs.len() == LISTED_RECORDS);
    assert_eq!(state.older_records, 2);
    assert_eq!(
        state.runs[0]["id"],
        format!("run-{:04}", LISTED_RECORDS + 1),
        "the newest record is listed first"
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

fn message_payload(index: u32) -> Vec<u8> {
    let text = format!("message {index}");
    let mut data = vec![0x00, 0x01, 0x00, 0x00];
    data.extend((text.len() as u32 + 1).to_le_bytes());
    data.extend(text.as_bytes());
    data.push(0);
    data
}

/// A small MCAP bag with uncompressed chunks, as a recorder without chunk
/// compression writes it. It carries one metadata record and one attachment
/// between the messages, so the rewrite must keep both.
fn write_plain_mcap(path: &Path, messages: u32) {
    write_mcap(path, messages, None)
}

/// The same bag with zstd chunks, as a recorder with chunk compression
/// writes it.
fn write_zstd_mcap(path: &Path, messages: u32) {
    write_mcap(path, messages, Some(mcap::Compression::Zstd))
}

fn write_mcap(path: &Path, messages: u32, compression: Option<mcap::Compression>) {
    let file = BufWriter::new(fs::File::create(path).unwrap());
    let mut writer = mcap::WriteOptions::new()
        .compression(compression)
        .profile("ros2")
        .create(file)
        .unwrap();
    let schema = writer
        .add_schema("std_msgs/msg/String", "ros2msg", b"string data")
        .unwrap();
    let channel = writer
        .add_channel(schema, "/chatter", "cdr", &BTreeMap::new())
        .unwrap();
    for index in 0..messages {
        if index == messages / 2 {
            writer
                .write_metadata(&mcap::records::Metadata {
                    name: "recorder".into(),
                    metadata: BTreeMap::from([("origin".to_string(), "fixture".to_string())]),
                })
                .unwrap();
            writer
                .attach(&mcap::Attachment {
                    log_time: 7,
                    create_time: 5,
                    name: "notes.txt".into(),
                    media_type: "text/plain".into(),
                    data: b"attached notes"[..].into(),
                })
                .unwrap();
        }
        writer
            .write_to_known_channel(
                &mcap::records::MessageHeader {
                    channel_id: channel,
                    sequence: index,
                    log_time: 1_000_000 * u64::from(index) + 1,
                    publish_time: 1_000_000 * u64::from(index),
                },
                &message_payload(index),
            )
            .unwrap();
    }
    writer.finish().unwrap();
}

type Extras = (
    Vec<(String, BTreeMap<String, String>)>,
    Vec<(String, String, Vec<u8>)>,
);
/// The metadata records and the attachments of a bag, in file order.
fn extras(path: &Path) -> Extras {
    let bytes = fs::read(path).unwrap();
    let mut metadata = Vec::new();
    let mut attachments = Vec::new();
    for record in mcap::read::LinearReader::new(&bytes).unwrap() {
        match record.unwrap() {
            mcap::records::Record::Metadata(m) => metadata.push((m.name, m.metadata)),
            mcap::records::Record::Attachment { header, data, .. } => {
                attachments.push((header.name, header.media_type, data.into_owned()))
            }
            _ => {}
        }
    }
    (metadata, attachments)
}

type MessageRow = (String, u32, u64, u64, Vec<u8>);
fn messages(path: &Path) -> Vec<MessageRow> {
    let bytes = fs::read(path).unwrap();
    mcap::MessageStream::new(&bytes)
        .unwrap()
        .map(|message| {
            let message = message.unwrap();
            (
                message.channel.topic.clone(),
                message.sequence,
                message.log_time,
                message.publish_time,
                message.data.into_owned(),
            )
        })
        .collect()
}

fn chunk_compressions(path: &Path) -> Vec<String> {
    let bytes = fs::read(path).unwrap();
    mcap::read::LinearReader::new(&bytes)
        .unwrap()
        .filter_map(|record| match record.unwrap() {
            mcap::records::Record::Chunk { header, .. } => Some(header.compression),
            _ => None,
        })
        .collect()
}

#[test]
fn a_record_is_compressed_once_with_standard_formats_when_it_becomes_historical() {
    let root = workspace("compress");
    let folder = record(&root, "run-zip-1", json!({"kind":"simulation"}));
    let log = "line one\nline two\n".repeat(200);
    fs::write(folder.join("stdout.log"), &log).unwrap();
    fs::create_dir_all(folder.join("supervisor")).unwrap();
    let journal = "{\"event\":\"tick\"}\n".repeat(100);
    fs::write(folder.join("supervisor/guardian.jsonl"), &journal).unwrap();
    fs::write(folder.join("exit.json"), "{\"returncode\":0}").unwrap();
    let mcap_bag = folder.join("coordinator/bag-g1");
    fs::create_dir_all(&mcap_bag).unwrap();
    write_plain_mcap(&mcap_bag.join("bag-g1_0.mcap"), 50);
    fs::write(
        mcap_bag.join("metadata.yaml"),
        "rosbag2_bagfile_information: {}\n",
    )
    .unwrap();
    let zstd_bag = folder.join("coordinator/bag-g3");
    fs::create_dir_all(&zstd_bag).unwrap();
    write_zstd_mcap(&zstd_bag.join("bag-g3_0.mcap"), 20);
    let zstd_bytes = fs::read(zstd_bag.join("bag-g3_0.mcap")).unwrap();
    let sqlite_bag = folder.join("coordinator/bag-g2");
    fs::create_dir_all(&sqlite_bag).unwrap();
    let sqlite_bytes: Vec<u8> = (0..4096u32).map(|i| (i * 31 % 251) as u8).collect();
    fs::write(sqlite_bag.join("bag-g2_0.db3"), &sqlite_bytes).unwrap();
    fs::write(
        sqlite_bag.join("metadata.yaml"),
        "storage_identifier: sqlite3\n",
    )
    .unwrap();
    let before = messages(&mcap_bag.join("bag-g1_0.mcap"));
    assert_eq!(before.len(), 50);
    let extras_before = extras(&mcap_bag.join("bag-g1_0.mcap"));
    assert_eq!(extras_before.0.len(), 1);
    assert_eq!(extras_before.1.len(), 1);
    assert!(
        chunk_compressions(&mcap_bag.join("bag-g1_0.mcap"))
            .iter()
            .all(String::is_empty)
    );
    let plain_size = regular_bytes(&folder);

    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 20, |state| {
        compression_state(state, "run-zip-1").as_deref() == Some("complete")
    });
    let compressed = run(&state, "run-zip-1");
    assert!(
        compressed["compression"]["reason"].is_null(),
        "{compressed}"
    );
    assert!(!folder.join("stdout.log").exists());
    assert_eq!(
        zstd::stream::decode_all(fs::File::open(folder.join("stdout.log.zst")).unwrap()).unwrap(),
        log.as_bytes()
    );
    assert_eq!(
        run_record::read_text(&folder.join("stdout.log")).unwrap(),
        log
    );
    let tail = run_record::read_tail(&folder.join("stdout.log"), 100).unwrap();
    assert_eq!(tail.len(), 100);
    assert!(log.ends_with(&tail));
    assert_eq!(
        run_record::read_tail(&folder.join("exit.json"), 3).unwrap(),
        ":0}"
    );
    assert_eq!(
        zstd::stream::decode_all(
            fs::File::open(folder.join("supervisor/guardian.jsonl.zst")).unwrap()
        )
        .unwrap(),
        journal.as_bytes()
    );
    assert_eq!(
        fs::read_to_string(folder.join("exit.json")).unwrap(),
        "{\"returncode\":0}"
    );
    let compressions = chunk_compressions(&mcap_bag.join("bag-g1_0.mcap"));
    assert!(!compressions.is_empty());
    assert!(compressions.iter().all(|c| c == "zstd"), "{compressions:?}");
    assert_eq!(messages(&mcap_bag.join("bag-g1_0.mcap")), before);
    assert_eq!(extras(&mcap_bag.join("bag-g1_0.mcap")), extras_before);
    assert_eq!(
        fs::read_to_string(mcap_bag.join("metadata.yaml")).unwrap(),
        "rosbag2_bagfile_information: {}\n"
    );
    // A bag whose chunks are compressed already is left byte for byte.
    assert_eq!(
        fs::read(zstd_bag.join("bag-g3_0.mcap")).unwrap(),
        zstd_bytes
    );
    assert!(
        !compressed["compression"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file.as_str().unwrap().contains("bag-g3")),
        "{compressed}"
    );
    assert_eq!(
        fs::read(sqlite_bag.join("bag-g2_0.db3")).unwrap(),
        sqlite_bytes
    );
    let after_size = compressed["size_bytes"].as_u64().unwrap();
    assert!(after_size < plain_size, "{after_size} >= {plain_size}");
    assert_eq!(after_size, regular_bytes(&folder));
    drop(controller);

    let first = listing(&folder);
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 20, |state| {
        compression_state(state, "run-zip-1").as_deref() == Some("complete")
    });
    assert_eq!(run(&state, "run-zip-1")["size_bytes"], json!(after_size));
    thread::sleep(Duration::from_millis(200));
    assert_eq!(listing(&folder), first, "a second reopen rewrote a file");
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_started_mark_resumes_without_touching_compressed_files() {
    let root = workspace("resume");
    let folder = record(&root, "run-resume-1", json!({}));
    let done = zstd::stream::encode_all(&b"already compressed\n"[..], 3).unwrap();
    fs::write(folder.join("stdout.log.zst"), &done).unwrap();
    fs::write(folder.join("stderr.log"), "still plain\n").unwrap();
    fs::write(
        folder.join(run_record::COMPRESSION_MARK),
        json!({"state":"started","reason":null,"files":[]}).to_string(),
    )
    .unwrap();
    let before = fs::metadata(folder.join("stdout.log.zst")).unwrap();
    thread::sleep(Duration::from_millis(50));
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    wait_for(&controller, 20, |state| {
        compression_state(state, "run-resume-1").as_deref() == Some("complete")
    });
    let after = fs::metadata(folder.join("stdout.log.zst")).unwrap();
    assert_eq!(fs::read(folder.join("stdout.log.zst")).unwrap(), done);
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert!(!folder.join("stderr.log").exists());
    assert_eq!(
        run_record::read_text(&folder.join("stderr.log")).unwrap(),
        "still plain\n"
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_corrupt_mcap_file_is_left_as_recorded_and_the_mark_says_partial() {
    let root = workspace("corrupt");
    let folder = record(&root, "run-bad-1", json!({}));
    fs::create_dir_all(folder.join("bag")).unwrap();
    let garbage: Vec<u8> = (0..512u32).map(|i| (i * 7 % 253) as u8).collect();
    fs::write(folder.join("bag/bad.mcap"), &garbage).unwrap();
    fs::write(folder.join("stdout.log"), "hello\n").unwrap();
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 20, |state| {
        compression_state(state, "run-bad-1").as_deref() == Some("partial")
    });
    let mark = &run(&state, "run-bad-1")["compression"];
    assert!(
        mark["reason"]
            .as_str()
            .is_some_and(|r| r.contains("bad.mcap")),
        "{mark}"
    );
    assert_eq!(fs::read(folder.join("bag/bad.mcap")).unwrap(), garbage);
    assert!(!folder.join("bag/bad.mcap.rewrite").exists());
    assert!(folder.join("stdout.log.zst").is_file());
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_live_refusal_string_is_the_contract() {
    assert_eq!(LIVE_RUN_CANNOT_BE_DELETED, "A live run cannot be deleted");
}

#[test]
fn the_build_record_in_use_refusal_string_is_the_contract() {
    assert_eq!(
        BUILD_RECORD_IN_USE,
        "A build record in use by the live run cannot be deleted"
    );
}

/// The Runs view line for the arguments of a selected historical record
/// (#90). The vector is the public argv of the record's command metadata, so a
/// `<redacted>` entry stays as the record keeps it. An argument that holds
/// whitespace or a quote is shell-quoted, so the line splits back into the
/// same vector when it is copied into the arguments field.
mod arguments_line {
    use rosm_workbench::run_record::{arguments_line, public_arguments};
    use rosm_workbench::state::{NO_ARGUMENTS, split_arguments};
    use serde_json::json;

    fn vector(arguments: &[&str]) -> Vec<String> {
        arguments.iter().map(|a| a.to_string()).collect()
    }

    /// A run record's command holds the program prefix, then the user's
    /// arguments as the record redacts them.
    fn run_record(arguments: &[&str]) -> serde_json::Value {
        let mut args = vector(&[
            "-I",
            "-B",
            "-u",
            "/assets/workers/workspace_program.py",
            "/runs/run-1/context.json",
            "/workspace/program.py",
        ]);
        args.extend(vector(arguments));
        json!({"id":"run-1","kind":"run","historical":true,"command":{"executable":"/prefix/bin/python","args":args}})
    }

    #[test]
    fn an_empty_vector_reads_no_arguments() {
        assert_eq!(arguments_line(&[]), NO_ARGUMENTS);
        assert_eq!(arguments_line(&[]), "No arguments");
    }

    #[test]
    fn a_plain_vector_is_joined_by_one_space() {
        assert_eq!(
            arguments_line(&vector(&[
                "--ros-args",
                "--remap",
                "turtle1/cmd_vel:=turtle2/cmd_vel"
            ])),
            "Arguments: --ros-args --remap turtle1/cmd_vel:=turtle2/cmd_vel"
        );
    }

    #[test]
    fn an_argument_with_a_space_is_quoted() {
        assert_eq!(
            arguments_line(&vector(&["--name", "turtle one"])),
            "Arguments: --name 'turtle one'"
        );
    }

    #[test]
    fn an_argument_with_a_quote_is_quoted() {
        assert_eq!(
            arguments_line(&vector(&["it's", "say \"hi\""])),
            "Arguments: 'it'\\''s' 'say \"hi\"'"
        );
    }

    #[test]
    fn a_redacted_entry_stays_as_the_record_keeps_it() {
        assert_eq!(
            arguments_line(&vector(&["--token", "<redacted>"])),
            "Arguments: --token <redacted>"
        );
    }

    #[test]
    fn the_line_splits_back_into_the_vector() {
        let arguments = vector(&["a b", "it's", "", "--flag=x y", "$HOME", "<redacted>"]);
        let line = arguments_line(&arguments);
        let text = line.strip_prefix("Arguments: ").unwrap();
        assert_eq!(split_arguments(text).unwrap(), arguments);
    }

    #[test]
    fn the_public_vector_is_the_run_command_after_the_program_prefix() {
        assert_eq!(
            public_arguments(&run_record(&["--ros-args", "<redacted>"])),
            vector(&["--ros-args", "<redacted>"])
        );
        assert_eq!(public_arguments(&run_record(&[])), Vec::<String>::new());
    }

    #[test]
    fn a_record_without_command_metadata_has_no_arguments() {
        let record = json!({"id":"run-2","kind":"run","historical":true});
        assert_eq!(public_arguments(&record), Vec::<String>::new());
        assert_eq!(arguments_line(&public_arguments(&record)), "No arguments");
        let build = json!({"id":"build-1","kind":"build","historical":true,"command":{"args":["-I","-B","/w.py","/e","build","x","y","z"]}});
        assert_eq!(public_arguments(&build), Vec::<String>::new());
    }
}

/// A historical console record (#101): its raw output log and index are
/// compressed with the `.log` and `.jsonl` rule when the record is first
/// seen historical, and the Runs view preview of the record is the plain
/// text of the log with the escape sequences stripped, read through the
/// record reader so the compressed log shows its text.
#[test]
fn a_console_record_is_compressed_and_previewed_as_plain_text() {
    use rosm_workbench::backend::CONSOLE_PREVIEW_NOTE;
    use rosm_workbench::console::{CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE, IndexEntry};
    let root = workspace("console");
    let folder = record(
        &root,
        "console-5-1",
        json!({"kind":"console","status":"exited 0"}),
    );
    let raw = b"\x1b]0;shell\x07\x1b[1;32m%\x1b[0m echo rosm2-ok\r\nrosm2-ok\r\n".repeat(50);
    fs::write(folder.join(CONSOLE_LOG_FILE), &raw).unwrap();
    let index = IndexEntry {
        sequence: 0,
        offset: 0,
        length: raw.len() as u64,
        monotonic_ns: 7,
    }
    .line();
    fs::write(folder.join(CONSOLE_INDEX_FILE), &index).unwrap();
    fs::write(folder.join("exit.json"), "{\"returncode\":0}").unwrap();
    let controller = Controller::start(Startup {
        workspace: Some(root.clone()),
        ..Default::default()
    });
    let state = wait_for(&controller, 20, |state| {
        compression_state(state, "console-5-1").as_deref() == Some("complete")
    });
    assert_eq!(
        run_record::run_row(run(&state, "console-5-1")),
        format!(
            "console-5-1, console, exited 0, {}",
            format_size(regular_bytes(&folder))
        )
    );
    assert!(!folder.join(CONSOLE_LOG_FILE).exists());
    assert_eq!(
        zstd::stream::decode_all(fs::File::open(folder.join("console.log.zst")).unwrap()).unwrap(),
        raw
    );
    assert_eq!(
        run_record::read_text(&folder.join(CONSOLE_INDEX_FILE)).unwrap(),
        index
    );
    controller.send(Command::History("console-5-1".into()));
    let state = wait_for(&controller, 5, |state| {
        state
            .historical_output
            .as_ref()
            .is_some_and(|(id, _)| id == "console-5-1")
    });
    let (_, preview) = state.historical_output.clone().unwrap();
    assert!(
        preview.starts_with(&format!("{CONSOLE_LOG_FILE} ({CONSOLE_PREVIEW_NOTE}):\n")),
        "{preview}"
    );
    assert!(preview.contains("% echo rosm2-ok\nrosm2-ok\n"), "{preview}");
    assert!(
        !preview.contains('\u{1b}') && !preview.contains('\r'),
        "{preview}"
    );
    assert!(
        !preview.contains("shell"),
        "the title sequence leaked: {preview}"
    );
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}
