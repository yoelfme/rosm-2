//! The console session of the Terminal tab (#100, ADR 0004): the
//! pseudo-terminal the window owns, the terminal state machine over its
//! primary, the grid snapshot the element paints, and the key encoding.
//! No GPUI in this module; it is tested without a window against a real
//! shell.
use alacritty_terminal::event::{Event, EventListener, VoidListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term, TermMode, viewport_to_point};
use alacritty_terminal::vte::{
    self,
    ansi::{Color, NamedColor, Processor, StdSyncHandler},
};
use rosm_workspace::CommandPreview;
use std::collections::BTreeMap;
use std::ffi::CStr;
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// The environment every console shell gets on top of the selected context:
/// the terminal type the grid implements and the program name.
pub const TERMINAL_ENVIRONMENT: [(&str, &str); 3] = [
    ("TERM", "xterm-256color"),
    ("COLORTERM", "truecolor"),
    ("TERM_PROGRAM", "rosm2-app"),
];

/// The native prompt Cmd-W and the title bar close button show while a
/// console session is starting, live or closing (#100).
pub const CLOSE_WINDOW_TITLE: &str = "Close the window with a live console session?";
pub const CLOSE_WINDOW_DETAIL: &str = "The shell receives a hangup and the session closes with the usual escalation. Its record stays.";
/// The prompt buttons: Cancel, then the closing action.
pub const CLOSE_WINDOW_BUTTONS: [&str; 2] = ["Cancel", "Close window"];
/// The button that closes the session, shown while it is starting or live.
pub const CLOSE_SESSION_ACTION: &str = "Close session";
/// The button that opens a session again once the shell has exited.
pub const NEW_SESSION_ACTION: &str = "New session";
/// The Terminal tab before any session, and after a refused open (#101):
/// the privacy statement of ADR 0004, that the session is recorded and a
/// typed secret may land in the record.
pub const CONSOLE_EMPTY_STATE: &str = "No console session. A session is recorded as a run record of kind console: everything the terminal shows is kept, so a secret typed into the shell may land in the record.";
/// The accessibility group of the terminal region and its status child.
pub const TERMINAL_GROUP_ID: &str = "terminal";
pub const TERMINAL_GROUP_LABEL: &str = "Terminal";
pub const CONSOLE_STATUS_ID: &str = "console-status";

/// The diagnostics and log lines of a session start and of its record
/// (#100, #101), with `{error}` or `{path}` standing for the detail that
/// `console_message` fills in. The development document lists each one.
pub const PTY_OPEN_FAILED: &str = "Cannot open a pseudo-terminal: {error}";
pub const TERMINAL_START_FAILED: &str = "Cannot start the terminal: {error}";
pub const ZSH_SHIM_WRITE_FAILED: &str = "Cannot write the zsh startup shim: {error}";
pub const RECORD_CREATE_FAILED: &str = "Cannot create the console record: {error}";
pub const RECORD_WRITE_FAILED: &str = "Console record write failed: {error}";
pub const RECORD_SYNC_FAILED: &str = "Console record not synced: {error}";
pub const CONSOLE_EVIDENCE_LINE: &str = "Console evidence: {path}";

/// One of the templates above with its placeholder, `{error}` or `{path}`,
/// replaced by `detail`.
pub fn console_message(template: &str, detail: impl std::fmt::Display) -> String {
    let detail = detail.to_string();
    template
        .replace("{error}", &detail)
        .replace("{path}", &detail)
}

/// The terminal typography role of DESIGN.md (#96): the bundled Source
/// Code Pro, 12 units on a line height of 1.5, ligatures off, bold at
/// weight 500 and never a bright color.
pub const TERMINAL_FONT_SIZE: f32 = 12.;
pub const TERMINAL_LINE_HEIGHT: f32 = 18.;
pub const TERMINAL_BOLD_WEIGHT: u16 = 500;

/// The names a console shell inherits from the window's own environment:
/// who the user is, where home is, the locale and the temporary directory.
/// Paths and ROS names never come from the window; they come from the
/// selected context.
pub const INHERITED_NAMES: [&str; 9] = [
    "HOME", "USER", "LOGNAME", "SHELL", "LANG", "LC_ALL", "LC_CTYPE", "TMPDIR", "TZ",
];

/// The login shell when the window has no `SHELL`.
pub const DEFAULT_SHELL: &str = "/bin/zsh";

/// The refusal of an install when `pixi` is not on the login path (#121).
pub const PIXI_NOT_FOUND: &str = "pixi not found on the path";

/// The longest a login shell may take to print its `PATH` (#121). The
/// lookup runs on the backend thread, headless, so a profile that blocks is
/// killed at the deadline and counts as no path, never as a stalled window.
pub const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(5);

/// The `PATH` of the person's login shell (#121): `SHELL` from `inherited`,
/// else `DEFAULT_SHELL`, run as an interactive login shell so the profile
/// files that add `~/.pixi/bin` are read, printing its `PATH` as the last
/// line. None when the shell cannot run, prints nothing, or does not finish
/// within `LOGIN_SHELL_TIMEOUT`.
pub fn login_path(inherited: impl Iterator<Item = (String, String)>) -> Option<String> {
    login_path_within(inherited, LOGIN_SHELL_TIMEOUT)
}

/// `login_path` with an explicit deadline.
pub fn login_path_within(
    inherited: impl Iterator<Item = (String, String)>,
    timeout: Duration,
) -> Option<String> {
    let inherited: BTreeMap<String, String> = inherited.collect();
    let shell = inherited
        .get("SHELL")
        .filter(|shell| !shell.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_SHELL));
    let mut child = std::process::Command::new(shell)
        .args(["-l", "-i", "-c", "printf '%s\\n' \"$PATH\""])
        .env_clear()
        .envs(
            inherited
                .iter()
                .filter(|(name, _)| INHERITED_NAMES.contains(&name.as_str())),
        )
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    // The pipe is read on its own thread, so a profile that blocks, or a
    // process it left holding stdout, cannot hold the caller past the deadline.
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = io::Read::read_to_string(&mut stdout, &mut text);
        let _ = sender.send(text);
    });
    let text = receiver.recv_timeout(timeout).ok();
    let _ = child.kill();
    let _ = child.wait();
    text?
        .lines()
        .next_back()
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
}

/// The first regular file named `name` in the folders of `path`, as a shell
/// would find it.
pub fn find_on_path(path: &str, name: &str) -> Option<PathBuf> {
    path.split(':')
        .filter(|folder| !folder.is_empty())
        .map(|folder| Path::new(folder).join(name))
        .find(|candidate| candidate.is_file())
}

/// The zsh startup shim (#94): a login zsh runs `/etc/zprofile`, which on
/// macOS runs `path_helper` and moves the selected context behind
/// `/usr/local/bin` and `/opt/homebrew/bin`. The shim is a `ZDOTDIR` whose
/// four startup files source the user's own files and, last, put the
/// context first on `PATH` again. The directory is constant: the session
/// values ride in the two variables.
pub const ZSH_SHIM_DIRECTORY: &str = "zdotdir";
/// The context `PATH` the shim puts back in front after the profile.
pub const CONTEXT_PATH_NAME: &str = "ROSM2_CONTEXT_PATH";
/// The user's own `ZDOTDIR`, restored by the shim, when they had one.
pub const USER_ZDOTDIR_NAME: &str = "ROSM2_USER_ZDOTDIR";
/// The four startup files of a login zsh, in the order zsh reads them.
pub const ZSH_SHIM_FILES: [&str; 4] = [".zshenv", ".zprofile", ".zshrc", ".zlogin"];

/// The content of the shim files, by name. Each sources the user's file of
/// the same name with the user's `ZDOTDIR` in place, then points `ZDOTDIR`
/// at the shim again for the next file. `.zlogin`, the last file, prepends
/// the context path to whatever the profile left, removes the duplicates,
/// restores the user's `ZDOTDIR` and drops the two shim variables.
pub fn zsh_shim() -> [(&'static str, String); 4] {
    ZSH_SHIM_FILES.map(|name| {
        let mut text = format!(
            "# ROSM-2 console session shim: the user's {name}, then the shim again.\n\
             _rosm2_shim=\"$ZDOTDIR\"\n\
             if [[ -n \"${USER_ZDOTDIR_NAME}\" ]]; then ZDOTDIR=\"${USER_ZDOTDIR_NAME}\"; else unset ZDOTDIR; fi\n\
             if [[ -r \"${{ZDOTDIR:-$HOME}}/{name}\" ]]; then source \"${{ZDOTDIR:-$HOME}}/{name}\"; fi\n\
             ZDOTDIR=\"$_rosm2_shim\"\n\
             unset _rosm2_shim\n"
        );
        if name == ".zlogin" {
            text.push_str(&format!(
                "# The selected context stays first on PATH after the profile (#94).\n\
                 path=(${{(s.:.){CONTEXT_PATH_NAME}}} $path)\n\
                 typeset -U path\n\
                 export PATH\n\
                 if [[ -n \"${USER_ZDOTDIR_NAME}\" ]]; then export ZDOTDIR=\"${USER_ZDOTDIR_NAME}\"; else unset ZDOTDIR; fi\n\
                 unset {USER_ZDOTDIR_NAME} {CONTEXT_PATH_NAME}\n"
            ));
        }
        (name, text)
    })
}

/// Write the shim into `directory`, creating it. The files are rewritten
/// on every call, so an edited or stale shim never survives.
pub fn write_zsh_shim(directory: &Path) -> io::Result<()> {
    std::fs::create_dir_all(directory)?;
    for (name, text) in zsh_shim() {
        std::fs::write(directory.join(name), text)?;
    }
    Ok(())
}

/// True when `shell` is zsh, the shell the shim is for.
pub fn is_zsh(shell: &Path) -> bool {
    shell.file_name().is_some_and(|name| name == "zsh")
}

/// The command a console session runs: the user's login shell (`SHELL`, or
/// `/bin/zsh`) as a login shell in the workspace root, with the inherited
/// names, then the selected context on top, the terminal names, the
/// command line's directory first on `PATH`, `ROSM2_SELECTION` for `rosm2`
/// and `ROS_LOG_DIR` under the console record (#100, ADR 0004). For zsh,
/// `ZDOTDIR` names the shim under `shim_root` (`zsh_shim`), with the
/// context path in `ROSM2_CONTEXT_PATH` and the user's own `ZDOTDIR` in
/// `ROSM2_USER_ZDOTDIR`; another shell gets no shim and its profile's
/// `PATH` stands.
pub fn shell_command(
    context: &BTreeMap<String, String>,
    inherited: impl Iterator<Item = (String, String)>,
    command_line_directory: Option<&Path>,
    selection: Option<&Path>,
    workspace_root: &Path,
    evidence: &Path,
    shim_root: &Path,
) -> CommandPreview {
    let inherited: BTreeMap<String, String> = inherited.collect();
    let user_zdotdir = inherited
        .get("ZDOTDIR")
        .filter(|value| !value.is_empty())
        .cloned();
    let mut environment: BTreeMap<String, String> = inherited
        .into_iter()
        .filter(|(name, _)| INHERITED_NAMES.contains(&name.as_str()))
        .collect();
    let shell = environment
        .get("SHELL")
        .filter(|shell| !shell.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_SHELL));
    environment.extend(context.iter().map(|(k, v)| (k.clone(), v.clone())));
    for (name, value) in TERMINAL_ENVIRONMENT {
        environment.insert(name.into(), value.into());
    }
    if let Some(directory) = command_line_directory {
        let path = environment.get("PATH").cloned().unwrap_or_default();
        environment.insert(
            "PATH".into(),
            if path.is_empty() {
                directory.to_string_lossy().into_owned()
            } else {
                format!("{}:{path}", directory.to_string_lossy())
            },
        );
    }
    if let Some(selection) = selection {
        environment.insert(
            "ROSM2_SELECTION".into(),
            selection.to_string_lossy().into_owned(),
        );
    }
    environment.insert(
        "ROS_LOG_DIR".into(),
        evidence.join("ros-logs").to_string_lossy().into_owned(),
    );
    if is_zsh(&shell) {
        let context_path = environment.get("PATH").cloned().unwrap_or_default();
        environment.insert(CONTEXT_PATH_NAME.into(), context_path);
        environment.insert(
            "ZDOTDIR".into(),
            shim_root
                .join(ZSH_SHIM_DIRECTORY)
                .to_string_lossy()
                .into_owned(),
        );
        if let Some(user_zdotdir) = user_zdotdir {
            environment.insert(USER_ZDOTDIR_NAME.into(), user_zdotdir);
        }
    }
    CommandPreview {
        executable: shell,
        args: vec!["-l".into()],
        cwd: workspace_root.to_owned(),
        environment,
    }
}

/// A pseudo-terminal pair. The window keeps the primary; the replica path
/// goes to the launcher under the supervisor, which opens it as the shell's
/// controlling terminal. The replica descriptor is held open here too, so
/// the primary stays readable until the session is dropped.
pub struct Pty {
    primary: OwnedFd,
    replica: OwnedFd,
    replica_path: PathBuf,
    columns: usize,
    rows: usize,
}

fn errno() -> io::Error {
    io::Error::last_os_error()
}

impl Pty {
    /// Open a new pair sized `columns` x `rows`. Both descriptors are
    /// close-on-exec, so a supervisor spawned later never inherits them.
    pub fn open(columns: usize, rows: usize) -> io::Result<Pty> {
        let columns = columns.max(2);
        let rows = rows.max(1);
        let mut primary = -1;
        let mut replica = -1;
        let mut name = [0 as libc::c_char; 128];
        let mut size = libc::winsize {
            ws_row: rows as u16,
            ws_col: columns as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: the out-pointers are valid for the call; `name` is large
        // enough for a `/dev/ttysNNN` path and is read as a C string after.
        let opened = unsafe {
            libc::openpty(
                &mut primary,
                &mut replica,
                name.as_mut_ptr(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if opened != 0 {
            return Err(errno());
        }
        // SAFETY: openpty returned two descriptors this process owns.
        let (primary, replica) =
            unsafe { (OwnedFd::from_raw_fd(primary), OwnedFd::from_raw_fd(replica)) };
        for fd in [&primary, &replica] {
            // SAFETY: a plain fcntl on an owned descriptor.
            if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
                return Err(errno());
            }
        }
        // SAFETY: openpty wrote a NUL-terminated path into `name`.
        let replica_path = unsafe { CStr::from_ptr(name.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        if replica_path.is_empty() {
            return Err(io::Error::other("openpty gave no replica path"));
        }
        Ok(Pty {
            primary,
            replica,
            replica_path: PathBuf::from(replica_path),
            columns,
            rows,
        })
    }
    /// The replica device path, `/dev/ttysNNN`.
    pub fn replica_path(&self) -> &Path {
        &self.replica_path
    }
}

/// Attach `program` to the replica at `path` as a new session leader whose
/// controlling terminal is that replica, with the given environment only and
/// `cwd` as working directory. This is the shape of the launcher worker
/// under the supervisor; the windowless tests use it directly.
pub fn attach_shell(
    path: &Path,
    program: &Path,
    args: &[String],
    cwd: &Path,
    environment: &[(String, String)],
) -> io::Result<Child> {
    let replica = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(path)?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .envs(environment.iter().cloned())
        .stdin(Stdio::from(replica.try_clone()?))
        .stdout(Stdio::from(replica.try_clone()?))
        .stderr(Stdio::from(replica));
    // SAFETY: only async-signal-safe calls run after fork: setsid and one
    // ioctl on the already-duplicated standard input.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn()
}

/// The first line of a console session (#156): the context the shell gets,
/// the runtime prefix, `ROS_DOMAIN_ID` and the overlays.
pub fn context_notice(runtime_prefix: &Path, domain: u16, overlays: &[PathBuf]) -> String {
    let overlays = if overlays.is_empty() {
        "no overlay".to_owned()
    } else {
        overlays
            .iter()
            .map(|o| format!("overlay {}", o.display()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "sourced: {}, ROS_DOMAIN_ID={domain}, {overlays}",
        runtime_prefix.display()
    )
}

/// Print `notice` in muted text (`ansi-8`) on the session's replica, before
/// the shell starts, so it is the session's first line and in its record.
pub fn print_notice(replica: &Path, notice: &str) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(replica)?
        .write_all(format!("\x1b[90m{notice}\x1b[0m\r\n").as_bytes())
}

/// One cell color as the element paints it: the default foreground or
/// background of the terminal tokens, one of the sixteen `ansi-N` tokens, or
/// a color the shell requested as sent (256-color cube or truecolor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellColor {
    Foreground,
    Background,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

/// The painted color of a cell color: a default or an `ansi-N` slot of the
/// terminal token group, or the requested color as sent.
pub fn cell_rgb(color: CellColor) -> u32 {
    match color {
        CellColor::Foreground => crate::tokens::terminal("terminal-text"),
        CellColor::Background => crate::tokens::terminal("terminal-background"),
        CellColor::Ansi(index) => crate::tokens::terminal(&format!("ansi-{index}")),
        CellColor::Rgb(r, g, b) => ((r as u32) << 16) | ((g as u32) << 8) | b as u32,
    }
}

/// The color of a 256-color index at or above 16: the 6x6x6 cube, then the
/// grayscale ramp, as xterm defines them.
pub fn indexed_rgb(index: u8) -> (u8, u8, u8) {
    if index < 16 {
        return (0, 0, 0);
    }
    if index >= 232 {
        let level = 8 + 10 * (index - 232);
        return (level, level, level);
    }
    let value = index - 16;
    let component = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
    (
        component(value / 36),
        component((value % 36) / 6),
        component(value % 6),
    )
}

/// The painted color for a terminal color; `foreground` says which default
/// a default color stands for.
fn cell_color(color: Color, foreground: bool) -> CellColor {
    let default = if foreground {
        CellColor::Foreground
    } else {
        CellColor::Background
    };
    match color {
        Color::Named(named) => match named {
            NamedColor::Black | NamedColor::DimBlack => CellColor::Ansi(0),
            NamedColor::Red | NamedColor::DimRed => CellColor::Ansi(1),
            NamedColor::Green | NamedColor::DimGreen => CellColor::Ansi(2),
            NamedColor::Yellow | NamedColor::DimYellow => CellColor::Ansi(3),
            NamedColor::Blue | NamedColor::DimBlue => CellColor::Ansi(4),
            NamedColor::Magenta | NamedColor::DimMagenta => CellColor::Ansi(5),
            NamedColor::Cyan | NamedColor::DimCyan => CellColor::Ansi(6),
            NamedColor::White | NamedColor::DimWhite => CellColor::Ansi(7),
            NamedColor::BrightBlack => CellColor::Ansi(8),
            NamedColor::BrightRed => CellColor::Ansi(9),
            NamedColor::BrightGreen => CellColor::Ansi(10),
            NamedColor::BrightYellow => CellColor::Ansi(11),
            NamedColor::BrightBlue => CellColor::Ansi(12),
            NamedColor::BrightMagenta => CellColor::Ansi(13),
            NamedColor::BrightCyan => CellColor::Ansi(14),
            NamedColor::BrightWhite => CellColor::Ansi(15),
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => {
                CellColor::Foreground
            }
            NamedColor::Background => CellColor::Background,
            NamedColor::Cursor => default,
        },
        Color::Indexed(index) if index < 16 => CellColor::Ansi(index),
        Color::Indexed(index) => {
            let (r, g, b) = indexed_rgb(index);
            CellColor::Rgb(r, g, b)
        }
        Color::Spec(rgb) => CellColor::Rgb(rgb.r, rgb.g, rgb.b),
    }
}

/// One painted cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub c: char,
    pub fg: CellColor,
    pub bg: CellColor,
    pub bold: bool,
    /// True while the cell is inside the selection (#102): the element
    /// paints the `terminal-selection` fill behind it and keeps its colors.
    pub selected: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            c: ' ',
            fg: CellColor::Foreground,
            bg: CellColor::Background,
            bold: false,
            selected: false,
        }
    }
}

/// A plain copy of the visible screen. The element renders this and never
/// touches the terminal lock directly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// `rows` rows of `columns` cells; a wide character occupies its first
    /// cell and its spacer is a blank.
    pub cells: Vec<Vec<Cell>>,
    /// Cursor as (column, row) in cells of the visible screen.
    pub cursor: (usize, usize),
    pub cursor_visible: bool,
    /// True when the program asked for application cursor keys (SS3 arrows).
    pub app_cursor: bool,
    pub columns: usize,
    pub rows: usize,
    /// How many lines of history the view is scrolled up by.
    pub display_offset: usize,
    /// The selected text as plain text, when a selection exists (#102).
    /// Selected cells carry `selected` in `cells`.
    pub selected_text: Option<String>,
    /// True while the shell has bracketed paste on (DECSET 2004).
    pub bracketed_paste: bool,
}

impl Snapshot {
    fn from_term<T>(term: &Term<T>) -> Snapshot {
        let columns = term.columns();
        let rows = term.screen_lines();
        let grid = term.grid();
        let display_offset = grid.display_offset();
        let selection = term
            .selection
            .as_ref()
            .filter(|selection| !selection.is_empty())
            .and_then(|selection| selection.to_range(term));
        let mut cells = vec![vec![Cell::default(); columns]; rows];
        for indexed in grid.display_iter() {
            let row = indexed.point.line.0 + display_offset as i32;
            if row < 0 || row as usize >= rows {
                continue;
            }
            let column = indexed.point.column.0;
            if column >= columns {
                continue;
            }
            let cell = &indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let c = if cell.c == '\0' || cell.flags.contains(Flags::HIDDEN) {
                ' '
            } else {
                cell.c
            };
            let (mut fg, mut bg) = (cell_color(cell.fg, true), cell_color(cell.bg, false));
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            cells[row as usize][column] = Cell {
                c,
                fg,
                bg,
                bold: cell.flags.intersects(Flags::BOLD),
                selected: selection.is_some_and(|range| range.contains(indexed.point)),
            };
        }
        let cursor_point = grid.cursor.point;
        let cursor_row = (cursor_point.line.0 + display_offset as i32).max(0) as usize;
        let mode = term.mode();
        Snapshot {
            cells,
            cursor: (cursor_point.column.0, cursor_row),
            cursor_visible: mode.contains(TermMode::SHOW_CURSOR) && display_offset == 0,
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            columns,
            rows,
            display_offset,
            selected_text: selection.and_then(|_| term.selection_to_string()),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
        }
    }
    /// One string per screen row, `columns` chars wide.
    pub fn lines(&self) -> Vec<String> {
        self.cells
            .iter()
            .map(|row| row.iter().map(|cell| cell.c).collect())
            .collect()
    }
    /// The screen as one string with trailing spaces removed, for tests
    /// and diagnostics.
    pub fn text(&self) -> String {
        self.lines()
            .iter()
            .map(|l| l.trim_end())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A terminal screen without a pseudo-terminal: the state machine the
/// bytes of a shell drive, its selection and its snapshot (#102). The
/// session of the Terminal tab is one of these over the primary; the pure
/// tests feed it bytes directly.
pub struct Screen<L: EventListener = VoidListener> {
    term: Term<L>,
    processor: Processor<StdSyncHandler>,
}

impl Screen<VoidListener> {
    /// A screen of `columns` x `rows` cells that reports to nobody.
    pub fn new(columns: usize, rows: usize) -> Screen {
        Screen::with_listener(columns, rows, VoidListener)
    }
}

impl<L: EventListener> Screen<L> {
    fn with_listener(columns: usize, rows: usize, listener: L) -> Screen<L> {
        Screen {
            term: Term::new(Config::default(), &TermSize::new(columns, rows), listener),
            processor: Processor::new(),
        }
    }
    /// Feed bytes the shell wrote through the state machine.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.processor.advance(&mut self.term, bytes);
    }
    /// Copy the visible screen.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::from_term(&self.term)
    }
    /// Resize the grid. Returns true when the size changed.
    pub fn resize(&mut self, columns: usize, rows: usize) -> bool {
        if columns == self.term.columns() && rows == self.term.screen_lines() {
            return false;
        }
        self.term.resize(TermSize::new(columns, rows));
        true
    }
    /// Scroll the view by `lines`: positive into history, negative back.
    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }
    /// The grid point of a visible cell, clamped to the screen.
    fn point(&self, column: usize, row: usize) -> Point {
        let column = column.min(self.term.columns().saturating_sub(1));
        let row = row.min(self.term.screen_lines().saturating_sub(1));
        viewport_to_point(
            self.term.grid().display_offset(),
            Point::new(row, Column(column)),
        )
    }
    /// Start a selection at a visible cell, following the alacritty
    /// selection model: `right_half` says which half of the cell the pointer
    /// is in, and `word` (a double click) expands to the word around it.
    pub fn begin_selection(&mut self, column: usize, row: usize, right_half: bool, word: bool) {
        let kind = if word {
            SelectionType::Semantic
        } else {
            SelectionType::Simple
        };
        let point = self.point(column, row);
        self.term.selection = Some(Selection::new(kind, point, side(right_half)));
    }
    /// Move the end of the selection to a visible cell.
    pub fn extend_selection(&mut self, column: usize, row: usize, right_half: bool) {
        let point = self.point(column, row);
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side(right_half));
        }
    }
    /// Finish the selection: one that covers nothing is dropped.
    pub fn end_selection(&mut self) {
        if self
            .term
            .selection
            .as_ref()
            .is_some_and(Selection::is_empty)
        {
            self.term.selection = None;
        }
    }
    pub fn clear_selection(&mut self) {
        self.term.selection = None;
    }
    /// The selected text as plain text.
    pub fn selected_text(&self) -> Option<String> {
        self.term
            .selection
            .as_ref()
            .filter(|selection| !selection.is_empty())
            .and_then(|_| self.term.selection_to_string())
    }
    /// The bytes a paste of `text` sends to the shell, bracketed when the
    /// shell asked for it.
    pub fn paste_bytes(&self, text: &str) -> Vec<u8> {
        paste_bytes(text, self.term.mode().contains(TermMode::BRACKETED_PASTE))
    }
}

fn side(right_half: bool) -> Side {
    if right_half { Side::Right } else { Side::Left }
}

/// Receives events from the terminal state machine. A screen change wakes
/// the window through the channel; a reply the terminal owes the shell (a
/// cursor position report, for example) is written back to the primary.
#[derive(Clone)]
struct Listener {
    wake: async_channel::Sender<()>,
    primary: Arc<File>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup | Event::MouseCursorDirty => {
                let _ = self.wake.try_send(());
            }
            Event::PtyWrite(text) => {
                let _ = (&*self.primary).write_all(text.as_bytes());
            }
            // Title, bell, clipboard and color requests are dropped.
            _ => {}
        }
    }
}

/// A live console session: the terminal state over the primary of a `Pty`.
/// The shell is attached by the launcher, never spawned here.
pub struct Session {
    term: Arc<FairMutex<Screen<Listener>>>,
    primary: Arc<File>,
    _replica: OwnedFd,
    stop: Arc<AtomicBool>,
    eof: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
    wake: async_channel::Receiver<()>,
    /// The recorded output, handed out once by `take_output` (#101). Until
    /// it is taken the reader records nothing, so an untaken session never
    /// grows a queue.
    output: Option<async_channel::Receiver<OutputChunk>>,
    recording: Arc<AtomicBool>,
}

impl Session {
    /// Start reading the primary of `pty` into a terminal of its size.
    pub fn new(pty: Pty) -> io::Result<Session> {
        let Pty {
            primary,
            replica,
            columns,
            rows,
            ..
        } = pty;
        let primary = Arc::new(File::from(primary));
        let (sender, wake) = async_channel::bounded(1);
        let listener = Listener {
            wake: sender.clone(),
            primary: primary.clone(),
        };
        let term = Arc::new(FairMutex::new(Screen::with_listener(
            columns, rows, listener,
        )));
        let stop = Arc::new(AtomicBool::new(false));
        let eof = Arc::new(AtomicBool::new(false));
        let recording = Arc::new(AtomicBool::new(false));
        let (output_sender, output) = async_channel::unbounded();
        let reader = {
            let term = term.clone();
            let primary = primary.clone();
            let stop = stop.clone();
            let eof = eof.clone();
            let recording = recording.clone();
            std::thread::Builder::new()
                .name("console-reader".into())
                .spawn(move || {
                    let record = Record {
                        chunks: output_sender,
                        recording,
                    };
                    read_primary(&primary, &term, &stop, &sender, &record);
                    eof.store(true, Ordering::Release);
                    let _ = sender.try_send(());
                })?
        };
        Ok(Session {
            term,
            primary,
            _replica: replica,
            stop,
            eof,
            reader: Some(reader),
            wake,
            output: Some(output),
            recording,
        })
    }
    /// The recorded output: every read of the primary from here on, as a
    /// chunk stamped with its `CLOCK_MONOTONIC` read time, on a channel the
    /// record writer drains. Given once; the second call gives `None` (#101).
    pub fn take_output(&mut self) -> Option<async_channel::Receiver<OutputChunk>> {
        let output = self.output.take()?;
        self.recording.store(true, Ordering::Release);
        Some(output)
    }
    /// The channel a screen change is signalled on. The window awaits it on
    /// a background task; one pending signal covers any number of changes.
    pub fn wake(&self) -> async_channel::Receiver<()> {
        self.wake.clone()
    }
    /// Send raw bytes to the shell.
    pub fn write(&self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let _ = (&*self.primary).write_all(bytes);
    }
    /// Resize the grid and tell the shell through the terminal. Returns true
    /// when the size changed.
    pub fn resize(&self, columns: usize, rows: usize, cell_width: u16, cell_height: u16) -> bool {
        let columns = columns.max(2);
        let rows = rows.max(1);
        if !self.term.lock().resize(columns, rows) {
            return false;
        }
        let size = libc::winsize {
            ws_row: rows as u16,
            ws_col: columns as u16,
            ws_xpixel: cell_width.saturating_mul(columns as u16),
            ws_ypixel: cell_height.saturating_mul(rows as u16),
        };
        // SAFETY: a TIOCSWINSZ ioctl with a valid winsize on the owned primary.
        unsafe {
            libc::ioctl(self.primary.as_raw_fd(), libc::TIOCSWINSZ as _, &size);
        }
        let _ = self.wake.try_recv();
        true
    }
    /// Scroll the view by `lines`: positive into history, negative back.
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll(lines);
    }
    /// Copy the visible screen out of the terminal lock.
    pub fn snapshot(&self) -> Snapshot {
        self.term.lock().snapshot()
    }
    /// Start a selection at a visible cell (#102); see `Screen`.
    pub fn begin_selection(&self, column: usize, row: usize, right_half: bool, word: bool) {
        self.term
            .lock()
            .begin_selection(column, row, right_half, word);
    }
    pub fn extend_selection(&self, column: usize, row: usize, right_half: bool) {
        self.term.lock().extend_selection(column, row, right_half);
    }
    pub fn end_selection(&self) {
        self.term.lock().end_selection();
    }
    pub fn clear_selection(&self) {
        self.term.lock().clear_selection();
    }
    /// The selected text as plain text.
    pub fn selected_text(&self) -> Option<String> {
        self.term.lock().selected_text()
    }
    /// Send pasted text to the shell, bracketed when the shell asked for it.
    pub fn paste(&self, text: &str) {
        let bytes = self.term.lock().paste_bytes(text);
        self.write(&bytes);
    }
    /// True once the primary reached its end: every replica closed.
    pub fn eof(&self) -> bool {
        self.eof.load(Ordering::Acquire)
    }
    /// Stop the reader thread. The descriptors close on drop.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// The reader's end of the recording: chunks go out while `recording` is
/// set, and a closed channel (the writer is gone) drops them.
struct Record {
    chunks: async_channel::Sender<OutputChunk>,
    recording: Arc<AtomicBool>,
}

/// Read the primary until it ends or `stop` is set, feeding every chunk
/// through the terminal state machine and signalling the window after each.
/// `select` with a short timeout lets the stop flag end the thread; `poll`
/// is not usable with a terminal device on macOS.
fn read_primary(
    primary: &File,
    term: &FairMutex<Screen<Listener>>,
    stop: &AtomicBool,
    wake: &async_channel::Sender<()>,
    record: &Record,
) {
    let fd = primary.as_raw_fd();
    let mut bytes = [0u8; 64 * 1024];
    while !stop.load(Ordering::Acquire) {
        // SAFETY: fd_set and timeval are plain C structures initialised here;
        // `fd` is a live descriptor this session owns.
        let ready = unsafe {
            let mut set: libc::fd_set = std::mem::zeroed();
            libc::FD_ZERO(&mut set);
            libc::FD_SET(fd, &mut set);
            let mut timeout = libc::timeval {
                tv_sec: 0,
                tv_usec: 50_000,
            };
            libc::select(
                fd + 1,
                &mut set,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut timeout,
            )
        };
        if ready < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if ready == 0 {
            continue;
        }
        // SAFETY: the buffer is valid for its length and `fd` is readable.
        let count = unsafe { libc::read(fd, bytes.as_mut_ptr().cast(), bytes.len()) };
        if count < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if count == 0 {
            return;
        }
        let monotonic_ns = monotonic_ns();
        term.lock().feed(&bytes[..count as usize]);
        if record.recording.load(Ordering::Acquire) {
            let _ = record.chunks.try_send(OutputChunk {
                monotonic_ns,
                bytes: bytes[..count as usize].to_vec(),
            });
        }
        let _ = wake.try_send(());
    }
}

/// The raw output of a console session inside its record folder (#101).
pub const CONSOLE_LOG_FILE: &str = "console.log";
/// The index of the raw output: one JSON line per read with the sequence,
/// the offset and length in the log and the `CLOCK_MONOTONIC` time the
/// read completed, the shape of the worker stream index.
pub const CONSOLE_INDEX_FILE: &str = "console.index.jsonl";

/// One read of the terminal primary, stamped when the read completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChunk {
    pub monotonic_ns: u64,
    pub bytes: Vec<u8>,
}

/// One line of the output index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexEntry {
    pub sequence: u64,
    pub offset: u64,
    pub length: u64,
    pub monotonic_ns: u64,
}

impl IndexEntry {
    /// The entry as its index line, newline included.
    pub fn line(&self) -> String {
        let mut line = serde_json::to_string(self).expect("four integers serialize");
        line.push('\n');
        line
    }
    /// The entry of one index line, or `None` for a line that is not one.
    pub fn parse(line: &str) -> Option<IndexEntry> {
        serde_json::from_str(line).ok()
    }
}

/// `CLOCK_MONOTONIC` in nanoseconds, the clock of the output index.
pub fn monotonic_ns() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a valid out-pointer for clock_gettime.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time);
    }
    (time.tv_sec as u64) * 1_000_000_000 + time.tv_nsec as u64
}

/// Writes the raw output and its index into a record folder. Both files
/// are created once; a folder that holds them already is refused. Nothing
/// is synced per chunk; `finish` syncs both files.
pub struct Recorder {
    log: File,
    index: File,
    sequence: u64,
    offset: u64,
}

impl Recorder {
    pub fn create(folder: &Path) -> io::Result<Recorder> {
        let create = |name: &str| {
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(folder.join(name))
        };
        Ok(Recorder {
            log: create(CONSOLE_LOG_FILE)?,
            index: create(CONSOLE_INDEX_FILE)?,
            sequence: 0,
            offset: 0,
        })
    }
    /// Append one read: its bytes to the log, then its entry to the index.
    /// An empty read is not recorded.
    pub fn append(&mut self, chunk: &OutputChunk) -> io::Result<()> {
        if chunk.bytes.is_empty() {
            return Ok(());
        }
        self.log.write_all(&chunk.bytes)?;
        let entry = IndexEntry {
            sequence: self.sequence,
            offset: self.offset,
            length: chunk.bytes.len() as u64,
            monotonic_ns: chunk.monotonic_ns,
        };
        self.index.write_all(entry.line().as_bytes())?;
        self.sequence += 1;
        self.offset += chunk.bytes.len() as u64;
        Ok(())
    }
    /// Sync both files. The recorder is consumed; the record is closed.
    pub fn finish(self) -> io::Result<()> {
        self.log.sync_all()?;
        self.index.sync_all()
    }
}

/// The plain text of recorded terminal output: every escape sequence
/// (CSI, OSC, DCS and the two-byte forms) is dropped, line feeds and tabs
/// are kept, and every other control, the carriage return included, is
/// dropped. The bytes go through the same `vte` parser the grid uses, so
/// what the preview keeps is exactly what the grid would have printed. A
/// byte that is not UTF-8 is replaced, never dropped (#101).
pub fn strip_escapes(bytes: &[u8]) -> String {
    struct Text(String);
    impl vte::Perform for Text {
        fn print(&mut self, c: char) {
            // DEL reaches `print`; it is a control like the others.
            if c != '\x7f' {
                self.0.push(c);
            }
        }
        fn execute(&mut self, byte: u8) {
            if byte == b'\n' || byte == b'\t' {
                self.0.push(byte as char);
            }
        }
    }
    let mut text = Text(String::with_capacity(bytes.len()));
    vte::Parser::new().advance(&mut text, bytes);
    text.0
}

/// The status of the terminal while a selection exists (#102), with `{n}`
/// standing for the count of selected characters.
pub const SELECTION_STATUS: &str = "{n} characters selected";

/// The status line and accessibility status child while `selected_text` is
/// selected.
pub fn selection_status(selected_text: &str) -> String {
    SELECTION_STATUS.replace("{n}", &selected_text.chars().count().to_string())
}

/// The cell under a pointer at (`x`, `y`) pixels from the grid origin, and
/// whether the pointer is in the right half of that cell, which the
/// selection model takes as the side of the cell. Points before the origin
/// map to the first cell.
pub fn cell_at(x: f32, y: f32, cell_width: f32, cell_height: f32) -> (usize, usize, bool) {
    let columns = (x / cell_width).max(0.);
    let column = columns.floor();
    let row = (y / cell_height).max(0.).floor();
    (column as usize, row as usize, columns - column >= 0.5)
}

/// The bracketed paste frame, from the xterm control sequences reference
/// (DECSET 2004): `CSI 200 ~` before the pasted text and `CSI 201 ~` after.
pub const PASTE_BEGIN: &[u8] = b"\x1b[200~";
pub const PASTE_END: &[u8] = b"\x1b[201~";

/// The bytes a paste of `text` sends to the shell (#102). With bracketed
/// paste on, the text goes between the two frame markers with every escape
/// character dropped, so the text cannot end its own frame. Without it,
/// each line end becomes a carriage return, as if typed.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        let mut bytes = PASTE_BEGIN.to_vec();
        bytes.extend(text.bytes().filter(|byte| *byte != 0x1b));
        bytes.extend_from_slice(PASTE_END);
        bytes
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// Translate one key press into the bytes a terminal sends, following the
/// xterm control sequences reference. `key` is the GPUI key name ("a",
/// "enter", "left"), `key_char` the printable text of the press when there
/// is one. `app_cursor` selects the SS3 form of the cursor keys that
/// full-screen programs request (DECCKM). Returns `None` for a key with no
/// sequence, which the window then leaves alone.
pub fn encode_key(
    key: &str,
    key_char: Option<&str>,
    control: bool,
    alt: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let cursor = |letter: u8| -> Vec<u8> {
        // CSI A-D normally, SS3 A-D in application cursor mode.
        if app_cursor {
            vec![0x1b, b'O', letter]
        } else {
            vec![0x1b, b'[', letter]
        }
    };
    let mut bytes = match key {
        "enter" => vec![b'\r'],
        // Backspace sends DEL, the xterm default (backarrowKey false).
        "backspace" => vec![0x7f],
        "delete" => b"\x1b[3~".to_vec(),
        "tab" => vec![b'\t'],
        "escape" => vec![0x1b],
        "up" => cursor(b'A'),
        "down" => cursor(b'B'),
        "right" => cursor(b'C'),
        "left" => cursor(b'D'),
        "home" => b"\x1b[H".to_vec(),
        "end" => b"\x1b[F".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "space" if control => vec![0],
        _ if control => {
            // The C0 controls: the letter with bits 6 and 7 cleared, and the
            // five punctuation controls ESC, FS, GS, RS and US.
            let c = key.chars().next()?;
            match c.to_ascii_lowercase() {
                'a'..='z' => vec![(c.to_ascii_lowercase() as u8) & 0x1f],
                '[' => vec![0x1b],
                '\\' => vec![0x1c],
                ']' => vec![0x1d],
                '^' => vec![0x1e],
                '_' => vec![0x1f],
                _ => return None,
            }
        }
        _ => {
            let text = key_char?;
            if text.is_empty() {
                return None;
            }
            text.as_bytes().to_vec()
        }
    };
    if alt {
        // Alt as meta: ESC before the key's own bytes (eightBitInput false).
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}
