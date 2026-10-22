//! The Terminal tab's v2 visuals and context notice (#156), tested without
//! a window: bytes a shell would send go into the console screen, and the
//! painted color of each cell is read through the public console seam.
use rosm_workbench::console::{Screen, cell_rgb};
use rosm_workbench::tokens;

/// The painted foreground of the first cell after `bytes`.
fn first_foreground(bytes: &[u8]) -> u32 {
    let mut screen = Screen::new(20, 2);
    screen.feed(bytes);
    cell_rgb(screen.snapshot().cells[0][0].fg)
}

#[test]
fn ansi_indices_0_to_15_resolve_to_the_named_terminal_tokens() {
    for index in 0..16u8 {
        let token = tokens::terminal(&format!("ansi-{index}"));
        // SGR 30 to 37 and 90 to 97, the way most programs ask.
        let sgr = if index < 8 { 30 + index } else { 82 + index };
        assert_eq!(
            first_foreground(format!("\x1b[{sgr}mx").as_bytes()),
            token,
            "SGR {sgr}"
        );
        // The same slot asked for as a 256-color index.
        assert_eq!(
            first_foreground(format!("\x1b[38;5;{index}mx").as_bytes()),
            token,
            "index {index}"
        );
    }
    assert_eq!(
        first_foreground(b"x"),
        tokens::terminal("terminal-text"),
        "default foreground"
    );
}

#[test]
fn colors_256_and_truecolor_pass_through_as_sent() {
    // xterm's cube: index 196 is pure red, 21 pure blue, 244 a gray of 128.
    assert_eq!(first_foreground(b"\x1b[38;5;196mx"), 0xff0000);
    assert_eq!(first_foreground(b"\x1b[38;5;21mx"), 0x0000ff);
    assert_eq!(first_foreground(b"\x1b[38;5;244mx"), 0x808080);
    assert_eq!(first_foreground(b"\x1b[38;2;18;52;86mx"), 0x123456);
}

#[test]
fn the_first_line_of_a_session_is_a_muted_notice_naming_its_context() {
    use rosm_workbench::console::{Pty, Session, context_notice, print_notice};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    let notice = context_notice(
        Path::new("/ws/.pixi/envs/default"),
        42,
        &[PathBuf::from("/ws/install")],
    );
    assert_eq!(
        notice,
        "sourced: /ws/.pixi/envs/default, ROS_DOMAIN_ID=42, overlay /ws/install"
    );
    assert_eq!(
        context_notice(Path::new("/p"), 0, &[]),
        "sourced: /p, ROS_DOMAIN_ID=0, no overlay"
    );

    // Printed on the replica before a shell starts, as the backend does.
    let pty = Pty::open(100, 4).unwrap();
    let replica = pty.replica_path().to_owned();
    let session = Session::new(pty).unwrap();
    print_notice(&replica, &notice).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let snapshot = loop {
        let snapshot = session.snapshot();
        if snapshot.lines()[0].trim_end() == notice {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "screen:\n{}", snapshot.text());
        std::thread::sleep(Duration::from_millis(20));
    };
    for cell in &snapshot.cells[0][..notice.len()] {
        assert_eq!(cell_rgb(cell.fg), tokens::color("muted"), "{:?}", cell.c);
    }
    // The shell's own output starts on the next line in the default color.
    assert_eq!(snapshot.cursor, (0, 1));
}
