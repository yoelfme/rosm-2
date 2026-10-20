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
        run_row(&json!({"id":"console-7-1","kind":"console","status":"exited Some(0)","size_bytes":3072})),
        "console-7-1  ·  console  ·  exited Some(0)  ·  3.0 KB"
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
        let raw = "\u{1b}(B\u{1b}[?1049h\u{1b}=héllo \u{1b}[38;2;1;2;3m→\u{1b}[m\u{1b}P+q\u{1b}\\".as_bytes();
        assert_eq!(strip_escapes(raw), "héllo →");
    }

    #[test]
    fn invalid_utf8_is_replaced_not_dropped() {
        assert_eq!(strip_escapes(b"a\xffb"), "a\u{fffd}b");
    }
}
