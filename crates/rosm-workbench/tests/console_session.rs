//! Windowless tests of the console session (#100): a real shell on the
//! replica of a pseudo-terminal the test owns, driven through the public
//! session interface and observed through its grid snapshot.
use rosm_workbench::console::{Pty, Session, Snapshot, attach_shell, encode_key};
use std::time::{Duration, Instant};

fn wait_for(session: &Session, predicate: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = session.snapshot();
        if predicate(&snapshot) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "timed out. screen:\n{}",
            snapshot.text()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A plain zsh without rc files, with a fixed prompt, attached to a fresh
/// pseudo-terminal of `columns` x `rows` cells.
fn plain_zsh(columns: usize, rows: usize) -> (Session, std::process::Child) {
    let pty = Pty::open(columns, rows).unwrap();
    let replica = pty.replica_path().to_owned();
    let shell = attach_shell(
        &replica,
        std::path::Path::new("/bin/zsh"),
        &["-f".into()],
        &std::env::temp_dir(),
        &[("TERM".into(), "xterm-256color".into())],
    )
    .unwrap();
    let session = Session::new(pty).unwrap();
    session.write(b"PS1='%% ' ; clear\r");
    wait_for(&session, |s| {
        s.lines().first().is_some_and(|l| l.trim() == "%")
    });
    (session, shell)
}

#[test]
fn a_written_line_appears_in_the_grid() {
    let (session, mut shell) = plain_zsh(80, 24);
    session.write(b"echo rosm2-ok\r");
    let snapshot = wait_for(&session, |s| {
        s.lines().iter().any(|l| l.trim() == "rosm2-ok")
    });
    assert_eq!(snapshot.columns, 80);
    assert_eq!(snapshot.rows, 24);
    assert!(snapshot.cursor_visible);
    assert!(snapshot.cursor.1 >= 2, "cursor row {}", snapshot.cursor.1);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn a_resize_changes_the_rows_and_columns_the_shell_sees() {
    let (session, mut shell) = plain_zsh(80, 24);
    assert!(session.resize(40, 10, 7, 16));
    assert!(!session.resize(40, 10, 7, 16), "same size is no resize");
    session.write(b"stty size\r");
    let snapshot = wait_for(&session, |s| s.lines().iter().any(|l| l.trim() == "10 40"));
    assert_eq!(snapshot.columns, 40);
    assert_eq!(snapshot.rows, 10);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn control_c_ends_a_sleeping_program() {
    let (session, mut shell) = plain_zsh(80, 24);
    session.write(b"sleep 30\r");
    std::thread::sleep(Duration::from_millis(300));
    session.write(&encode_key("c", Some("c"), true, false, false).unwrap());
    session.write(b"echo after-int\r");
    wait_for(&session, |s| {
        s.lines().iter().any(|l| l.trim() == "after-int")
    });
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn the_wake_channel_signals_each_screen_change_and_the_history_scrolls() {
    let (session, mut shell) = plain_zsh(80, 5);
    let wake = session.wake();
    // Drain the wake-ups of the prompt setup.
    while wake.try_recv().is_ok() {}
    session.write(b"for i in 1 2 3 4 5 6 7 8; do echo line-$i; done\r");
    let woke = wake.recv_blocking();
    assert!(woke.is_ok(), "the reader signals the window");
    let snapshot = wait_for(&session, |s| s.lines().iter().any(|l| l.trim() == "line-8"));
    assert!(
        !snapshot.lines().iter().any(|l| l.trim() == "line-1"),
        "the first line scrolled into history:\n{}",
        snapshot.text()
    );
    // Five rows show line-5 to line-8 and the prompt; four lines up shows
    // line-1 to line-5 and hides the cursor.
    session.scroll(4);
    let scrolled = session.snapshot();
    assert_eq!(scrolled.display_offset, 4);
    assert!(
        scrolled.lines().iter().any(|l| l.trim() == "line-1"),
        "{}",
        scrolled.text()
    );
    assert!(!scrolled.cursor_visible);
    session.scroll(-4);
    assert_eq!(session.snapshot().display_offset, 0);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn colors_and_bold_reach_the_snapshot_cells() {
    let (session, mut shell) = plain_zsh(80, 24);
    session.write(b"printf '\\e[1;31mred\\e[0m plain\\n'\r");
    let snapshot = wait_for(&session, |s| {
        s.lines().iter().any(|l| l.starts_with("red plain"))
    });
    let row = snapshot
        .cells
        .iter()
        .find(|row| {
            row.iter()
                .map(|c| c.c)
                .collect::<String>()
                .starts_with("red plain")
        })
        .unwrap();
    assert_eq!(row[0].fg, rosm_workbench::console::CellColor::Ansi(1));
    assert!(row[0].bold);
    assert_eq!(row[4].fg, rosm_workbench::console::CellColor::Foreground);
    assert!(!row[4].bold);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn a_paste_reaches_the_shell_bracketed_when_the_shell_asked_for_it() {
    let (session, mut shell) = plain_zsh(80, 24);
    // zsh with line editing on a terminal turns bracketed paste on, so the
    // pasted line end is inserted, not run, until Return is typed.
    wait_for(&session, |s| s.bracketed_paste);
    session.paste("echo pasted-ok\necho second-line");
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !session
            .snapshot()
            .lines()
            .iter()
            .any(|l| l.trim() == "pasted-ok"),
        "the pasted line end did not run the command"
    );
    session.write(b"\r");
    wait_for(&session, |s| {
        let lines = s.lines();
        lines.iter().any(|l| l.trim() == "pasted-ok")
            && lines.iter().any(|l| l.trim() == "second-line")
    });
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

#[test]
fn a_selection_in_the_session_copies_the_screen_text() {
    let (session, mut shell) = plain_zsh(80, 24);
    session.write(b"echo copy-me please\r");
    let snapshot = wait_for(&session, |s| {
        s.lines().iter().any(|l| l.trim() == "copy-me please")
    });
    let row = snapshot
        .lines()
        .iter()
        .position(|l| l.trim() == "copy-me please")
        .unwrap();
    session.begin_selection(0, row, false, true);
    session.end_selection();
    assert_eq!(session.selected_text().as_deref(), Some("copy-me"));
    assert_eq!(
        session.snapshot().selected_text.as_deref(),
        Some("copy-me")
    );
    // The selection stays until it is cleared.
    session.clear_selection();
    assert_eq!(session.selected_text(), None);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

mod shell_command {
    use rosm_workbench::console::{INHERITED_NAMES, TERMINAL_ENVIRONMENT, shell_command};
    use std::collections::BTreeMap;
    use std::path::Path;

    fn context() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("PATH".to_string(), "/prefix/bin:/usr/bin:/bin".to_string()),
            ("ROS_DOMAIN_ID".to_string(), "86".to_string()),
            ("AMENT_PREFIX_PATH".to_string(), "/prefix".to_string()),
        ])
    }

    #[test]
    fn the_shell_runs_as_a_login_shell_in_the_workspace_with_the_context_on_top() {
        let inherited: Vec<(String, String)> = vec![
            ("HOME".into(), "/Users/me".into()),
            ("USER".into(), "me".into()),
            ("SHELL".into(), "/bin/zsh".into()),
            ("LANG".into(), "en_US.UTF-8".into()),
            ("PATH".into(), "/gui/path".into()),
            ("ROS_DOMAIN_ID".into(), "7".into()),
            ("DYLD_LIBRARY_PATH".into(), "/gui/lib".into()),
            ("ROSM_OWNERSHIP_TOKEN".into(), "leaked".into()),
        ];
        let command = shell_command(
            &context(),
            inherited.into_iter(),
            Some(Path::new("/app/bin")),
            Some(Path::new("/ws/selection.json")),
            Path::new("/ws"),
            Path::new("/ws/.rosm/runs/console-1-1"),
        );
        assert_eq!(command.executable, Path::new("/bin/zsh"));
        assert_eq!(command.args, ["-l"]);
        assert_eq!(command.cwd, Path::new("/ws"));
        let env = &command.environment;
        assert_eq!(env["HOME"], "/Users/me");
        assert_eq!(env["USER"], "me");
        assert_eq!(env["SHELL"], "/bin/zsh");
        assert_eq!(env["LANG"], "en_US.UTF-8");
        // The context wins over the inherited values of the same names, and
        // the window's own loader paths never reach the shell.
        assert_eq!(env["ROS_DOMAIN_ID"], "86");
        assert_eq!(env["AMENT_PREFIX_PATH"], "/prefix");
        assert!(!env.contains_key("DYLD_LIBRARY_PATH"));
        assert!(!env.contains_key("ROSM_OWNERSHIP_TOKEN"));
        // rosm2 first on the path, then the context path.
        assert_eq!(env["PATH"], "/app/bin:/prefix/bin:/usr/bin:/bin");
        assert_eq!(env["ROSM2_SELECTION"], "/ws/selection.json");
        assert_eq!(env["ROS_LOG_DIR"], "/ws/.rosm/runs/console-1-1/ros-logs");
        for (name, value) in TERMINAL_ENVIRONMENT {
            assert_eq!(env[name], value, "{name}");
        }
        assert_eq!(env["TERM"], "xterm-256color");
        assert!(INHERITED_NAMES.contains(&"HOME"));
        assert!(!INHERITED_NAMES.contains(&"PATH"));
    }

    #[test]
    fn without_a_shell_variable_the_login_shell_is_zsh_and_the_path_is_the_context_path() {
        let command = shell_command(
            &context(),
            std::iter::empty(),
            None,
            None,
            Path::new("/ws"),
            Path::new("/ws/.rosm/runs/console-1-1"),
        );
        assert_eq!(command.executable, Path::new("/bin/zsh"));
        assert_eq!(command.environment["PATH"], "/prefix/bin:/usr/bin:/bin");
        assert!(!command.environment.contains_key("ROSM2_SELECTION"));
        assert!(!command.environment.contains_key("HOME"));
    }
}
