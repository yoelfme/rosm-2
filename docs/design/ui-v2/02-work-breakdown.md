# Work breakdown: slices, order, acceptance

Each slice is one ticket, one branch (`ticket/<n>` in `.worktrees/t<n>`, as ticket 96 was done), one PR-sized change, merged in order. Every slice ends with `cargo test -p rosm-workbench`, `cargo build --workspace`, `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passing. Tests go next to the existing `tests/workbench_state.rs` modules unless a slice says otherwise. Acceptance is checked against the spec section named; mock values are never asserted as measurements.

Slices 1 to 4 need no backend change and can be reviewed visually first. Slices 5 to 9 touch lifecycle, discovery and the terminal and depend on open decisions; implement the spec's default and leave the decision issue open with a comment linking the PR.

## 1. Tokens and type (spec §2, `04-tokens.json`)

- `DESIGN.md` frontmatter and Colors section carry every token in `04-tokens.json`, with the terminal group as corrected in the ticket 96 review (`terminal-background = deep`, `terminal-text = text`, `ansi-1 = coral`, `ansi-3 = amber`, `ansi-8 = muted`, `ansi-7 = text-secondary`, `ansi-0 = #66737f`, cursor, selection).
- `ui.rs` color and type constants read the same names; Instrument Sans and Source Code Pro are bundled font assets; numbers use tabular figures.
- Test: the design record names every token in `04-tokens.json`; semantic ANSI slots equal their UI tokens by reference; every foreground keeps at least 3:1 on `ground` and on `deep`.
- Acceptance: no color, radius or font remains in `ui.rs` that is not a named token; a screenshot of the workbench shows graphite surfaces, two chromatic colors, 3 px radii on controls only, no dots, badges, pills, stripes or all-caps labels.

## 2. Shell geometry and header (spec §2 layout, §3)

- Header 40, launch bar 44, sidebar 248, inspector 312, bottom pane 200 (minimum 120), view strip 36, bottom strip 34. Columns never wrap above 900 px and never extend under the bottom pane; the active view fills the center exactly.
- Header content and order as specified; run status sentence moves from the launch bar to the header.
- Help menu with three items; `Supported capabilities…` opens the modal (also from the sidebar Environment row); `Capabilities` removed from `View::ALL` and from the tab strip.
- Test: `View::ALL` is Packages, Graph, Scene, Runs, Recordings; the capabilities record is the same data behind the modal and the sidebar row.
- Acceptance: at 1440×900 and at 1280×800 no region overlaps another; Escape closes the menu and the modal; the modal is read-only.

## 3. Launch bar and clock (spec §4, §9 phrases)

- Program group and Simulation group with the exact labels; `Start program` unavailable until a successful build; `Stop owned run` emphasized only while a run is active; `Reset world…` opens the confirmation.
- Clock pair on one baseline with the real-time factor and the simulation phrase; absent when no simulation is open.
- Phrases for every state in §9, requested vs observed kept apart (pause shows `pausing, requested` until simulation time is observed stopped).
- Test: each lifecycle state in `backend.rs` maps to exactly one phrase and tone; no phrase contains an em dash or a middle dot; `Start program` is unavailable before a build.
- Acceptance: the bar fits on one line at 1440 wide; the clock reads sim and wall side by side; the owned-run status appears once (header), not twice.

## 4. Sidebar and Inspector (spec §5, §7)

- Sidebar sections, headings, row shapes and right-hand words as specified; topics list virtualized; selection drives the Inspector.
- Every node row carries `owned` or `external`.
- Inspector header, status phrases, Endpoints (Ownership, Publisher, Subscribers, Rate with measured and preview), QoS with `unknown` for unreported fields (Depth included), Latest message grid, `/scan` summary, Owned node parameters with actions, node inspector for external nodes, footer actions.
- `/imu` shows the real header frame and the alias as a second line.
- Test: QoS fields the observer does not report render as `unknown`; a topic without type support renders `Type support unavailable, listed, not decoded`; the ownership word is present for every discovered node.
- Acceptance: selecting `/scan`, `/tf_static`, `/rosout`, `/my_robot/status` and an external node shows the four status kinds and the node layout.

## 5. Center views (spec §6)

- Packages, Graph, Runs, Recordings with the tables, paragraphs and actions specified; Scene HUD, overlay toggles, axes gizmo, camera actions, `No simulation open` state.
- Graph node boxes: solid border owned, dashed external; the legend sentence.
- Runs: `historical` label; current run row raised; `Open` for earlier runs.
- Test: Runs rows derive `historical` from generation, not from age; the Scene view with no simulation renders the empty state and the `Open simulation…` action.
- Acceptance: switching tabs drops the previous view; the Scene frame letterboxes in `deep`; no view extends under the bottom pane in any window size at or above 1280×800.

## 6. Bottom pane: Run output tabs (spec §8)

- Tabs Program, `/rosout`, Simulation, Workbench; run selector and filter at the right; five-column rows; severities and tones; verbatim text; virtualized list; per-run journal with `historical` runs selectable.
- Rename ROSM-2's own source from `Runtime` to `Workbench` wherever the user sees it.
- Test: a `/rosout` message, a stdout line, a simulation line and a workbench line each land in their tab with the right source word; selecting an earlier run shows its journal labelled historical.
- Acceptance: the pane keeps at least 120 px; rows truncate the node column and wrap the message column.

## 7. Reset confirmation and lifecycle (spec §9; issues 8, 52, 64; decision C)

- Dialog text and buttons exactly as specified, external node names listed from discovery.
- Requested vs observed for pause and reset; `reset failed, original diagnostic kept`; stop escalation phrase with the pid; `simulation stopped with the run` while 64 is open.
- Last command after a stop: the last observed `/cmd_vel` with its stamp, or `no command since <stamp>`; never an assumed zero velocity.
- Test: a reset whose program stop fails never reaches `reset, paused at 0.000 s`; the escalation phrase carries the reported pid; the dialog lists every external node present at the time.
- Acceptance: the review scenario "pause, inspect stamps, resume" shows the sim clock frozen and the wall clock moving.

## 8. Failure attribution (spec §10; decision G)

- Four cases with their owner line, evidence lines prefixed by source (`discovery`, `/rosout`, `process`, `simulation`, `bridge`), verbatim stderr, and actions.
- `Open <file>:<line> in editor` only when the traceback text itself contains the path and line.
- Test: case 1 is produced from discovery counts alone with no file read; case 2 is produced from exit status and stderr; the two never merge.
- Acceptance: the review scenario "diagnose a runtime error, a missing scan, and a backend startup failure as distinct conditions" shows three different owner lines.

## 9. Terminal tab (spec §8; issues 96, 100; decision A)

- Fifth tab of the bottom pane; right-side controls swap to the shell list, cwd, sourced line, Clear, Open in Terminal.app.
- PTY session under the supervisor, started with the owned run's environment; first line is the muted environment notice; colors from the terminal token group; Source Code Pro 12 px, line height 1.5, ligatures off, bold as weight 500, block cursor, line-color selection.
- Build and Start program output stays in Program and Workbench.
- Test: the shell's environment equals the owned run's environment (profile, `ROS_DOMAIN_ID`, overlay); ANSI indices resolve to the named tokens; 256-color and truecolor pass through.
- Acceptance: `ros2 topic hz /scan` in the shell reports the same rate the Inspector shows for the same window.

## 10. No-simulation state end to end (spec §11; issue P5 from the audit)

- Opening a workspace with no configuration lands on Graph with the bar, clock, Scene and rates in their no-simulation forms; `Start program` works after Build.
- Test: with no simulation the clock element is absent and every rate is labelled wall-clock.
- Acceptance: the owner's no-simulation board matches region by region.

## Out of scope for this handoff

A `/diagnostics` producer (decision B), resizable splitters, a plugin SDK, an integrated editor, light theme, any `gpui-component` dependency (decision H), and the original Gazebo launch file.
