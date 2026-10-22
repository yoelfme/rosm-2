//! The console record (#101, ADR 0004): the Runs view row of a console
//! record, the index format of the recorded output, the escape stripping
//! of a historical preview, and the empty-state text of the Terminal tab.
//! Pure functions, pure tests; the file system is touched only through a
//! temporary folder of this process.
use rosm_workbench::run_record::run_row;
use serde_json::json;

#[test]
fn a_console_row_names_its_kind_between_the_id_and_the_status() {
    assert_eq!(
        run_row(
            &json!({"id":"console-7-1","kind":"console","status":"exited 0","size_bytes":3072})
        ),
        "console-7-1  ·  console  ·  exited 0  ·  3.0 KB"
    );
    // Every other kind keeps the three-part row.
    assert_eq!(
        run_row(&json!({"id":"run-1","kind":"run","status":"stopped","size_bytes":2048})),
        "run-1  ·  stopped  ·  2.0 KB"
    );
    assert_eq!(
        run_row(&json!({"id":"console-7-2","kind":"console","status":"starting"})),
        "console-7-2  ·  console  ·  starting  ·  size unknown"
    );
}

/// A record written before #136 stored the Rust debug form of the code; the
/// row reads it in the one status vocabulary (#135).
#[test]
fn a_legacy_debug_status_reads_as_the_plain_status() {
    assert_eq!(
        run_row(&json!({"id":"run-1","status":"exited Some(0)","size_bytes":99})),
        "run-1  ·  exited 0  ·  99 bytes"
    );
    assert_eq!(
        run_row(&json!({"id":"run-2","status":"exited Some(-1)","size_bytes":99})),
        "run-2  ·  ended by signal 1  ·  99 bytes"
    );
}

mod escape_stripping {
    use rosm_workbench::console::strip_escapes;

    #[test]
    fn colors_cursor_moves_and_title_sequences_leave_only_the_text() {
        let raw = b"\x1b[1;32mok\x1b[0m \x1b[2K\x1b[Hdone\x1b]0;title\x07\x1b]2;again\x1b\\!";
        assert_eq!(strip_escapes(raw), "ok done!");
    }

    #[test]
    fn line_ends_are_kept_and_the_carriage_return_is_dropped() {
        assert_eq!(strip_escapes(b"one\r\ntwo\tx\r\n\r"), "one\ntwo\tx\n");
    }

    #[test]
    fn bells_backspaces_and_other_controls_are_dropped() {
        assert_eq!(strip_escapes(b"a\x07b\x08c\x7fd\x00e"), "abcde");
    }

    #[test]
    fn charset_and_private_sequences_and_utf8_text_pass_through_the_same_parser() {
        let raw = "\u{1b}(B\u{1b}[?1049h\u{1b}=héllo \u{1b}[38;2;1;2;3m→\u{1b}[m\u{1b}P+q\u{1b}\\"
            .as_bytes();
        assert_eq!(strip_escapes(raw), "héllo →");
    }

    #[test]
    fn invalid_utf8_is_replaced_not_dropped() {
        assert_eq!(strip_escapes(b"a\xffb"), "a\u{fffd}b");
    }
}

mod output_index {
    use rosm_workbench::console::{
        CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE, IndexEntry, OutputChunk, Recorder,
    };
    use std::fs;

    fn folder(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rosm-console-record-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn an_index_entry_is_one_json_line_with_sequence_offset_length_and_monotonic_time() {
        let entry = IndexEntry {
            sequence: 2,
            offset: 17,
            length: 5,
            monotonic_ns: 123_456_789,
        };
        assert_eq!(
            entry.line(),
            "{\"sequence\":2,\"offset\":17,\"length\":5,\"monotonic_ns\":123456789}\n"
        );
        assert_eq!(IndexEntry::parse(entry.line().trim_end()), Some(entry));
        assert_eq!(IndexEntry::parse("{\"offset\":1}"), None);
        assert_eq!(IndexEntry::parse("not json"), None);
    }

    #[test]
    fn the_recorder_appends_the_raw_bytes_and_one_entry_per_chunk() {
        let folder = folder("recorder");
        let mut recorder = Recorder::create(&folder).unwrap();
        for (ns, bytes) in [
            (10u64, &b"hello"[..]),
            (20, b"\x1b[1m world\r\n"),
            (30, b""),
        ] {
            recorder
                .append(&OutputChunk {
                    monotonic_ns: ns,
                    bytes: bytes.to_vec(),
                })
                .unwrap();
        }
        recorder.finish().unwrap();
        assert_eq!(
            fs::read(folder.join(CONSOLE_LOG_FILE)).unwrap(),
            b"hello\x1b[1m world\r\n"
        );
        let index = fs::read_to_string(folder.join(CONSOLE_INDEX_FILE)).unwrap();
        let entries: Vec<IndexEntry> = index
            .lines()
            .map(|line| IndexEntry::parse(line).unwrap())
            .collect();
        // An empty read is not an entry.
        assert_eq!(
            entries,
            [
                IndexEntry {
                    sequence: 0,
                    offset: 0,
                    length: 5,
                    monotonic_ns: 10
                },
                IndexEntry {
                    sequence: 1,
                    offset: 5,
                    length: 12,
                    monotonic_ns: 20
                },
            ]
        );
        assert_eq!(CONSOLE_LOG_FILE, "console.log");
        assert_eq!(CONSOLE_INDEX_FILE, "console.index.jsonl");
        // A second recorder in the same folder is refused: a record is
        // written once.
        assert!(Recorder::create(&folder).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}

mod empty_state {
    use rosm_workbench::console::CONSOLE_EMPTY_STATE;

    /// The Terminal tab says, before any session, that a session is
    /// recorded and that a typed secret may land in the record.
    #[test]
    fn the_empty_state_says_the_session_is_recorded_and_secrets_may_land_in_the_record() {
        assert_eq!(
            CONSOLE_EMPTY_STATE,
            "No console session. A session is recorded as a run record of kind console: everything the terminal shows is kept, so a secret typed into the shell may land in the record."
        );
    }
}
