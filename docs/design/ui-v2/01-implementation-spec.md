# ROSM-2 workbench UI, v2: implementation specification

Status: design accepted by the owner on 2026-10-20 for implementation in `crates/rosm-workbench`. Supersedes the v1 boards (kept on page "v1" of the canvas for the audit's row IDs). Every number on the artboards is mock data; every label, phrase, size and color in this document is the specification.

Target: branch `feat/phase-2-workbench` and its descendants, `gpui = "=0.2.2"`, fixed panels, ADR 0002 frame transport, the accepted Workbench A contract in `docs/development/workspace-ux.md`. Where this document departs from the accepted contract, the departure is marked **owner decision** with the decision issue it belongs to; implement the departure and keep the issue open.

Sources of truth, in order: GitHub Issues; `docs/development/*.md` and `DESIGN.md` in the repository; this specification; the artboard sources in `artboards/` (the markup is literal, so a label here is the label there).

## 1. Principles that decide ambiguous cases

1. ROS names are kept as the user's vocabulary. A topic is shown by its topic name, a node by its node name, a frame by its frame id. No parallel naming.
2. A state is a word, in one place. Each subsystem shows its state as a short phrase next to its name. Plain text is settled or idle; amber is requested, waiting or paused; coral is a failure that needs an action. No dots, badges, pills, stripes, glows, or all-caps labels anywhere.
3. Requested is not done. Pause, stop and reset show the request, then the observed result. A reset is never shown complete when stopping the program or resetting the backend failed.
4. The owner of a problem is named: the program, the simulation configuration, or ROSM-2. Only facts from endpoint discovery, process state and the program's own output are shown. Source files are never parsed to produce a state.
5. Owned and external. Every node row carries one of the two words. ROSM-2's own observer is not listed as a node.
6. Generic, not course-shaped. The interface opens a ROS workspace and its packages. Nothing assumes exercises, lessons or a grader.
7. Nothing is mounted that is not visible. Four fixed regions plus the bottom pane are always present; everything else lives inside a view or a tab and is dropped when it is not the active one.
8. Measured, not hoped. Rates are measured against `/clock` and shown beside any preview rate. A preview sampling is a declared mapping; no producer is slowed.

## 2. Visual system (update `DESIGN.md` from `04-tokens.json`)

Colors, dark theme only in this release:

| Token | Value | Use |
| --- | --- | --- |
| ground | `#1f2429` | window background, center views |
| panel | `#262c33` | header, launch bar, sidebar, inspector, bottom pane, menus, dialogs |
| raised | `#2d343c` | selected row, the one filled control in a group, dialog primary button |
| line | `#3a424c` | every hairline and border, terminal selection fill |
| text | `#e8ecf1` | primary text, tab underline, cursor |
| text-secondary | `#c9d1db` | body copy in views, table cells |
| muted | `#9aa5b3` | labels, state words that are settled or idle, inactive tabs |
| deep | `#171b1f` | owned viewport ground: scene, terminal |
| amber | `#f0a53a` | live sensor overlay, requested and waiting states, WARN |
| coral | `#ff8a80` | failures, ERROR |
| scene-grid | `#2a3139` | ground grid in the scene |
| scene-box | `#4d5661` top, `#3b434d` and `#2e353d` sides, `#6a7582` edge | geometric assets |

Two chromatic colors in the whole application (amber, coral). The terminal's ANSI group is the one bounded exception; its values are in `04-tokens.json` under `terminal` and follow the owner's review of ticket 96: `terminal-background = deep`, `terminal-text = text`, `ansi-1 = coral`, `ansi-3 = amber`, `ansi-8 = muted`, `ansi-7 = text-secondary`, `ansi-0 = #66737f`, cursor `= text`, selection `= line`.

Type: Instrument Sans for the interface (weights 400, 500, 600) and Source Code Pro (400, 500) for ROS identifiers, paths, commands and the terminal. Both bundled as font assets. Sizes: 13 px body, 12 px secondary and table cells, 11 px command preview, 15 px dialog title, 16 px inspector subject, 22 px is not used in the app. Line height 1.4. Tabular figures on every number (`font-variant-numeric: tabular-nums` equivalent). Monospace is for identifiers only; numbers are set in the sans.

Geometry: one radius, 3 px, on controls only. Buttons 28 px high, 10 px horizontal padding, 1 px line border, transparent fill; the single emphasized control in a group has the raised fill and weight 500. Links and secondary actions are underlined text, underline offset 3 px. Hairlines are 1 px line color. Selection is a raised-fill row plus weight 600 on the name; never a colored left stripe. Icon-only controls have an accessible name. Focus ring: 1 px text color, inset.

Fixed layout at the 1440×900 reference (panels are fixed width, no splitters, per the owner's preference recorded in the audit). Superseded by spec #349: the panels now have splitters, the sidebar collapses and a split view is optional.

| Region | Size | Notes |
| --- | --- | --- |
| Header | 40 px high | identity, run status, help |
| Launch bar | 44 px high | program group, simulation group, clock |
| Sidebar | 248 px wide | workspace tree, connected system, topics, environment |
| Center | fluid | view tab strip 36 px, then the active view fills the rest |
| Inspector | 312 px wide | follows the selection |
| Bottom pane | 200 px high, minimum 120 | tab strip 34 px, then the active tab's body |

Spacing: 14 px horizontal padding in header, launch bar and sidebar rows; 16 px in the inspector; 16 px top, 18 px sides in center views; rows are 4 px vertical padding, 14 px horizontal; section headings in the sidebar and inspector are weight 600 at 13 px with a 6 px gap below; sections separated by a hairline with 12 px padding above and below in the inspector, 6 px margin plus 14 px inset in the sidebar.

Copy: sentence case; full stops between separate thoughts; no em dashes or middle dots in interface text; counts as "12 baseline, 1 more", times as "12.400 s", rates as "5.0 Hz".

## 3. Header

Left to right: wordmark `ROSM-2` (600); hairline separator 1×18; workspace name (mono) and its path (mono, muted, 12 px); environment label (`Native Jazzy development`, muted); spacer; run status sentence (`Owned run 3, generation 2, running`, or `No owned run active`); graph summary (`domain 24, 2 external nodes`, muted); separator; `Open in editor` (underlined text; hands the workspace or the selected file to the configured editor command); `Help` menu button.

Help menu (opens below the button, panel fill, hairline border, 240 px minimum, 7×14 px items): `Supported capabilities…`, `Keyboard shortcuts`, `About ROSM-2`. **Owner decision (issue A):** Capabilities is not a peer view; it opens as a read-only modal from this menu and from the sidebar's Environment section. Remove `Capabilities` from `View::ALL`.

Supported capabilities modal: centered over a 60% deep scrim, panel fill, hairline border, 860 px wide at most (92% of the window), 80% of the height at most, scrollable. Title `Supported capabilities` with the environment name (mono, muted) at the right. Table: Capability, Status, Notes. Rows and statuses come from the environment's capability record; the design shows `supported`, `partial` (amber), `viewer planned` (amber), `deferred` (muted). Close button bottom right. Escape closes.

## 4. Launch bar

Two groups separated by a hairline, then the clock.

Program group: label `Program` (muted); program picker (mono name, chevron; opens Select program…); `Build`; build status phrase (`built 12 s ago`, or `not built yet` in amber, or `build failed` in coral); `Start program` (unavailable until a build has succeeded; rendered in muted text with `aria-disabled`); `Stop owned run` (raised fill and weight 500 while a run is active). Shortcuts: Cmd-B build, Cmd-R start, as the code has.

Simulation group: label `Simulation`; configuration picker (mono name, chevron) or the word `none`; when none: `Open simulation…`; when open: `Pause world` / `Resume world` and `Reset world…`, then `Close simulation` while the simulation is open and not started (after Reset world…, because Open simulation… starts the run at once; no confirmation, no shortcut). `Stop owned run` shows only for a started run, and Cmd-. does nothing until then (#178). There is no Step control.

Clock: `sim` (muted, 12 px) then `12.400 s` (600), `wall` (muted) then `12.650 s` (muted), then `×0.98, running` (muted). Both clocks on one baseline. When no simulation is open the clock is absent, not zero.

The bar wraps only below 900 px width; above it everything fits on one line because the run status lives in the header.

## 5. Sidebar

Three sections separated by hairlines.

Workspace: heading `Workspace` with the package count at the right (muted, 12 px). Rows: package name (mono) with build type at the right; indented files (mono) with a role word at the right: `program` for the selected entry point, `deferred` for a launch file ROSM-2 does not run, `3 files` for a folder. The selected program row has the raised fill.

Connected system: heading with node count. One row per discovered node: name (mono) and ownership plus state at the right (`owned, running`, `external`). Then the heading `Topics` with `12 baseline, 1 more`: one row per topic, name (mono) and rate or kind at the right (`5 Hz`, `retained`, `not measured`, `unknown`; `/rosout` and `/parameter_events` read `on event`, #175). Selecting a row drives the Inspector. The list is virtualized (`uniform_list`) and scrolls within the sidebar.

Environment: heading; profile row (mono name, `Jazzy, pinned` or `1 issue` in amber at the right) with the issue text below in muted 12 px; `Supported capabilities…` as a button row opening the modal.

## 6. Center: peer views

Tab strip (36 px, panel fill, hairline below): `Packages`, `Graph`, `Scene`, `Runs`, `Recordings`, in `View::ALL` order with Capabilities removed. Active tab: text color, weight 600, 2 px text-color underline. The active view fills the remaining height exactly; it never extends under the bottom pane.

Packages: heading `Packages in <workspace>` with `1 package, last build ok, 12 s ago` at the right. Table: Package, Build type, Programs, Launch files (with `deferred, not run by ROSM-2` after the name), Build. Below: one paragraph (secondary text, 70 ch max) explaining program, Build and Start program; actions `Select program…`, `Build` as underlined text.

Graph: heading `ROS graph` with `domain 24, discovered names and endpoints, live`. A row of node boxes: owned nodes with a solid 1 px text-secondary border, external with a dashed 1 px `#6a7582` border, name (mono) and a one-line summary (muted). Legend line: `Solid border: owned. Dashed border: external. Select a name to inspect it.` Then a table Name, Kind (topic, service, lifecycle service, action), Ownership (`owned publisher`, `external publisher`, `external`, `none`), Observation (a phrase such as `publishing at 5 Hz, 1 owned subscriber`, `type support unavailable, listed`, `available, callable`, `no publisher`). Drawn with the `canvas` element only where the box layout needs it; everything else is ordinary elements.

Scene: deep ground. The viewport is the frame from the visualization worker (ADR 0002), scaled to fit, letterboxed in deep. HUD over it, ordinary elements: top-left breadcrumb `configuration / model / selected frame` (mono, the frame in weight 500) followed by `generation N` (muted); below it overlay toggles named by topic with a 10 px swatch (`/scan` filled amber when on; `/odom path` and `/tf frames` outlined `#6a7582` when off); top-right `Nearest return 0.45 m at −6°` (amber value, weight 600) and the latest `/rosout` line of the selected owned node with its sim stamp (mono, muted). Bottom-left axes gizmo (x, y, z in text-secondary). Bottom row: a status line at left (`Frames from the visualization worker; presented 58 of 60 this second`, and while data is simulated the amber `Mock scene` sentence) and camera actions at right (`Select robot` underlined, `Orbit`, `Pan`, `Top-down`, `Reset camera` muted). When no simulation is open the view shows `No simulation open` centered in muted text and an `Open simulation…` action. Superseded by spec #349: the static axes gizmo becomes a live gizmo, and the frame sentence becomes a `25/26 fps` chip with the sentence in its tooltip.

Runs: heading `Runs` with the storage note at the right (`kept under .rosm/runs, no automatic pruning yet`). Table: Run, Generation, Program, Started (wall), Result (`running, current`; `exited with an error, historical`; `stopped by the user, historical`), Output (`in the Run output panel` for the current run, `Open` for earlier ones). The current run row has the raised fill. One paragraph: `Reset world advances the generation. Runs from earlier generations are labelled historical; their logs stay, their live samples do not.` The word is `historical`, never a strikethrough.

Recordings: heading with `Record selected topics…` at the right. Table: Recording, Topics (mono), Duration (sim), Run, Actions (`Replay` underlined, `Reveal` muted). One paragraph: replay publishes into the live graph and is shown as an owned run of kind replay; nothing is recorded unless asked.

## 7. Inspector

Header: `Inspector` (600) with the subject kind at the right (`topic`, `node`, `entity`; muted 12 px); subject name (mono, 16 px, 500); type (mono, muted, 12 px); one status phrase (muted; amber for a waiting kind): `Publishing at 5 Hz, live sample`, `Retained snapshot`, `Log stream, silence is normal`, `Event stream, not a snapshot`, `Advancing`, `Type support unavailable, listed, not decoded`. Optional command preview (mono, muted, 11 px) showing the exact argument vector the workbench runs, never a `ros2` equivalent that is not actually run.

Topic sections, each separated by a hairline, headings at 600: Endpoints (Ownership, Publisher, Subscribers, Rate: `5.0 Hz measured, 5 Hz preview`; when sampled for display both numbers are shown); QoS of the publisher (Reliability, Durability, History, Depth; a field discovery does not report shows `unknown`); Latest message (sim stamp at the right; key in mono muted, value in the sans; keys truncate with an ellipsis, values wrap); a type-specific summary where a viewer exists (`/scan`: a 72 px polar sketch and nearest, farthest, valid rays). For the owned node's topics a further section `Owned node parameters` with the declared parameters and `Set a parameter…`, `Call a service…`.

Node sections: Interfaces (Publishes, Subscribes, Services, Lifecycle: `not a managed node` or the current lifecycle state), Parameters (name in mono muted, value), actions, and for external nodes a short note that ROSM-2 observes it and can call its services, and that Stop owned run and Reset world do not touch it.

Footer (hairline above): `Pin`, `Plot a field`, `Raw message` as underlined text.

## 8. Bottom pane: Run output

Tab strip (34 px): `Run output` (600) then tabs `Program`, `/rosout`, `Simulation`, `Workbench`, `Terminal`. Active tab: text color with a 2 px text-color underline; inactive muted. Right side for the four log tabs: run selector (`Run 3, generation 2, current`, chevron), `runs 1 and 2 historical` (muted), `Filter` with a search input (`severity, node, text`). Right side for the Terminal tab: shell list (`1: zsh` outlined, `2: ros2 topic echo` muted, `+` with an accessible name), cwd (mono, muted), `sourced: <profile>, ROS_DOMAIN_ID=<n>`, `Clear`, `Open in Terminal.app` (underlined).

Log rows: a five-column grid, 80 / 80 / 170 / 50 / fluid, 12 px: stamp (`12.300 s` for sim time, `wall 10:31:04` for wall time), source (`stdout`, `stderr`, `rosout`, `simulation`, `workbench`), node or component (mono, truncated), severity (`INFO` muted, `WARN` amber, `ERROR` coral; program stdout shows `out`), message (wraps). Original diagnostic text is preserved verbatim. Sources: Program is the owned process's stdout and stderr; `/rosout` is the topic; Simulation is the backend's log; Workbench is ROSM-2's own lines (build, run registry, observer, scene worker). Each run's output is kept under its run id; earlier runs are selectable and labelled historical. The list is virtualized.

Terminal tab (**owner decision, issue A**, implemented by issue 100): a shell on the deep ground, Source Code Pro 12 px, line height 1.5, ligatures off, bold as weight 500, block cursor in text color, selection filled with the line color, colors from the terminal token group. The shell is started with the same environment as the owned run: the pinned runtime profile, `ROS_DOMAIN_ID`, and the workspace overlay (`install/setup.zsh`). The first line printed is a muted notice naming that environment. Build and Start program do not echo into the shell; their output stays in Program and Workbench.

## 9. Lifecycle phrases (launch bar and header)

Simulation: `none`; `opening <configuration>` (muted); `running, ×0.98 real time`; `pausing, requested` (amber); `paused` (amber; the clock chip shows the time); `resetting, generation 2 → 3` (amber); `reset, paused` (amber; the clock chip shows 0.000 s and the Scene chip the generation); `reset failed, original diagnostic kept` (coral). Owned run: `no owned run active`; `not built yet` (amber); `starting run 4` (muted); `owned run 3, generation 2, running`; `stopping run 3` (amber); `stop escalated, pid 48213 unresolved` (coral); `exited with an error, run 3` (coral). Last command: `/cmd_vel −0.100 m/s at 12.400 s` after a stop; `no command since 12.400 s`; while issue 64 is open, `simulation stopped with the run` (amber).

Stop: terminate, 5 s deadline, kill after 2 s, then report escalation and unresolved pids (release gate wording). Pause and reset are shown as requested until observed.

Reset confirmation dialog (panel fill, hairline, 420 px): title `Reset this simulation run?` (15 px, 600); body `Run 3 will stop. The world and simulation time return to 0.000 s and a new generation starts. Live samples are cleared; source code and the logs of runs 1 to 3 are kept.`; amber paragraph `External ROS nodes remain running and may still influence the world:` followed by the external node names (mono); buttons `Cancel` and `Reset world` (raised). Escape cancels. After reset the session stays paused until Start program and Resume world.

## 10. Failure attribution (four cases, shown in the Inspector or Run output context)

1. Owner: the program. `Node has no subscriptions`. Evidence lines prefixed by their source: `discovery` (0 subscriptions, 0 publishers; `/scan` has an external publisher and 0 subscribers; `/cmd_vel` has 0 publishers) and `/rosout` (the program's own latest line, quoted). Actions: `Open in editor`, `Inspect node`.
2. Owner: the program. `Program exited with an error`. Process exit code and time, node gone from discovery, last `/cmd_vel` observed in the run, the traceback verbatim from stderr. Action: `Open <file>:<line> in editor` when a path and line appear in the traceback text.
3. Owner: the simulation configuration. `Lidar is not publishing`. Simulation running and clock advancing, bridge mapping present, simulator-side lidar topic absent, sensors system not loaded, program subscribed and receiving nothing. Actions: `Open the configuration`, `Simulation output`.
4. Owner: ROSM-2. `Simulation failed to open`. Backend exit code and time, `/clock` never published, program not started, scene `No simulation open`, backend stderr verbatim. Actions: `Retry open`, `Simulation output`.

Nothing in these cases names a reference world or a report bundle; both were removed as undecided.

## 11. No-simulation state

The workbench is fully usable without a simulation: Graph is the front view, the launch bar shows `Simulation none` and `Open simulation…`, the clock is absent, the Scene view shows `No simulation open`, rates are wall-clock and say so, external nodes are inspectable, and `Start program` works once a build succeeds.

## 12. Terminology (owner's picks for decision issue E)

program and owned run (the thing the user starts and stops); workspace (the ROS workspace directory; the saved-layout context is "ROSM-2 workspace" in documents only); `Reset world…` as the control, simulation reset as the glossary term; `run N, generation M` shown together; `Workbench` for ROSM-2's own log source, `Runtime` reserved for the pinned ROS runtime; `owned` and `external` for ownership; `unknown` for a QoS field discovery does not report; `type support unavailable` for a message that cannot be decoded, always followed by `listed`; `Pause world`, `Resume world`, `Open simulation…`; `simulation configuration` for what the simulation starts from; `command preview` for the exact argument vector; `historical` for earlier generations.

## 13. Decisions still open and the default the implementation takes

| Issue | Question | Default in this spec |
| --- | --- | --- |
| A | roadmap phase, peer-view set, Capabilities modal, Terminal tab | implement as specified; keep A open |
| B | `/diagnostics` producer | not implemented; no health topic is shown |
| C | stop semantics, Step, lifecycle states | phrases as in section 9; no Step; show `simulation stopped with the run` until 64 lands |
| E | terminology | section 12 |
| F | build and simulation start, entry point rule, `use_sim_time` default | explicit Build; explicit configuration; `use_sim_time` shown, default per launcher |
| G | what discovery can prove about a node | only subscription, publisher, service and lifecycle counts from discovery; `waiting` comes from `/rosout` quotes only |
| H | gpui-component or own widgets | own elements on gpui 0.2.2; a text input is the one element that may need a decision |
