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

mod selection {
    use rosm_workbench::console::Screen;

    /// A 10 by 4 screen with two lines written, the second wrapped once.
    fn screen() -> Screen {
        let mut screen = Screen::new(10, 4);
        screen.feed(b"ab cd\r\n0123456789wrapped\r\n");
        screen
    }

    #[test]
    fn a_drag_selects_cells_and_reads_them_as_text() {
        let mut screen = screen();
        assert_eq!(screen.snapshot().selected_text, None);
        // From the left half of "b" on row 0 to the right half of "c".
        screen.begin_selection(1, 0, false, false);
        screen.extend_selection(3, 0, true);
        screen.end_selection();
        assert_eq!(screen.snapshot().selected_text.as_deref(), Some("b c"));
        screen.clear_selection();
        assert_eq!(screen.snapshot().selected_text, None);
    }

    #[test]
    fn a_wrapped_line_reads_as_one_line_and_a_line_end_as_a_newline() {
        let mut screen = screen();
        // From "a" on row 0 to the end of the wrapped continuation on row 2.
        screen.begin_selection(0, 0, false, false);
        screen.extend_selection(6, 2, true);
        screen.end_selection();
        assert_eq!(
            screen.snapshot().selected_text.as_deref(),
            Some("ab cd\n0123456789wrapped")
        );
    }

    #[test]
    fn a_click_without_a_drag_selects_nothing() {
        let mut screen = screen();
        screen.begin_selection(1, 0, false, false);
        screen.end_selection();
        assert_eq!(screen.snapshot().selected_text, None);
    }
}
