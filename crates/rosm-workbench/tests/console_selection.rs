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

mod word_and_status {
    use rosm_workbench::console::{CellColor, Screen, cell_at, selection_status};

    #[test]
    fn a_double_click_selects_the_word_and_a_drag_extends_by_words() {
        let mut screen = Screen::new(20, 2);
        screen.feed(b"ros2 topic list\r\n");
        screen.begin_selection(6, 0, false, true);
        screen.end_selection();
        assert_eq!(screen.snapshot().selected_text.as_deref(), Some("topic"));
        screen.extend_selection(12, 0, false);
        assert_eq!(
            screen.snapshot().selected_text.as_deref(),
            Some("topic list")
        );
    }

    // Selected cells keep their colors and carry the mark the element
    // paints the `terminal-selection` fill from (#96, #102).
    #[test]
    fn selected_cells_are_marked_in_the_snapshot_and_keep_their_colors() {
        let mut screen = Screen::new(10, 2);
        screen.feed(b"ab cd\r\n");
        screen.begin_selection(1, 0, false, false);
        screen.extend_selection(3, 0, true);
        let row = &screen.snapshot().cells[0];
        assert!(!row[0].selected);
        for (column, cell) in row.iter().enumerate().take(4).skip(1) {
            assert!(cell.selected, "column {column}");
            assert_eq!(cell.fg, CellColor::Foreground, "column {column}");
            assert_eq!(cell.bg, CellColor::Background, "column {column}");
        }
        assert!(!row[4].selected);
        screen.clear_selection();
        assert!(screen.snapshot().cells[0].iter().all(|cell| !cell.selected));
    }

    #[test]
    fn the_status_counts_the_selected_characters() {
        assert_eq!(selection_status("topic list"), "10 characters selected");
        assert_eq!(selection_status("é"), "1 characters selected");
    }

    #[test]
    fn the_pointer_maps_to_a_cell_and_its_half() {
        // 7 px cells on 16 px lines, relative to the grid origin.
        assert_eq!(cell_at(17., 20., 7., 16.), (2, 1, false));
        assert_eq!(cell_at(20., 0., 7., 16.), (2, 0, true));
        assert_eq!(cell_at(-3., -1., 7., 16.), (0, 0, false));
    }
}
