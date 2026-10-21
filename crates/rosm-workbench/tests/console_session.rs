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
    assert_eq!(session.snapshot().selected_text.as_deref(), Some("copy-me"));
    // The selection stays until it is cleared.
    session.clear_selection();
    assert_eq!(session.selected_text(), None);
    session.write(b"exit\r");
    assert!(shell.wait().unwrap().success());
}

mod shell_command {
    use rosm_workbench::console::{
        CONTEXT_PATH_NAME, INHERITED_NAMES, TERMINAL_ENVIRONMENT, USER_ZDOTDIR_NAME,
        ZSH_SHIM_DIRECTORY, shell_command,
    };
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
            ("ZDOTDIR".into(), "/Users/me/.config/zsh".into()),
        ];
        let command = shell_command(
            &context(),
            inherited.into_iter(),
            Some(Path::new("/app/bin")),
            Some(Path::new("/ws/selection.json")),
            Path::new("/ws"),
            Path::new("/ws/.rosm/runs/console-1-1"),
            Path::new("/ws/.rosm/runs"),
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
        // zsh starts through the shim beside the records, which puts the
        // context path back in front after the profile and restores the
        // user's own ZDOTDIR (#94).
        assert_eq!(ZSH_SHIM_DIRECTORY, "zdotdir");
        assert_eq!(env["ZDOTDIR"], "/ws/.rosm/runs/zdotdir");
        assert_eq!(env[CONTEXT_PATH_NAME], "/app/bin:/prefix/bin:/usr/bin:/bin");
        assert_eq!(env[USER_ZDOTDIR_NAME], "/Users/me/.config/zsh");
    }

    #[test]
    fn another_shell_gets_no_shim_and_zsh_without_a_user_zdotdir_gets_no_restore_name() {
        let bash = shell_command(
            &context(),
            vec![("SHELL".to_string(), "/bin/bash".to_string())].into_iter(),
            None,
            None,
            Path::new("/ws"),
            Path::new("/ws/.rosm/runs/console-1-1"),
            Path::new("/ws/.rosm/runs"),
        );
        assert_eq!(bash.executable, Path::new("/bin/bash"));
        assert_eq!(bash.args, ["-l"]);
        for name in ["ZDOTDIR", CONTEXT_PATH_NAME, USER_ZDOTDIR_NAME] {
            assert!(!bash.environment.contains_key(name), "{name}");
        }
        let zsh = shell_command(
            &context(),
            vec![("SHELL".to_string(), "/opt/homebrew/bin/zsh".to_string())].into_iter(),
            None,
            None,
            Path::new("/ws"),
            Path::new("/ws/.rosm/runs/console-1-1"),
            Path::new("/ws/.rosm/runs"),
        );
        assert_eq!(zsh.environment["ZDOTDIR"], "/ws/.rosm/runs/zdotdir");
        assert_eq!(
            zsh.environment[CONTEXT_PATH_NAME],
            "/prefix/bin:/usr/bin:/bin"
        );
        assert!(!zsh.environment.contains_key(USER_ZDOTDIR_NAME));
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
            Path::new("/ws/.rosm/runs"),
        );
        assert_eq!(command.executable, Path::new("/bin/zsh"));
        assert_eq!(command.environment["PATH"], "/prefix/bin:/usr/bin:/bin");
        assert!(!command.environment.contains_key("ROSM2_SELECTION"));
        assert!(!command.environment.contains_key("HOME"));
    }
}

/// The zsh startup shim (#94): the pure content, then a real login zsh on
/// this macOS, where `/etc/zprofile` runs `path_helper` and moves the
/// context behind `/usr/local/bin`, and a user profile prepends its own
/// directories.
mod zsh_shim {
    use super::wait_for;
    use rosm_workbench::console::{
        CONTEXT_PATH_NAME, Pty, Session, USER_ZDOTDIR_NAME, ZSH_SHIM_FILES, attach_shell,
        write_zsh_shim, zsh_shim,
    };
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_shim_sources_the_user_file_of_each_name_and_relogins_the_context_path_last() {
        let files = zsh_shim();
        assert_eq!(
            files.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            ZSH_SHIM_FILES
        );
        for (name, text) in &files {
            assert!(
                text.contains(&format!("source \"${{ZDOTDIR:-$HOME}}/{name}\"")),
                "{name} sources the user's file:\n{text}"
            );
            assert!(text.contains("else unset ZDOTDIR; fi"), "{name}");
            assert!(text.contains("ZDOTDIR=\"$_rosm2_shim\""), "{name}");
            let relogin = text.contains("typeset -U path");
            assert_eq!(relogin, *name == ".zlogin", "{name}");
        }
        let zlogin = &files[3].1;
        assert!(zlogin.contains(&format!("path=(${{(s.:.){CONTEXT_PATH_NAME}}} $path)")));
        assert!(zlogin.contains("export PATH\n"));
        assert!(zlogin.contains(&format!("unset {USER_ZDOTDIR_NAME} {CONTEXT_PATH_NAME}\n")));
    }

    /// The user's four startup files: each prepends a directory and marks
    /// that it ran; `.zshrc` fixes the prompt.
    fn user_files(directory: &Path) {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join(".zshenv"), "export ROSM2_T_ENV=1\n").unwrap();
        fs::write(
            directory.join(".zprofile"),
            "export PATH=\"/opt/evil/bin:$PATH\"\nexport ROSM2_T_PROFILE=1\n",
        )
        .unwrap();
        fs::write(
            directory.join(".zshrc"),
            "export PATH=\"/opt/evil/rc:$PATH\"\nexport ROSM2_T_RC=1\nPS1='%% '\n",
        )
        .unwrap();
        fs::write(directory.join(".zlogin"), "export ROSM2_T_LOGIN=1\n").unwrap();
    }

    /// The report line a started shell prints: the first four path entries,
    /// the positions of the profile's directories, the four markers, the
    /// visible ZDOTDIR, the two shim variables, how many of them `env`
    /// still exports and how many times /usr/bin is on the path.
    const REPORT: &[u8] = b"printf 'A=%s B=%d C=%d D=%s%s%s%s E=[%s] F=%s%s G=%d H=%d\\n' \
        \"${path[1]}:${path[2]}:${path[3]}:${path[4]}\" ${path[(I)/opt/evil/bin]} \
        ${path[(I)/opt/evil/rc]} \"$ROSM2_T_ENV\" \"$ROSM2_T_PROFILE\" \"$ROSM2_T_RC\" \
        \"$ROSM2_T_LOGIN\" \"$ZDOTDIR\" \"${ROSM2_CONTEXT_PATH-u}\" \"${ROSM2_USER_ZDOTDIR-u}\" \
        $(env | grep -c -E '^ROSM2_(CONTEXT_PATH|USER_ZDOTDIR)=') ${#${(M)path:#/usr/bin}}\r";

    fn login_zsh(root: &Path, home: &Path, user_zdotdir: Option<&Path>) -> String {
        let shim = root.join("zdotdir");
        write_zsh_shim(&shim).unwrap();
        let context_path = "/ctx/bin:/app/bin:/usr/bin:/bin".to_string();
        let mut environment = vec![
            ("HOME".to_string(), home.to_string_lossy().into_owned()),
            ("PATH".to_string(), context_path.clone()),
            (CONTEXT_PATH_NAME.to_string(), context_path),
            ("ZDOTDIR".to_string(), shim.to_string_lossy().into_owned()),
            ("TERM".to_string(), "xterm-256color".to_string()),
        ];
        if let Some(user) = user_zdotdir {
            environment.push((
                USER_ZDOTDIR_NAME.to_string(),
                user.to_string_lossy().into_owned(),
            ));
        }
        let pty = Pty::open(200, 24).unwrap();
        let replica = pty.replica_path().to_owned();
        let mut shell = attach_shell(
            &replica,
            Path::new("/bin/zsh"),
            &["-l".into()],
            root,
            &environment,
        )
        .unwrap();
        let session = Session::new(pty).unwrap();
        session.write(REPORT);
        let snapshot = wait_for(&session, |s| s.lines().iter().any(|l| l.starts_with("A=")));
        let report = snapshot
            .lines()
            .into_iter()
            .find(|l| l.starts_with("A="))
            .unwrap()
            .trim_end()
            .to_owned();
        session.write(b"exit\r");
        shell.wait().unwrap();
        report
    }

    fn fixture(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rosm2-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn check(report: &str, zdotdir: &str) {
        let fields: std::collections::BTreeMap<&str, &str> = report
            .split(' ')
            .filter_map(|field| field.split_once('='))
            .collect();
        assert_eq!(
            fields["A"], "/ctx/bin:/app/bin:/usr/bin:/bin",
            "the context is first on PATH: {report}"
        );
        let position = |key: &str| fields[key].parse::<usize>().unwrap();
        assert!(
            position("B") > 4,
            "the profile's directory stays, behind: {report}"
        );
        assert!(
            position("C") > 4,
            "the rc's directory stays, behind: {report}"
        );
        assert_eq!(fields["D"], "1111", "the four user files ran: {report}");
        assert_eq!(
            fields["E"],
            format!("[{zdotdir}]"),
            "ZDOTDIR restored: {report}"
        );
        assert_eq!(fields["F"], "uu", "the shim variables are unset: {report}");
        assert_eq!(fields["G"], "0", "no shim variable is exported: {report}");
        assert_eq!(fields["H"], "1", "/usr/bin is on the path once: {report}");
    }

    #[test]
    fn a_login_zsh_with_the_shim_keeps_the_context_first_on_path_after_the_user_profile() {
        let root = fixture("shim-home");
        let home = root.join("home");
        user_files(&home);
        let report = login_zsh(&root, &home, None);
        check(&report, "");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_login_zsh_with_the_shim_reads_the_user_zdotdir_and_restores_it() {
        let root = fixture("shim-zdotdir");
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        let user = root.join("user-zsh");
        user_files(&user);
        let report = login_zsh(&root, &home, Some(&user));
        check(&report, &user.to_string_lossy());
        fs::remove_dir_all(&root).unwrap();
    }
}
