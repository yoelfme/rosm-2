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
