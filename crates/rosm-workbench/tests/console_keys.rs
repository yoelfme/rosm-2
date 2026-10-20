//! The key encoding of the Terminal tab (#100), written from the xterm
//! control sequences reference (invisible-island.net/xterm/ctlseqs). Each
//! expected byte string is the reference's sequence, not a recomputation.
use rosm_workbench::console::encode_key;

fn plain(key: &str, text: Option<&str>) -> Option<Vec<u8>> {
    encode_key(key, text, false, false, false)
}

#[test]
fn printable_text_is_sent_as_its_bytes() {
    assert_eq!(plain("a", Some("a")), Some(b"a".to_vec()));
    assert_eq!(plain("é", Some("é")), Some("é".as_bytes().to_vec()));
    assert_eq!(plain("space", Some(" ")), Some(b" ".to_vec()));
}

#[test]
fn editing_keys_use_the_xterm_sequences() {
    assert_eq!(plain("enter", Some("\r")), Some(b"\r".to_vec()));
    assert_eq!(plain("backspace", None), Some(vec![0x7f]));
    assert_eq!(plain("delete", None), Some(b"\x1b[3~".to_vec()));
    assert_eq!(plain("tab", Some("\t")), Some(b"\t".to_vec()));
    assert_eq!(plain("escape", None), Some(vec![0x1b]));
}

#[test]
fn cursor_keys_use_csi_in_normal_mode_and_ss3_in_application_mode() {
    for (key, letter) in [
        ("up", b'A'),
        ("down", b'B'),
        ("right", b'C'),
        ("left", b'D'),
    ] {
        assert_eq!(plain(key, None), Some(vec![0x1b, b'[', letter]), "{key}");
        assert_eq!(
            encode_key(key, None, false, false, true),
            Some(vec![0x1b, b'O', letter]),
            "{key} in application mode"
        );
    }
}

#[test]
fn home_end_and_page_keys_use_the_xterm_sequences() {
    assert_eq!(plain("home", None), Some(b"\x1b[H".to_vec()));
    assert_eq!(plain("end", None), Some(b"\x1b[F".to_vec()));
    assert_eq!(plain("pageup", None), Some(b"\x1b[5~".to_vec()));
    assert_eq!(plain("pagedown", None), Some(b"\x1b[6~".to_vec()));
}

#[test]
fn control_letters_are_the_c0_controls() {
    assert_eq!(
        encode_key("c", Some("c"), true, false, false),
        Some(vec![3])
    );
    assert_eq!(
        encode_key("a", Some("a"), true, false, false),
        Some(vec![1])
    );
    assert_eq!(
        encode_key("z", Some("z"), true, false, false),
        Some(vec![26])
    );
    assert_eq!(
        encode_key("space", Some(" "), true, false, false),
        Some(vec![0])
    );
    assert_eq!(
        encode_key("[", Some("["), true, false, false),
        Some(vec![0x1b])
    );
    assert_eq!(
        encode_key("\\", Some("\\"), true, false, false),
        Some(vec![0x1c])
    );
    assert_eq!(
        encode_key("]", Some("]"), true, false, false),
        Some(vec![0x1d])
    );
    assert_eq!(
        encode_key("^", Some("^"), true, false, false),
        Some(vec![0x1e])
    );
    assert_eq!(
        encode_key("_", Some("_"), true, false, false),
        Some(vec![0x1f])
    );
    assert_eq!(encode_key("1", Some("1"), true, false, false), None);
}

#[test]
fn alt_prefixes_escape_to_the_text() {
    assert_eq!(
        encode_key("a", Some("a"), false, true, false),
        Some(b"\x1ba".to_vec())
    );
    assert_eq!(
        encode_key("enter", Some("\r"), false, true, false),
        Some(b"\x1b\r".to_vec())
    );
}

#[test]
fn keys_without_a_sequence_are_not_sent() {
    assert_eq!(plain("f1", None), None);
    assert_eq!(plain("shift", None), None);
    assert_eq!(plain("a", Some("")), None);
}
