# Terminal emulation in GPUI 0.2.2

Research date: 2026-10-20. Answers the first research input of [Terminal tab in the window and a rosm2 command line that delegates to ros2](https://github.com/yoelfme/rosm-2/issues/92). It does not make the decision. Nothing was compiled or run, because the disk was nearly full. The `rosm2` delegation question belongs to the branch `research/rosm2-cli` and is not covered here.

"Documented" means the cited source was read. "Inference" means a consequence proposed from the evidence. "Unverified" means an experiment is still required.

## Finding

Yes, with one structural choice. `alacritty_terminal` 0.26.0 is a standalone Apache-2.0 crate with no UI. Its MSRV is 1.85.0 and the repository uses 1.93.0. Zed paints Alacritty cells with GPUI calls that all exist in crates.io `gpui` 0.2.2: `shape_line` with a forced cell width, `ShapedLine::paint`, `paint_quad`, `handle_input`, `on_key_event` and `on_mouse_event`. The two Zed-only items are small: a `prefer_character_input` flag on `KeyDownEvent` and a `cx` argument on `Window::focus`.

The structural choice is who owns the shell. The supervisor chain must own the shell process so Stop and cleanup apply. The workbench process must own the PTY primary so GPUI can paint it. File descriptors cannot travel in the JSON launch spec. The clean path is: the workbench opens the PTY pair, the launcher opens the replica by its `/dev/ttysNNN` path, calls `setsid` and `TIOCSCTTY`, and execs the shell. The ownership inventory tracks by environment marker and parent birth, not by session, so `setsid` does not hide the shell. Alacritty's own `tty::new` spawns the shell itself and would bypass the supervisor. The workbench would use `Term`, the `vte` parser and the grid, and not Alacritty's spawn path.

The record can keep the raw PTY output as a `.log` file. The existing compression rule then applies unchanged. The existing redaction covers launch arguments and environment only. The terminal echoes typed input into the output stream, so a typed secret lands in the record unless echo is off. That is the main open design point for the grill.

A minimal tab (render, input, resize, Stop) is about seven working days. The range is six to nine. Zed's terminal crates are GPL-3.0-or-later, so no Zed code can be copied.

## Sources and version discipline

- crates.io API, read 2026-10-20: [`alacritty_terminal`](https://crates.io/api/v1/crates/alacritty_terminal), its [0.26.0 record](https://crates.io/api/v1/crates/alacritty_terminal/0.26.0), [0.26.0 dependencies](https://crates.io/api/v1/crates/alacritty_terminal/0.26.0/dependencies) and [owners](https://crates.io/api/v1/crates/alacritty_terminal/owner_user).
- Alacritty at tag `alacritty_terminal_v0.26.0`, commit [`94e7c8874e526b1e67b349d9ba30ddf81669119e`](https://github.com/alacritty/alacritty/tree/94e7c8874e526b1e67b349d9ba30ddf81669119e) (2026-04-06). Paths below are under `alacritty_terminal/`.
- Zed at `main` head, commit [`c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f`](https://github.com/zed-industries/zed/tree/c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f) (2026-10-20). Paths below are under `crates/`.
- Zed's Alacritty fork at commit [`4c129667ce56611becdc82de6e28218c80e2e88f`](https://github.com/zed-industries/alacritty/tree/4c129667ce56611becdc82de6e28218c80e2e88f) and the [compare against the tag](https://github.com/alacritty/alacritty/compare/alacritty_terminal_v0.26.0...zed-industries:alacritty:4c129667ce56611becdc82de6e28218c80e2e88f).
- `gpui` 0.2.2 source in the local cargo registry, `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-0.2.2/`. Published docs: [docs.rs/gpui/0.2.2](https://docs.rs/gpui/0.2.2/gpui/).
- macOS 27.0 manual pages from the Command Line Tools SDK: `openpty(3)`, `setsid(2)`, `tty(4)`, `termios(4)`, `login(1)`.
- Repository source at commit `8fb8949`: [`Cargo.toml`](../../Cargo.toml), [`rust-toolchain.toml`](../../rust-toolchain.toml), [`supervision.rs`](../../crates/rosm-runtime/src/supervision.rs), [`owned_processes.rs`](../../crates/rosm-runtime/src/owned_processes.rs), [`diagnostics.rs`](../../crates/rosm-runtime/src/diagnostics.rs), [`rosm-workspace/src/lib.rs`](../../crates/rosm-workspace/src/lib.rs), [`workspace_operation.py`](../../workers/workspace_operation.py), [`run_record.rs`](../../crates/rosm-workbench/src/run_record.rs), [`ui.rs`](../../crates/rosm-workbench/src/ui.rs), [`workbench.md`](../development/workbench.md), [`diagnostics.md`](../development/diagnostics.md), [ADR 0003](../adr/0003-run-record-retention.md), [`DESIGN.md`](../../DESIGN.md) and [`GLOSSARY.md`](../../GLOSSARY.md).

Line numbers refer to the commits above.

## Question 1: alacritty_terminal as a standalone crate

**Documented.** The current release is 0.26.0, published 2026-04-06. The previous one was 0.25.1 on 2025-10-18. Both declare `rust-version = "1.85.0"`, `license = "Apache-2.0"` and edition 2024. The sole owner is `chrisduerr`. The repository toolchain is `1.93.0` and the workspace declares `rust-version = "1.93"` ([`Cargo.toml`](../../Cargo.toml) line 7). The MSRV fits.

**Documented.** The macOS dependency closure is `base64`, `bitflags`, `home`, `libc`, `log`, `parking_lot`, `polling`, `regex-automata`, `unicode-width`, `vte` (`std`, `ansi`), `rustix` (`std`), `rustix-openpty`, `signal-hook` 0.4.3 and an optional `serde` enabled by `default`. No windowing, font or GPU crate appears. The modules are `event`, `event_loop`, `grid`, `index`, `selection`, `sync`, `term`, `thread`, `tty` and `vi_mode`. Nothing depends on the `alacritty` binary. ([`Cargo.toml`](https://github.com/alacritty/alacritty/blob/94e7c8874e526b1e67b349d9ba30ddf81669119e/alacritty_terminal/Cargo.toml), [`src/lib.rs`](https://github.com/alacritty/alacritty/blob/94e7c8874e526b1e67b349d9ba30ddf81669119e/alacritty_terminal/src/lib.rs))

The API surface a terminal tab needs:

| Need | Entry point at v0.26.0 |
|---|---|
| Open a PTY and spawn the shell | `tty::new(&Options, WindowSize, window_id)` calls `rustix_openpty::openpty`, then `from_fd` ([`tty/unix.rs`](https://github.com/alacritty/alacritty/blob/94e7c8874e526b1e67b349d9ba30ddf81669119e/alacritty_terminal/src/tty/unix.rs#L195) lines 195 to 203). `Options` has `shell`, `working_directory`, `drain_on_exit` and `env` (`tty/mod.rs` lines 23 to 42). |
| What the child does before exec | `pre_exec`: `setsid`, `chdir`, `ioctl(TIOCSCTTY)`, close both PTY fds, reset `SIGCHLD`, `SIGHUP`, `SIGINT`, `SIGQUIT`, `SIGTERM` and `SIGALRM` (`tty/unix.rs` lines 249 to 275). The primary is set non-blocking after spawn (line 291). |
| Default shell on macOS | `/usr/bin/login -flp <user> /bin/zsh -fc "exec -a -<shell> <shell>"`, with `-q` when `~/.hushlogin` exists (lines 167 to 190). `USER` and `HOME` come from `getpwuid_r` (lines 72 to 98, 231 to 232). |
| Read and write loop | `EventLoop::new(term, listener, pty, drain_on_exit, ref_test)` and `spawn()` on a "PTY reader" thread (`event_loop.rs` lines 63 to 82, 205). `Msg::Input(Cow<[u8]>)`, `Msg::Resize(WindowSize)`, `Msg::Shutdown` (lines 31 to 42). `Notifier` wraps the sender (lines 333 to 355). |
| Terminal state | `Term::new(Config, &impl Dimensions, listener)` (`term/mod.rs` line 410). `Config` has `scrolling_history` (default 10000), `semantic_escape_chars`, `kitty_keyboard` and `osc52` (lines 334 to 365). `resize` (line 655). `scroll_display(Scroll)` with `Delta`, `PageUp`, `PageDown`, `Top`, `Bottom` (line 389, `grid/mod.rs` lines 73 to 79). |
| Cells to paint | `renderable_content()` returns `display_iter`, `selection`, `cursor`, `display_offset`, `colors` and `mode` (lines 637 to 643, 2393 to 2400). `Cell` has `c`, `fg`, `bg`, `flags`, `extra` (`term/cell.rs` lines 134 to 139). `Flags` has `BOLD`, `ITALIC`, `UNDERLINE`, `INVERSE`, `DIM`, `HIDDEN`, `STRIKEOUT`, `WIDE_CHAR` and `WIDE_CHAR_SPACER` (lines 15 to 33). |
| Cursor | `RenderableCursor { shape, point }`, `Hidden` when `SHOW_CURSOR` is off (lines 2365 to 2390). |
| Events back to the UI | `EventListener::send_event(&self, Event)` (`event.rs` lines 103 to 105). `Event` has `Wakeup`, `Bell`, `Title`, `PtyWrite`, `ClipboardStore`, `Exit`, `ChildExit(ExitStatus)` (lines 14 to 58). |
| Selection | `Selection::new`, `update`, `to_range(&Term)`, `Term::selection_to_string` (`selection.rs` lines 119 to 271, `term/mod.rs` line 529). |
| Parser without the event loop | The re-exported `vte::ansi::Processor` drives `Term` as its `Handler` (`term/mod.rs` line 1059). |

**Documented.** `Pty::drop` sends `SIGHUP` to the child and waits (`tty/unix.rs` lines 309 to 320). Resize is `ioctl(TIOCSWINSZ)` (lines 405 to 418).

**Documented.** Zed does not use the crates.io crate. It pins `alacritty_terminal = { git = "https://github.com/zed-industries/alacritty", rev = "4c129667…" }` ([Zed `Cargo.toml`](https://github.com/zed-industries/zed/blob/c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f/Cargo.toml#L534) line 534). The fork is version `0.26.1-dev`, 16 commits ahead of and 4 behind the tag. The functional change is in `tty/unix.rs` (+262, −4): a `SignalMask` type and a `child_signal_mask` field on `Options`, applied with `sigprocmask` in `pre_exec`, plus a non-blocking failure fix. Zed passes the foreground thread's mask so PTY creation can run on a background thread without blocking Ctrl-C ([`terminal/src/terminal.rs`](https://github.com/zed-industries/zed/blob/c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f/crates/terminal/src/terminal.rs#L1278) lines 1278 to 1286).

**Inference.** The workbench does not need the fork. If the supervisor chain spawns the shell, the workbench never calls `tty::new`, and the signal mask belongs to the launcher.

## Question 2: how Zed renders Alacritty cells in GPUI

**Documented.** Zed's in-tree `crates/gpui/Cargo.toml` still reads `version = "0.2.2"`, but the tree is split into `gpui_platform`, `gpui_macos` and others, and Zed builds with Rust 1.98.1. Version equality says nothing about API equality, so each call below was checked against the local 0.2.2 source. `terminal` and `terminal_view` carry `license = "GPL-3.0-or-later"`. `terminal.rs` is 6463 lines, `terminal_element.rs` 3035, `keys.rs` 442.

**Documented, the element.** `TerminalElement` implements `gpui::Element` with `request_layout`, `prepaint` and `paint`, and holds an `Interactivity` ([`terminal_element.rs`](https://github.com/zed-industries/zed/blob/c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f/crates/terminal_view/src/terminal_element.rs#L393) lines 393 to 411, 1102). That trait shape and `Interactivity` exist in 0.2.2 (`src/element.rs` lines 51 to 95, `src/elements/div.rs` line 1478).

**Documented, fonts and cell size.** In `prepaint`, Zed resolves the font with `resolve_font`, takes `cell_width = text_system.advance(font_id, font_pixels, 'm')`, derives the line height from the font size, and snaps rows to `floor(available_height / line_height)` in device pixels (lines 1255 to 1324). Then `terminal.set_size(dimensions)` resizes `Term` and sends `Msg::Resize` (line 1334, `terminal.rs` line 1754). `resolve_font` and `advance` exist in 0.2.2 (`src/text_system.rs` lines 150, 197).

**Documented, painting.** `layout_grid` walks `display_iter` and batches consecutive cells with equal style into `BatchedTextRun` (lines 97 to 130, 438 to 616). Backgrounds become single-line quads painted with `window.paint_quad(fill(bounds, color))` (lines 246 to 265). Each batch paints with `window.text_system().shape_line(text, font_size, &[TextRun], Some(cell_width)).paint(origin, line_height, window, cx)` (lines 149 to 175). The `TextRun` carries `underline` and `strikethrough` from the cell flags (lines 877 to 935). The same `shape_line(text, font_size, runs, force_width)` signature, `ShapedLine::paint(origin, line_height, window, cx)`, the six-field `TextRun`, `fill`, `paint_quad` and `FontFeatures::disable_ligatures` exist in 0.2.2 (`src/text_system.rs` lines 365, 733, `src/text_system/line.rs` line 63, `src/window.rs` lines 2839, 5078, `src/text_system/font_features.rs` line 12).

**Documented, cursor, scrollback, selection.** The cursor maps to `editor::CursorLayout`, hollow when unfocused, with a 500 ms blink timer (lines 1494 to 1530, `terminal_view.rs` line 79). `CursorLayout` is in Zed's `editor` crate, not GPUI. Scrollback is Alacritty's history. The wheel maps to `Scroll::Delta` (`terminal.rs` lines 1776, 2893). Selection is Alacritty's `Selection`, driven from mouse down, move and up (lines 2570 to 2893). Copy and paste use `cx.write_to_clipboard` and `cx.read_from_clipboard` (`terminal_view.rs` lines 971 to 1030), which exist in 0.2.2 (`src/app.rs` lines 1041, 1053).

**Documented, input.** Two paths carry input. Printable text arrives through the NSTextInputClient path. In `paint`, Zed calls `window.handle_input(&self.focus, TerminalInputHandler, cx)`. `replace_text_in_range` calls `commit_text`, which calls `terminal.input(bytes)` (lines 1764 to 1830, `terminal_view.rs` `commit_text`). Special keys arrive through `on_key_down`. `key_down` calls `try_keystroke`, which calls `to_esc_str(keystroke, mode, option_as_meta)` (`terminal_view.rs` line 1394, `terminal.rs` line 2459). `to_esc_str` matches `keystroke.key` strings such as `"enter"`, `"tab"`, `"escape"`, `"backspace"`, `"up"` and the function keys against the modifiers and returns an escape string. `APP_CURSOR` selects `\x1bOA` or `\x1b[A`. Modified keys use the xterm modifier-code form. Alt as meta prefixes `\x1b` ([`keys.rs`](https://github.com/zed-industries/zed/blob/c4a82ab1ab958aa43b0c0b15c0bad4fb77a7ca7f/crates/terminal/src/mappings/keys.rs#L47) lines 47 to 245). The file cites `https://invisible-island.net/xterm/ctlseqs/ctlseqs.html` (line 246). Paste wraps text in bracketed-paste markers when the mode is set (`terminal.rs` line 2488). Every byte reaches the PTY through `pty_tx.notify`, which is `Msg::Input` (line 2197).

**Documented, gpui 0.2.2.** `Window::handle_input(&FocusHandle, impl InputHandler, &App)` registers only when the handle is focused (`src/window.rs` line 3400). `InputHandler` is "a 1:1 exposure of the NSTextInputClient API" (`src/platform.rs` line 992). On macOS, `insertText:` calls `replace_text_in_range` and `setMarkedText:` calls `replace_and_mark_text_in_range` (`src/platform/mac/window.rs` lines 219 to 223, 2247, 2271). For a key with a `key_char` and no composition, the key-down callback runs first, and the input handler runs only when no listener handled it (lines 1709 to 1760). `Keystroke` has `modifiers`, `key` and `key_char` (`src/platform/keystroke.rs` lines 18 to 32). `on_key_event`, `on_mouse_event` and `on_modifiers_changed` exist for elements (`src/window.rs` lines 3421 to 3470).

**Inference.** The workbench's root `on_key_down` stops propagation on Tab and platform shortcuts (`ui.rs` lines 2150 to 2180). A focused terminal element must let plain printable keys fall through to the input handler and stop propagation only for keys it translated. Zed's `to_esc_str` returns `None` for a plain `"a"`, which gives that behaviour.

| Zed usage | gpui 0.2.2 | Effect |
|---|---|---|
| `event.prefer_character_input` (`terminal_view.rs` line 1398) | `KeyDownEvent` has only `keystroke` and `is_held` (`src/interactive.rs` lines 22 to 27) | Drop the check. |
| `window.focus(&focus, cx)` (`terminal_element.rs` line 960) | `Window::focus(&mut self, &FocusHandle)` (`src/window.rs` line 1386) | Remove the argument. |
| `editor::CursorLayout`, `theme`, `settings`, `ui`, `workspace` | Not GPUI | Replace with `DESIGN.md` tokens and a cursor quad. |
| `sysinfo` foreground-process lookup (`pty_info.rs`) | Not GPUI | Not needed for a minimal tab. |

**Documented.** Zed also has a non-PTY path. `spawn_task_subprocess` reads piped stdout and stderr on the background executor, converts LF to CRLF, calls `Processor::<StdSyncHandler>::new()` and `processor.advance(&mut *term, bytes)` under the term lock, and sends `Wakeup` (`terminal.rs` lines 3380 to 3476). **Inference.** This is the shape for a supervisor-owned shell: a reader thread on the PTY primary, the `vte` processor, the `Term`, and `cx.notify()` per chunk. The Alacritty `EventLoop` becomes optional.

## Question 3: PTY handling on macOS and the supervisor

**Documented, man pages.** `openpty()` allocates a pseudo-tty and returns primary and replica descriptors. `login_tty(fd)` creates a new session, makes `fd` the controlling terminal and dups it to standard input, output and error. `forkpty()` combines `openpty`, `fork` and `login_tty`. Replicas are `/dev/ttys[0-9][0-9][0-9]`. `openpty` fails with `ENXIO` at `kern.tty.ptmx_max` (`openpty(3)`). `setsid()` creates a new session whose leader has no controlling terminal (`setsid(2)`). "The controlling terminal for a session is allocated by the session leader by issuing the TIOCSCTTY ioctl. A controlling terminal is never acquired by merely opening a terminal device file." It is inherited across `fork` and relinquished by `setsid`. "When a controlling process terminates, the controlling terminal is disassociated from the current session" (`termios(4)`). With `ECHO` unset, "input characters are not echoed" (`termios(4)`). `login -p` preserves the environment and `-f` skips authentication for the named user (`login(1)`).

**Documented, supervisor.** The workbench spawns `rosm-supervisor run-private <evidence>/supervisor` and writes the private launch spec to its stdin ([`rosm-workspace/src/lib.rs`](../../crates/rosm-workspace/src/lib.rs) lines 640 to 653). The supervisor spawns the guardian with `process_group(0)` ([`supervision.rs`](../../crates/rosm-runtime/src/supervision.rs) lines 826 to 834). The guardian refuses an inherited group, ignores `SIGINT` and `SIGTERM`, spawns the reaper, then spawns the launcher with `env_clear().envs(&spec.environment).env(ROSM_OWNERSHIP_TOKEN, marker)` and piped stdio, restoring default handlers in `pre_exec` (lines 554 to 627). For a program the launcher is `python -I -B workers/workspace_operation.py <evidence>`, and the real command rides in `ROSM_WORKSPACE_COMMAND` (`lib.rs` lines 589 to 603). The worker spawns the program with `stdin=DEVNULL`, forwards `SIGINT`, and writes `exit.json` ([`workspace_operation.py`](../../workers/workspace_operation.py)).

**Documented, ownership and cleanup.** A process is owned when its PID and birth are known, when its exec-time environment carries the marker (read through `KERN_PROCARGS2`), or when its parent is owned and its `parent_birth` matches ([`owned_processes.rs`](../../crates/rosm-runtime/src/owned_processes.rs) lines 86 to 128, 284 to 310). The header reads "Run ownership survives setsid/reparenting" (line 1). `cleanup` sends `SIGINT` once to the launcher, waits 5 s, sends `SIGTERM` to every survivor, waits 2 s, sends `SIGKILL`, waits 2 s and then fails with `UNRESOLVED_AFTER_KILL` (`supervision.rs` lines 310 to 456).

**Inference, the ownership choice.** The shell must descend from the guardian, so the launcher is a small wrapper like `workspace_operation.py`. It receives the replica path in its arguments, calls `setsid`, opens the replica, issues `TIOCSCTTY`, dups it to 0, 1 and 2, and execs the shell. The workbench keeps the primary and reads it on a thread. No descriptor crosses the JSON channel. `setsid` does not hide the shell, because the inventory ignores sessions and groups. `login -p` keeps the marker in the shell's environment. The marker is then visible to the user through `env`, and `unset` removes it from later children. Those children stay owned through ancestry while the shell lives. An orphaned grandchild without the marker is lost after the shell exits. That risk already exists for a program that rewrites its environment.

**Inference, Stop.** `cleanup` leads with `SIGINT` to the launcher. For an interactive shell the terminal convention is a hangup: Alacritty sends `SIGHUP` on drop, and `termios(4)` disassociates the terminal when the controlling process ends. A console role needs Stop to send `SIGHUP` to the shell, or to close the primary, before the `SIGTERM` and `SIGKILL` steps. **Unverified.** How interactive `zsh` at its prompt responds to `SIGINT` and `SIGHUP` was not tested. Whether `rustix_openpty::openpty` sets `O_CLOEXEC` was not checked.

**Documented, environment.** The guardian clears the environment. A shell also needs `HOME`, `USER`, `SHELL`, `TERM`, `LANG` and the runtime `PATH`. Zed sets `TERM=xterm-256color`, `COLORTERM=truecolor` and `TERM_PROGRAM` (`terminal.rs` lines 661 to 664). `public_launch` keeps `PATH` and the ROS names and redacts the rest, so `HOME` and `USER` appear as `<redacted>` in `launch.json` ([`diagnostics.rs`](../../crates/rosm-runtime/src/diagnostics.rs) lines 176 to 215).

## Question 4: recording a console session

**Documented.** A run record is the folder with its generations, logs, journals and bags. Nothing is deleted automatically ([ADR 0003](../adr/0003-run-record-retention.md), [workbench.md, Run records](../development/workbench.md)). A program's output is `stdout.log` and `stderr.log`, plain files with no size bound (`workspace_operation.py`). The worker's protocol streams are bounded at 1 MiB and 4096 reads ([diagnostics.md](../development/diagnostics.md) lines 39 to 45). When the record becomes historical, every `.log` and `.jsonl` file is compressed with zstd, and `read_text` and `read_tail` read either form ([`run_record.rs`](../../crates/rosm-workbench/src/run_record.rs) lines 405 to 460, workbench.md line 411). The Runs view shows the tail of both logs (`backend.rs` lines 2120 to 2124).

**Inference, raw bytes versus rendered lines.** Raw PTY output is the complete evidence. It replays with `cat`, which fits ADR 0003's rule that standard tools open every record. It contains escape sequences, prompt redraws and the echo of typed input. Rendered lines are the grid at one moment. They drop the alternate screen and anything beyond `scrolling_history`, and they need the emulator to recreate. A `console.log` of raw output bytes, plus an index of offset, length and monotonic time like the worker stream index, is the smaller and more faithful choice. The `.log` compression rule covers it without a code change. Input needs no separate file, because the terminal echoes it into the output when `ECHO` is set.

**Documented, redaction.** `public_launch` redacts environment values outside an allowlist, and arguments by credential names, credential URLs, `secret_argument_indices` and leaked environment values (`diagnostics.rs` lines 147 to 229). It runs once, on the launch spec. `run.json` states "original output may contain user-emitted secrets, inspect before sharing" (line 248). diagnostics.md says original streams "are not automatically sanitized" (lines 79 to 82).

**Inference, typed input.** The existing redaction does not reach a console session. A typed `export TOKEN=…` or `ros2 … --password …` appears in the output through echo, interleaved with line-editing sequences, so `credential_name` cannot match it on bytes. A password typed to `sudo` or `ssh` is not in the output, because those programs clear `ECHO`. Three options exist: keep the existing privacy statement and record raw bytes, run each committed input line through `credential_name` and redact the matching echo region before writing, or do not record the console and keep only its exit status and duration. The second option is approximate, because history recall and tab completion move the echo away from the typed bytes.

## Question 5: effort and risks

Scope: one Terminal tab in the run-output region, a login shell with the selected runtime environment, Menlo 12 px from `DESIGN.md`, key and text input, resize on layout change, Stop, and `console.log` in the record. No selection, copy, IME marked text, hyperlinks, bell or VoiceOver reading of the grid.

| Part | Days | Basis |
|---|---|---|
| Console role under the supervisor: replica-path launcher, `SIGHUP` on Stop, evidence tests like the existing supervision scripts | 2 | `supervision.rs`, `workspace_operation.py` |
| PTY and emulator in the workbench: `openpty`, reader thread, `vte` processor into `Term`, writer, `TIOCSWINSZ` | 1 | Alacritty `tty/unix.rs`, Zed `spawn_task_subprocess` |
| GPUI element: batched `shape_line` runs, background quads, block cursor, wheel scrollback, focus, `InputHandler`, key mapping rewritten from the xterm reference | 2.5 | Zed `terminal_element.rs`, `keys.rs` as a specification only |
| Record: `console.log` and index, Runs view row and historical tail | 0.5 | `run_record.rs`, `backend.rs` |
| Records to update: `DESIGN.md`, `workbench.md`, `GLOSSARY.md` line 110 ("runs in a terminal, never inside the workbench"), the map's out-of-scope line, one accessibility node | 1 | `DESIGN.md` line 131, map issue |

Total: about 7 working days. Range 6 to 9. Selection, copy, paste and IME add 2 to 3 days. The prototype on `prototype/terminal` covers the second and third rows and would reduce their risk before the estimate is committed.

Risks, in order of weight:

1. **License.** Zed's terminal crates are GPL-3.0-or-later. The repository has no `LICENSE` file at `8fb8949`. No Zed code can be copied. The key mapping and element must be rewritten from the xterm document and this report. `alacritty_terminal` is Apache-2.0.
2. **Stop semantics.** `cleanup` leads with `SIGINT`. A shell needs a hangup. Unverified until tried.
3. **Typed secrets in the record.** The grill must pick one of the three options above.
4. **Unbounded `console.log`.** A `yes` command fills the disk. The 1 MiB worker bound does not apply to `.log` files.
5. **Marker exposure.** The token is visible in the shell and can be unset. Ancestry covers the shell's lifetime only.
6. **Accessibility.** The AppKit bridge publishes only nodes the workbench pushes. A live grid needs at least a static-text node with the visible lines.
7. **Wide characters.** `WIDE_CHAR` cells span two columns. Zed forces the cell width in `shape_line`, which clips rather than overflows.
8. **Frozen GPUI.** Nothing here needs a GPUI newer than 0.2.2. A GPUI bug in `shape_line` or `handle_input` would need a local workaround.

## What this report could not verify

- Rendering, input and resize in a live window on macOS 27.
- The response of an interactive shell to `SIGINT` and `SIGHUP` under `cleanup`.
- Whether `rustix_openpty::openpty` sets `O_CLOEXEC`.
- Whether the `KERN_PROCARGS2` read sees the marker for a process started by `/usr/bin/login -p`.
- The cost of painting a full grid per frame at the output region's 180 or 110 unit height.
- Whether the absence of `prefer_character_input` changes dead-key or press-and-hold behaviour.

## Decisions exposed by this investigation

- Is the console a view of the window with its own record and role, or a kind of owned run? The supervisor chain fits either, but Stop differs.
- Which input redaction option does the record adopt?
- Does `console.log` get a size bound, and what happens when it is reached?
- Does the map's out-of-scope line stay for owned programs and gain a sibling for the console, or is it rewritten?
- Does the first release need selection and copy, or is typed input with read-only output enough?

These choices remain open. This report supports answering them. It does not assume the answers.
