//! Selection, copy and paste of the Terminal tab (#102): the paste framing
//! and the selection model, tested on a terminal screen without a
//! pseudo-terminal or a window.
use rosm_workbench::console::paste_bytes;

mod paste {
    use super::*;

    #[test]
    fn a_bracketed_paste_is_framed_by_the_xterm_markers() {
        // CSI 200 ~ before and CSI 201 ~ after, from the xterm control
        // sequences reference (DECSET 2004).
        assert_eq!(
            paste_bytes("ros2 topic list\n", true),
            b"\x1b[200~ros2 topic list\n\x1b[201~".to_vec()
        );
    }

    #[test]
    fn a_bracketed_paste_cannot_close_its_own_frame() {
        // An escape in the pasted text could end the frame early and run the
        // rest as typed keys, so escapes are dropped.
        assert_eq!(
            paste_bytes("a\x1b[201~rm -rf x\n", true),
            b"\x1b[200~a[201~rm -rf x\n\x1b[201~".to_vec()
        );
    }

    #[test]
    fn a_plain_paste_sends_each_line_end_as_return() {
        assert_eq!(
            paste_bytes("one\r\ntwo\nthree", false),
            b"one\rtwo\rthree".to_vec()
        );
    }
}
