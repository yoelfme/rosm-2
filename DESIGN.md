---
name: ROSM-2 Native Workbench
description: The implemented macOS GPUI workbench visual system, v2.
colors:
  ground: "#1f2429"
  panel: "#262c33"
  raised: "#2d343c"
  line: "#3a424c"
  text: "#e8ecf1"
  text-secondary: "#c9d1db"
  muted: "#9aa5b3"
  deep: "#171b1f"
  amber: "#f0a53a"
  coral: "#ff8a80"
  scene-grid: "#2a3139"
  scene-box-top: "#4d5661"
  scene-box-side-a: "#3b434d"
  scene-box-side-b: "#2e353d"
  scene-box-edge: "#6a7582"
  scene-ground-fill: "#1d2227"
  scene-ground-edge: "#2c333b"
  graph-external-border: "#6a7582"
  axis-x: "#f26d6d"
  axis-y: "#7fd17a"
  axis-z: "#6fa8f5"
  scene-sky: "#0a0f17"
  scrim: "rgba(23, 27, 31, 0.6)"
semantic:
  state-settled: "{colors.text}"
  state-idle: "{colors.muted}"
  state-waiting: "{colors.amber}"
  state-fault: "{colors.coral}"
  severity-info: "{colors.muted}"
  severity-warn: "{colors.amber}"
  severity-error: "{colors.coral}"
  overlay-scan: "{colors.amber}"
  overlay-path: "{colors.text}"
  selection-fill: "{colors.raised}"
  tab-underline: "{colors.text}"
  focus-ring: "{colors.text}"
terminal:
  terminal-background: "{colors.deep}"
  terminal-text: "{colors.text}"
  terminal-cursor: "{colors.text}"
  terminal-selection: "{colors.line}"
  ansi-0: "#66737f"
  ansi-1: "{colors.coral}"
  ansi-2: "#8fd68a"
  ansi-3: "{colors.amber}"
  ansi-4: "#8ab8f5"
  ansi-5: "#d8a3e8"
  ansi-6: "#7fd4de"
  ansi-7: "{colors.text-secondary}"
  ansi-8: "{colors.muted}"
  ansi-9: "#ffaba3"
  ansi-10: "#b3ebae"
  ansi-11: "#ffc46b"
  ansi-12: "#b0d0ff"
  ansi-13: "#ebc4f5"
  ansi-14: "#a6e8ef"
  ansi-15: "#f4f7fa"
colors-light:
  ground: "#eef1f5"
  panel: "#f6f8fa"
  raised: "#fbfcfd"
  line: "#cdd4dc"
  text: "#1f2429"
  text-secondary: "#3a424c"
  muted: "#56616e"
  deep: "#e3e8ee"
  amber: "#8a5300"
  coral: "#b3261e"
  scene-grid: "#c3cbd4"
  scene-box-top: "#c9d0d8"
  scene-box-side-a: "#b5bec8"
  scene-box-side-b: "#a3adb8"
  scene-box-edge: "#7d8894"
  scene-ground-fill: "#e6eaef"
  scene-ground-edge: "#cdd4dc"
  graph-external-border: "#7d8894"
  axis-x: "#c62828"
  axis-y: "#2e7d32"
  axis-z: "#1565c0"
  scene-sky: "#dfe6ee"
  scrim: "rgba(31, 36, 41, 0.34901962)"
terminal-light:
  terminal-background: "{colors.deep}"
  terminal-text: "{colors.text}"
  terminal-cursor: "{colors.text}"
  terminal-selection: "{colors.line}"
  ansi-0: "#4b5562"
  ansi-1: "{colors.coral}"
  ansi-2: "#2d7a2a"
  ansi-3: "{colors.amber}"
  ansi-4: "#1f5fbf"
  ansi-5: "#8e3fa8"
  ansi-6: "#16747f"
  ansi-7: "{colors.text-secondary}"
  ansi-8: "{colors.muted}"
  ansi-9: "#c4362c"
  ansi-10: "#3b8a37"
  ansi-11: "#8f6400"
  ansi-12: "#2b6fd6"
  ansi-13: "#9b4fb8"
  ansi-14: "#1d8390"
  ansi-15: "#12161a"
graph-light:
  frame-border: "#cdd4dc"
  edge-stroke: "#7d8894"
  node-box-border-external: "#7d8894"
type:
  ui-family: "Instrument Sans"
  ui-weights: "400, 500, 600"
  mono-family: "Source Code Pro"
  mono-weights: "400, 500"
  size-body: 13
  size-secondary: 12
  size-command-preview: 11
  size-dialog-title: 15
  size-inspector-subject: 16
  line-height: 1.4
  numerals: "tabular"
  mono-is-for: "ROS identifiers, paths, commands, terminal"
  case: "sentence"
  punctuation: "full stops between thoughts; no em dashes or middle dots in interface text"
geometry:
  radius-control: 3
  radius-elsewhere: 0
  hairline: 1
  button-height: 28
  button-padding-x: 10
  header-height: 40
  launch-bar-height: 44
  sidebar-width: 248
  inspector-width: 312
  bottom-pane-height: 200
  bottom-pane-min-height: 120
  view-tab-strip-height: 36
  bottom-tab-strip-height: 34
  row-padding: "4px 14px"
  panel-padding-x: 14
  inspector-padding-x: 16
  view-padding: "16px 18px"
  section-gap: 12
  heading-gap: 6
  menu-min-width: 240
  dialog-width: 420
  modal-max-width: 860
  wrap-below-width: 900
  swatch: 10
  scan-polar-sketch: 72
log-grid:
  columns: "80px, 80px, 170px, 50px, minmax(0, 1fr)"
  gap: 12
  row-padding: "3px 14px"
tag:
  height: 18
  font-size: 11
  padding-x: 6
  radius: 3
  border: 1
  owned-border: "{colors.text}"
  owned-color: "{colors.text}"
  owned-weight: 500
  external-border: "{colors.line}"
  external-color: "{colors.muted}"
  external-weight: 500
graph:
  frame-background: "{colors.deep}"
  frame-border: "#2c333b"
  frame-height: "fill, minimum 260"
  node-box-width: 160
  node-box-width-long: 200
  node-box-height: 60
  node-box-padding: "8px 10px"
  node-box-fill: "{colors.panel}"
  node-box-border-owned: "1px solid text"
  node-box-border-external: "1px dashed #6a7582"
  topic-box-width: 170
  topic-box-width-long: 220
  topic-box-height: 60
  topic-box-padding: "8px 10px"
  topic-box-fill: "{colors.ground}"
  topic-box-border: "1px solid line"
  edge-stroke: "#6a7582"
  edge-opacity: 0.9
  edge-width: 1.2
  edge-arrowhead: 9
  edge-highlight-stroke: "{colors.amber}"
  edge-highlight-opacity: 1
  edge-highlight-width: 1.8
  selected-box-outline: "2px solid amber"
  selected-box-outline-offset: 2
  selected-box-fill: "{colors.raised}"
  dimmed-box-opacity: 0.35
  dimmed-edge-opacity: 0.3
  zoom-min: 0.25
  zoom-fit-min: 0.75
  zoom-max: 2
  zoom-step: 0.25
  zoom-default: 1
  legend-popover-width: 240
  legend-popover-fill: "{colors.panel}"
  legend-popover-border: "{colors.line}"
typography:
  title:
    fontFamily: "{type.ui-family}"
    fontSize: "16px"
    fontWeight: 600
  body:
    fontFamily: "{type.ui-family}"
    fontSize: "13px"
    fontFeature: "tnum"
  secondary:
    fontFamily: "{type.ui-family}"
    fontSize: "12px"
  output:
    fontFamily: "{type.mono-family}"
    fontSize: "12px"
  terminal:
    fontFamily: "Source Code Pro"
    fontSize: "12px"
    lineHeight: 1.5
    boldWeight: 500
rounded:
  control: "{geometry.radius-control}"
components:
  button:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "8px 12px"
  button-hover:
    backgroundColor: "{colors.raised}"
  button-disabled:
    textColor: "{colors.muted}"
  navigation-selected:
    backgroundColor: "{semantic.selection-fill}"
    textColor: "{colors.text}"
  diagnostic:
    textColor: "{semantic.state-waiting}"
    padding: "8px 16px"
---

# Design System: ROSM-2 Native Workbench

## Overview

ROSM-2 uses a dense, dark engineering workbench built in Rust and GPUI for native macOS, initially Apple Silicon. Bundled Instrument Sans and Source Code Pro, graphite surfaces with amber and coral as the only two colors, visible panel boundaries and persistent diagnostic context support working with actual ROS projects. The accepted direction is workbench A with B's run history; this document records its current implementation without introducing a new brand metaphor.

[PRODUCT.md](PRODUCT.md) remains product authority. The [workspace UX contract](docs/product/workspace-ux.md) owns workflow requirements, including the external-editor boundary. This is a visual baseline extracted from [the native UI](crates/rosm-workbench/src/ui.rs), not evidence that every accepted workflow or accessibility requirement is qualified. Component tokens describe the implemented foundation; future changes must update code and this record together.

**Key Characteristics:**

- Bundled interface and monospace families, and compact, labelled controls.
- Tonal panels and thin separators rather than decorative depth.
- Contextual inspection beside peer task views, with run output retained below.
- Real scene frames and observed metadata; capability limitations remain visible.

## Colors

The palette is graphite with pale text, and amber and coral are the only two chromatic colors. The front matter holds the v2 token set of the [design package](docs/design/ui-v2/04-tokens.json), and the token module [`tokens.rs`](crates/rosm-workbench/src/tokens.rs) holds the same names and values; a test keeps the three the same. The UI reads every color, radius and family from the token module. Every color token is a pair (#356): the `colors` and `terminal` blocks hold the dark values and `colors-light`, `terminal-light` and `graph-light` the light ones, the same cool blue-grey graphite and never pure white, with `amber` and `coral` darkened to WCAG AA (4.5:1) on every light surface. The window follows the macOS appearance; View → Appearance chooses System, Light or Dark for the whole application, title bar included (#359). The header's `Appearance: System` button opens the same choice in the window (#349). `scene-grid`, `scene-sky` and `scene-ground-fill` go to the Scene worker, so its grid, background and the world's ground plane follow the palette over the world's own colours.

**Roles:** the `semantic` block names what a color means. Settled state is `text`, idle state `muted`, a requested or waiting state `amber` and a failure `coral`. `focus-ring` and `tab-underline` are `text`; `selection-fill` is `raised`, which also marks the current task tab and control hover. No color represents a general success status.

**Neutral:** `ground` is the central work area and output background. `panel` is the sidebar, inspector, headers and resting control surface. `raised` is a selected row or tab and the hover fill. `line` separates regions and outlines controls. `text` is primary text, `text-secondary` body copy in views; `muted` carries explanatory text, metadata and unavailable controls. `deep` is the ground of an owned viewport, the scene and the terminal.

**Diagnostics:** an inline diagnostic is `amber` text on the surface it sits on, with no fill. No separate success or warning palette is established here.

**Failure:** a failure is `coral` text with no fill, in the owned-run and world status regions as everywhere. A failed state is told from a warning by color alone.

**Terminal:** `terminal-background`, `terminal-text`, `terminal-cursor`, `terminal-selection` and `ansi-0` to `ansi-15` are the group for the console session's terminal element, the values the designer accepted with changes on #96. `terminal-background` (`#171b1f`) is the deep surface of an owned viewport, the scene ground of the design mock, so the terminal adds no third dark and no blue cast; `terminal-text` (`#e8ecf1`) is its default foreground; `terminal-cursor` is the block cursor, no blink; `terminal-selection` (`#3a424c`) is the fill behind selected text, which keeps its own color. `ansi-0` to `ansi-7` are the normal black, red, green, yellow, blue, magenta, cyan and white of the terminal palette and `ansi-8` to `ansi-15` their bright variants, tuned for the dark visual system. The semantic slots are tied to the mock's colors: `ansi-1` (`#ff8a80`) is its fault red and `ansi-3` (`#f0a53a`) its amber, so a `ros2` WARN in the shell is the color of a warning, with `ansi-11` (`#ffc46b`) the lighter amber; `ansi-8` (`#9aa5b3`) is dim text and `ansi-7` (`#c9d1db`) secondary text; `ansi-0` (`#66737f`) is the dim black that `ls`, `grep` and prompts use for comments, raised above the contrast floor. These slots are the UI tokens by reference: `terminal-background` is `deep`, `terminal-text` and `terminal-cursor` are `text`, `terminal-selection` is `line`, `ansi-1` is `coral`, `ansi-3` is `amber`, `ansi-7` is `text-secondary` and `ansi-8` is `muted`. Every foreground, the cursor included, keeps a contrast of at least 3:1 on `ground` and on `deep`; `terminal-selection` is a fill, not a foreground. The terminal element resolves a color index from the shell to one of these names only; it defines no color of its own, and a 256-color or truecolor request from the shell is painted as sent, outside this group. The group is not a status palette: the diagnostic and failure treatments stay with the workbench.

## Typography

Instrument Sans (400, 500, 600) and Source Code Pro (400, 500) are bundled with the application and registered at startup, so the window looks the same on every Mac. Use Instrument Sans for interface copy with tabular figures on every number, Source Code Pro for ROS identifiers, paths, commands and run output, and the terminal role for the console session: Source Code Pro at 12 units on a line height of 1.5 (18 units), ligatures off, bold rendered at weight 500 and never as a bright color substitution. Body text and controls use the body role; main view titles use the semibold title role. Sidebar and inspector section labels are semibold at body size. The ROSM-2 header uses title size at weight 600, the heaviest bundled weight. There is no separate display face.

The sizes above resolve the application's pinned GPUI 0.2.2 styles with its default 16-unit rem. Values denote logical interface units, not Retina backing pixels. Line height and tracking are inherited; the application does not define separate tokens for them.

## Layout

The current native surface has a header with the workspace identity and the run status, a launch bar, a three-region work area and a persistent output region titled Run output with five tabs: Program, /rosout, Simulation, Workbench and Terminal. The left region lists workspace packages and environment selection; the center contains Packages, Graph, Scene, Runs and Recordings as peer tabs; the right region is the contextual inspector. The inspector and the run output are collapsible: a button in each region header, a View menu item and a keyboard toggle (Cmd-Option-I, Cmd-Option-O) hide or show them, and the collapsed state is remembered per workspace in application settings outside the workspace. Every region is always available, not always mounted. Capabilities is not a tab. It is a read-only in-window modal opened from the Help menu item “Supported capabilities…”: a panel over a 60% `deep` scrim with a Capability, Status, Notes table and Close. The center and inspector have vertical scrolling. Each log tab is a virtualized list of log rows on the `log-grid` columns (stamp, source, node, severity, message): the node truncates with an ellipsis and the message wraps. The stamp is the simulation time while a simulation is open and `wall hh:mm:ss` otherwise. Severity `INFO` is muted, `WARN` amber, `ERROR` coral, and program stdout is `out`. The text is kept verbatim. The list follows newly received lines. The right side of the tab strip holds the run selector (`Run 3, generation 2, current`), whose earlier runs are read back from their run records and labelled historical, the note on earlier runs, and a Filter field that matches severity, node and text. ROSM-2's own lines are under Workbench.

The initial content bounds are 1440 × 900 logical units with a minimum of 820 × 620. The regions take the geometry tokens: header 40, launch bar 44, sidebar 248, inspector 312, view tab strip 36, bottom pane 200 with its 34 tab strip. Below a viewport height of 800 an open bottom pane takes its 120 minimum. A collapsed inspector is not painted, and the tab row ends with its Show button. The center flexes with the remaining width and height, so the active view ends at the bottom pane's top edge. These are implementation thresholds, not a mobile layout contract.

The spacing scale supplies compact control gaps, consistent panel insets and slightly larger main-content insets. Scene height is currently clamped between 160 and 340 units as available window height changes, and the scene takes the width and height a collapsed region frees within those clamps. The output region collapses to its header: the title, the tabs, the run selector, the Filter and the Show button remain, and the log list is dropped.

## Elevation & Depth

Application-owned surfaces are flat. Panel color, one-unit separators, control outlines and the focused border establish hierarchy; the current UI defines no shadows, gradients or animated transitions. The macOS titlebar remains system-owned. Live scene motion depicts runtime state and is not an interface animation token.

## Shapes

Controls use the 3 px control radius and nothing else is rounded: panels, blocks, the status words and the scene image stay rectangular. A one-unit outline separates buttons and the scene viewport from their surroundings. There is no card grid or pill/chip primitive in this implementation.

The rule is "status stays words; ownership gets an outlined tag" (#164). The tag is the only badge-like element and the one exception to the rule that state is a word: `owned` or `external` in a box 18 px high with 11 px text, 6 px side padding, the 3 px control radius and a one-unit border, no fill and no dot. Both tags use weight 500: `owned` has a text-colour border and text; `external` has a line-colour border and muted text (owner decision on #172). It is the same in the sidebar Connected system rows, the Graph diagram's node boxes, the diagram header's selection name and the Inspector header for a node. Every other status, result and kind is still written as words.

## Components

### Controls and peer navigation

One shared labelled control implements actions, view tabs and selectable topic/node/run/entity/parameter rows. It uses the button tokens, a `line` border, `raised` hover background and a `focus-ring` border. Enabled controls accept click and GPUI’s built-in Enter/Space activation; disabled controls use muted text and omit click handlers and focus tracking. Active view tabs use the `selection-fill` background. Selection does not introduce a second button size or type family.

### Value field

The workbench has one text field treatment, used twice: the value field of the parameter inspector and the arguments field under the selected program in the Program picker popover. It is a single line on the `ground` surface with a `line` border, the control radius and the button padding, and the `focus-ring` border of every control. The caret is a two-unit `text` bar and the selection is a `line` fill; the placeholder ("Value" or "No arguments") uses `muted`. Text input goes through the GPUI input handler. Composition text is underlined in the text color. No new token is introduced.

### Packages view

The Packages view is the package table and one explanatory paragraph, nothing else (#165). Each row holds the package name, build type, programs, launch files and last build; the package's readability notes are explanatory lines under its name. Missing dependencies are explanatory lines under the sidebar's Environment row. The launch bar's Program picker is the program name with a chevron; it opens a popover in the hand-made popover treatment of the run selector: "Choose a Python file…", one explanatory line per declared launch argument of the selected launch file (the name, `default {value}` or `required`, and the description), then the arguments field, labelled `Arguments for {program}` with the placeholder "No arguments", the refusal `Arguments: unbalanced quote` in the diagnostic treatment when the text ends inside a quote, and one explanatory line `{index}: {argument}` per argument of the split vector. A second click closes it. State stays a word: no dot, badge, pill, stripe or all-caps label marks a kind, a selection or a note, and no new token is introduced.

### Contextual inspector

The Scene inspector shows the selected entity name, kind, ID, parent, world position in metres and quaternion rotation with explicit XYZW ordering. The compact numerical display rounds to four decimals; “Exact values & pick details” reveals retained structured data. Graph selection shows the topic type, publisher endpoint metadata and a bounded message preview. A selected node shows its fully qualified name with the ownership tag beside it, and the process status line, the words "external or unknown ownership". Under them, the lifecycle section: the title "Lifecycle", the lifecycle status region, the three text lines `Current state: {state}`, `Requested: {transition} {result}, goal {goal}` and `Observed: {observed}`, the endpoint that answered, the ownership words next to the actions, the "Refresh lifecycle" control and one shared labelled control per offered transition with the text `{transition}, goal {goal}`. Under it, the parameter section: the title "Parameters", the parameter status region, the endpoint that answered, the action controls, the value field and one row per parameter with the text `{name}, {type}` and, under it, the last read value, the result word and the read time. The states and strings are the lifecycle and parameter tables in the workbench development document. State and results stay words: no dot, badge, pill, stripe or all-caps label, and no new token is introduced. The ownership tag is the one exception. Empty inspection states explain the selection action. The inspector header holds the “Hide Inspector” button. The inspector remains visible at the narrower layout threshold unless collapsed.

### Scene viewport

The application paints received scene frames in its own rectangular GPUI viewport. Drag orbits or pans as the toolbar's Orbit and Pan mode says, Shift-drag and middle-drag pan, scrolling zooms and right-click requests inspection of the presented frame. Focused arrow keys orbit, Shift and arrow keys pan, plus/minus zoom and zero resets the user camera. The pitch stays between 5 and 89 degrees. The live axis gizmo draws X, Y and Z in `axis-x`, `axis-y` and `axis-z`; the frame chip reads `25/26 fps` in mono, amber below 90 %. Entity buttons below the viewport also select and focus an entity. The toolbar's Overlays menu draws `/scan` points in `overlay-scan`, the `/odom` path of the last 30 s in `overlay-path` and each `/tf` frame's axes in the axis colours; a row whose topic is not on the graph is muted with its reason. While `/scan` is on, the status row reads `Nearest return 0.42 m`, skipping infinite and out-of-range values. The latest `/rosout` line sits at the bottom of the viewport, one mono line cut with an ellipsis. User-camera changes do not alter sensor poses. Frame metadata describes the received frame; screenshots of a fixture do not establish general fidelity or performance.

### Output, diagnostics and history

The output region is persistent across task views and uses the output typography role. Its header holds a tab row of the shared labelled control, Run output and Terminal, the omitted-line count of the run output, and the “Hide run output” or “Show run output” button. Collapsed, the header stays and the body of the selected tab is dropped. The Terminal tab is the console session: a terminal element on the `terminal-background` surface with `terminal-text` and the `ansi-0` to `ansi-15` group, the terminal typography role (the bundled Source Code Pro at 12 units on a line height of 1.5), a block cursor in `terminal-cursor` (hollow while the terminal has no keyboard focus), bold at weight 500, a selection painted as a `terminal-selection` fill behind text that keeps its color, and a status line under it in the state tone with the “Close session” button while the session runs or the “New session” button once the shell has exited. The grid takes the tab's body; the tab row, the status line and the buttons stay at body size. Before any session, and after a refused open, the body holds the explanatory text “No console session. A session is recorded as a run record of kind console: everything the terminal shows is kept, so a secret typed into the shell may land in the record.” in the terminal text color on the terminal surface. The terminal group of the Colors section is the whole palette of the element. Diagnostics appear inline beneath the command row. Historical run selection is explicitly labelled “Historical”; it must remain distinguishable from live observations. Each Runs row is the shared labelled control with the text `{id}, {status}, {size}`, where the size is the stored size of the record or “size unknown”; the row of a console session's record reads `{id}, console, {status}, {size}`, the kind as a word. Under the selected historical record sit the explanatory line `Arguments: {argv}` or “No arguments”, the “Delete run record…” button, a failed delete's original error in the diagnostic treatment, the record and its original output. State and size stay words: no dot, badge, pill, stripe or all-caps label, and no new token.

### Native integration

Workspace, runtime, program and simulation selection use native path prompts. Reset world… opens the reset confirmation in the in-window modal: the title “Reset this simulation run?”, a body that names the run that stops and the runs whose logs are kept, and, in amber, the external nodes discovery listed when it opened. Cancel or Escape closes it without a reset and returns focus to Reset world…; Reset world sends the reset. Delete run record uses a native confirmation at warning level that lists the record id, its stored size, the bags inside the record that are deleted and the bags referenced outside it that stay in place. “Open in editor” keeps source editing in the user's external editor. File, Open workspace… (Cmd-O) opens a workspace; the header has no Open workspace button. The Help menu item “Supported capabilities…” (Cmd-Shift-C) opens the read-only Supported capabilities modal in the window. It is announced as a dialog, takes keyboard focus while open, and Close or Escape returns focus to the control that opened it. The UI includes keyboard traversal and accessibility nodes; visual inspection alone does not certify complete assistive-technology behavior.

## Do's and Don'ts

- **Do** preserve the accepted native workbench direction and external-editor boundary.
- **Do** reuse the existing text, spacing, control and focus treatments when extending the native surface.
- **Do** label historical evidence, unavailable capabilities and observed runtime state explicitly.
- **Do** keep real ROS names, original diagnostic context and authoritative scene data visible.
- **Don't** replace missing observations with decorative scene content or fabricated metadata.
- **Don't** treat a selected view, focus highlight or discovered graph entity as authority over an external process.
- **Don't** promote this implementation snapshot into a claim that the full product or release gates are complete.
