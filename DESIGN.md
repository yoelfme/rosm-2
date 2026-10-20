---
name: ROSM-2 Native Workbench
description: The implemented macOS GPUI workbench visual system.
colors:
  base: "#171d24"
  panel: "#202832"
  line: "#384655"
  text: "#e7edf3"
  muted: "#b5c3d0"
  accent: "#9ad9e5"
  disabled-text: "#81909f"
  selected-view: "#354c59"
  control-hover: "#303e4c"
  viewport: "#11171e"
  diagnostic-background: "#3b2d24"
  diagnostic-text: "#ffd5ae"
  failure-background: "#3b2626"
  failure-text: "#ffb4ad"
  terminal-background: "#171b1f"
  terminal-text: "#e8ecf1"
  terminal-cursor: "#e8ecf1"
  terminal-selection: "#3a424c"
  ansi-0: "#66737f"
  ansi-1: "#ff8a80"
  ansi-2: "#8fd68a"
  ansi-3: "#f0a53a"
  ansi-4: "#8ab8f5"
  ansi-5: "#d8a3e8"
  ansi-6: "#7fd4de"
  ansi-7: "#c9d1db"
  ansi-8: "#9aa5b3"
  ansi-9: "#ffaba3"
  ansi-10: "#b3ebae"
  ansi-11: "#ffc46b"
  ansi-12: "#b0d0ff"
  ansi-13: "#ebc4f5"
  ansi-14: "#a6e8ef"
  ansi-15: "#f4f7fa"
typography:
  title:
    fontFamily: ".AppleSystemUIFont"
    fontSize: "18px"
    fontWeight: 600
  body:
    fontFamily: ".AppleSystemUIFont"
    fontSize: "14px"
  output:
    fontFamily: "Menlo"
    fontSize: "12px"
  terminal:
    fontFamily: "Source Code Pro"
    fallbackFamily: "Menlo"
    fontSize: "12px"
    lineHeight: 1.5
    boldWeight: 500
rounded:
  control: "6px"
spacing:
  tab-gap: "4px"
  control-gap: "8px"
  content-gap: "12px"
  panel-inset: "16px"
  content-inset: "20px"
components:
  button:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "8px 12px"
  button-hover:
    backgroundColor: "{colors.control-hover}"
  button-disabled:
    textColor: "{colors.disabled-text}"
  navigation-selected:
    backgroundColor: "{colors.selected-view}"
    textColor: "{colors.text}"
  diagnostic:
    backgroundColor: "{colors.diagnostic-background}"
    textColor: "{colors.diagnostic-text}"
    padding: "8px 16px"
---

# Design System: ROSM-2 Native Workbench

## Overview

ROSM-2 uses a dense, dark engineering workbench built in Rust and GPUI for native macOS, initially Apple Silicon. System typography, restrained cyan emphasis, visible panel boundaries and persistent diagnostic context support working with actual ROS projects. The accepted direction is workbench A with B's run history; this document records its current implementation without introducing a new brand metaphor.

[PRODUCT.md](PRODUCT.md) remains product authority. The [workspace UX contract](docs/product/workspace-ux.md) owns workflow requirements, including the external-editor boundary. This is a visual baseline extracted from [the native UI](crates/rosm-workbench/src/ui.rs), not evidence that every accepted workflow or accessibility requirement is qualified. Component tokens describe the implemented foundation; future changes must update code and this record together.

**Key Characteristics:**

- Native system text and compact, labelled controls.
- Tonal panels and thin separators rather than decorative depth.
- Contextual inspection beside peer task views, with run output retained below.
- Real scene frames and observed metadata; capability limitations remain visible.

## Colors

The palette is cool charcoal with pale text and restrained cyan emphasis. Frontmatter contains the extracted values; names follow their implementation roles.

**Primary:** `accent` marks keyboard focus and the Historical label. `selected-view` identifies the current task tab. Neither represents a general success status.

**Neutral:** `base` is the central work area and output background. `panel` is the sidebar, inspector, headers and resting control surface. `line` separates regions and outlines controls. `text` is primary text; `muted` carries explanatory text and metadata; `disabled-text` marks unavailable controls. `control-hover` supplies enabled-control hover feedback. `viewport` is the scene surface before an image covers it.

**Diagnostics:** `diagnostic-background` and `diagnostic-text` are the existing warm inline diagnostic treatment. The amber state tone uses `diagnostic-text` alone. No separate success or warning palette is established here.

**Failure:** `failure-background` and `failure-text` are the treatment for the coral tone of the owned-run and world status regions. The pair keeps the relationship of the diagnostic pair: a dark red background close to the panel lightness and a pale red text color readable on it. A failed state is told from a warning by color alone.

**Terminal:** `terminal-background`, `terminal-text`, `terminal-cursor`, `terminal-selection` and `ansi-0` to `ansi-15` are the group for the console session's terminal element, the values the designer accepted with changes on #96. `terminal-background` (`#171b1f`) is the deep surface of an owned viewport, the scene ground of the design mock, so the terminal adds no third dark and no blue cast; `terminal-text` (`#e8ecf1`) is its default foreground; `terminal-cursor` is the block cursor, no blink; `terminal-selection` (`#3a424c`) is the fill behind selected text, which keeps its own color. `ansi-0` to `ansi-7` are the normal black, red, green, yellow, blue, magenta, cyan and white of the terminal palette and `ansi-8` to `ansi-15` their bright variants, tuned for the dark visual system. The semantic slots are tied to the mock's colors: `ansi-1` (`#ff8a80`) is its fault red and `ansi-3` (`#f0a53a`) its amber, so a `ros2` WARN in the shell is the color of a warning, with `ansi-11` (`#ffc46b`) the lighter amber; `ansi-8` (`#9aa5b3`) is dim text and `ansi-7` (`#c9d1db`) secondary text; `ansi-0` (`#66737f`) is the dim black that `ls`, `grep` and prompts use for comments, raised above the contrast floor. These are not the `failure-text` and `diagnostic-text` tokens of the inline treatments, which are paler. Every foreground, the cursor included, keeps a contrast of at least 3:1 on `base` and on `terminal-background`; `terminal-selection` is a fill, not a foreground. The terminal element resolves a color index from the shell to one of these names only; it defines no color of its own, and a 256-color or truecolor request from the shell is painted as sent, outside this group. The group is not a status palette: the diagnostic and failure treatments stay with the workbench.

## Typography

Use the macOS system family for interface copy, Menlo for run output and the terminal role for the console session: Source Code Pro at 12 units on a line height of 1.5 (18 units), ligatures off, bold rendered at weight 500 and never as a bright color substitution. When Source Code Pro is not installed the terminal falls back to Menlo on the same line. Body text and controls use the body role; main view titles use the semibold title role. Sidebar and inspector section labels are semibold at body size. The ROSM-2 header uses title size at bold weight (700). There is no separate display face.

The sizes above resolve the application's pinned GPUI 0.2.2 styles with its default 16-unit rem. Values denote logical interface units, not Retina backing pixels. Line height and tracking are inherited; the application does not define separate tokens for them.

## Layout

The current native surface has a workspace header, a wrapping command row, a three-region work area and a persistent output region with two tabs, Run output and Terminal. The left region lists workspace packages and environment selection; the center contains Packages, Graph, Scene, Runs and Recordings as peer tabs; the right region is the contextual inspector. The inspector and the run output are collapsible: a button in each region header, a View menu item and a keyboard toggle (Cmd-Option-I, Cmd-Option-O) hide or show them, and the collapsed state is remembered per workspace in application settings outside the workspace. Every region is always available, not always mounted. Capabilities is not a tab. It is a read-only window opened from the Help menu with the same text, spacing and separator treatment as a center view. The center and inspector have vertical scrolling. Run output has its own scroll area and follows newly received log lines.

The initial content bounds are 1380 × 900 logical units with a minimum of 820 × 620. Below a viewport width of 1050, sidebar/inspector widths change from 210/300 to 160/250; neither is removed by the threshold. A collapsed inspector is not painted, and the tab row ends with its Show button. The output region changes from 180 to 110 units below a viewport height of 800. Tabs and control groups wrap; the central region flexes with the remaining width. These are observed implementation thresholds, not a mobile layout contract.

The spacing scale supplies compact control gaps, consistent panel insets and slightly larger main-content insets. Scene height is currently clamped between 160 and 340 units as available window height changes, and the scene takes the width and height a collapsed region frees within those clamps. The output region collapses to its header: the title, the omitted-line count and the Show button remain, and the log list is dropped.

## Elevation & Depth

Application-owned surfaces are flat. Panel color, one-unit separators, control outlines and the focused border establish hierarchy; the current UI defines no shadows, gradients or animated transitions. The macOS titlebar remains system-owned. Live scene motion depicts runtime state and is not an interface animation token.

## Shapes

Controls use gently rounded corners from the control radius. Panels and the scene image remain rectangular. A one-unit outline separates buttons and the scene viewport from their surroundings. There is no card grid or pill/chip primitive in this implementation.

## Components

### Controls and peer navigation

One shared labelled control implements actions, view tabs and selectable topic/node/run/entity/parameter rows. It uses the button tokens, a `line` border, hover background and an `accent` focus border. Enabled controls accept click and GPUI’s built-in Enter/Space activation; disabled controls use muted text and omit click handlers and focus tracking. Active view tabs use the selected-view background. Selection does not introduce a second button size or type family.

### Value field

The workbench has one text field treatment, used twice: the value field of the parameter inspector and the arguments field under the selected program in the Packages view. It is a single line on the `base` surface with a `line` border, the control radius and the button padding, and the `accent` focus border of every control. The caret is a two-unit `accent` bar and the selection is `accent` at one quarter opacity; the placeholder ("Value" or "No arguments") uses `muted`. Text input goes through the GPUI input handler. Composition text is underlined in the text color. No new token is introduced.

### Packages view

Each package block lists the package name, its path and one row per entry point. The row is the shared labelled control with the text `{name} · {kind}`, where the kind is `console script`, `launch file` or `executable`. A disabled row carries its reason as explanatory text under it. The selected row is followed by the text "Selected program" and one explanatory line per declared launch argument: the name, `default {value}` or `required`, and the description. Under them sits the arguments field, labelled `Arguments for {program}` with the placeholder "No arguments", then the refusal `Arguments: unbalanced quote` in the diagnostic treatment when the text ends inside a quote, and one explanatory line `{index} · {argument}` per argument of the split vector. A program chosen with the picker has no row, so its arguments field follows the package list. Readability notes close the block. State stays a word: no dot, badge, pill, stripe or all-caps label marks a kind, a selection or a note, and no new token is introduced.

### Contextual inspector

The Scene inspector shows the selected entity name, kind, ID, parent, world position in metres and quaternion rotation with explicit XYZW ordering. The compact numerical display rounds to four decimals; “Exact values & pick details” reveals retained structured data. Graph selection shows the topic type, publisher endpoint metadata and a bounded message preview. A selected node shows its fully qualified name and the process status line, the words "external or unknown ownership". Under them, the lifecycle section: the title "Lifecycle", the lifecycle status region, the three text lines `Current state · {state}`, `Requested · {transition} {result} · goal {goal}` and `Observed · {observed}`, the endpoint that answered, the ownership words next to the actions, the "Refresh lifecycle" control and one shared labelled control per offered transition with the text `{transition} · goal {goal}`. Under it, the parameter section: the title "Parameters", the parameter status region, the endpoint that answered, the action controls, the value field and one row per parameter with the text `{name} · {type}` and, under it, the last read value, the result word and the read time. The states and strings are the lifecycle and parameter tables in the workbench development document. State and results stay words: no dot, badge, pill, stripe or all-caps label, and no new token is introduced. Empty inspection states explain the selection action. The inspector header holds the “Hide inspector” button. The inspector remains visible at the narrower layout threshold unless collapsed.

### Scene viewport

The application paints received scene frames in its own rectangular GPUI viewport. Drag orbits, Shift-drag pans, scrolling zooms and right-click requests inspection of the presented frame. Focused arrow keys orbit, plus/minus zoom and zero resets the user camera. Entity buttons below the viewport also select and focus an entity. User-camera changes do not alter sensor poses. Frame metadata describes the received frame; screenshots of a fixture do not establish general fidelity or performance.

### Output, diagnostics and history

The output region is persistent across task views and uses the output typography role. Its header holds a tab row of the shared labelled control, Run output and Terminal, the omitted-line count of the run output, and the “Hide run output” or “Show run output” button. Collapsed, the header stays and the body of the selected tab is dropped. The Terminal tab is the console session: a terminal element on the `terminal-background` surface with `terminal-text` and the `ansi-0` to `ansi-15` group, the terminal typography role (Source Code Pro at 12 units on a line height of 1.5, Menlo when it is not installed), a block cursor in `terminal-cursor` (hollow while the terminal has no keyboard focus), bold at weight 500, a selection painted as a `terminal-selection` fill behind text that keeps its color, and a status line under it in the state tone with the “Close session” button while the session runs or the “New session” button once the shell has exited. The grid takes the tab's body; the tab row, the status line and the buttons stay at body size. Before any session, and after a refused open, the body holds the explanatory text “No console session. A session is recorded as a run record of kind console: everything the terminal shows is kept, so a secret typed into the shell may land in the record.” in the terminal text color on the terminal surface. The terminal group of the Colors section is the whole palette of the element. Diagnostics appear inline beneath the command row. Historical run selection is explicitly labelled “Historical”; it must remain distinguishable from live observations. Each Runs row is the shared labelled control with the text `{id}  ·  {status}  ·  {size}`, where the size is the stored size of the record or “size unknown”; the row of a console session's record reads `{id}  ·  console  ·  {status}  ·  {size}`, the kind as a word. Under the selected historical record sit the explanatory line `Arguments · {argv}` or “No arguments”, the “Delete run record…” button, a failed delete's original error in the diagnostic treatment, the record and its original output. State and size stay words: no dot, badge, pill, stripe or all-caps label, and no new token.

### Native integration

Workspace, runtime, program and simulation selection use native path prompts. Reset uses a native confirmation explaining effects on owned programs, recording, world time and external nodes. Delete run record uses a native confirmation at the same warning level that lists the record id, its stored size, the bags inside the record that are deleted and the bags referenced outside it that stay in place. “Open in editor” keeps source editing in the user's external editor. The Help menu item “Capabilities…” (Cmd-Shift-C) opens one read-only window titled “Capabilities” that lists the static capability table; a second request brings the open window forward and Cmd-W closes it. The UI includes keyboard traversal and accessibility nodes; visual inspection alone does not certify complete assistive-technology behavior.

## Do's and Don'ts

- **Do** preserve the accepted native workbench direction and external-editor boundary.
- **Do** reuse the existing text, spacing, control and focus treatments when extending the native surface.
- **Do** label historical evidence, unavailable capabilities and observed runtime state explicitly.
- **Do** keep real ROS names, original diagnostic context and authoritative scene data visible.
- **Don't** replace missing observations with decorative scene content or fabricated metadata.
- **Don't** treat a selected view, focus highlight or discovered graph entity as authority over an external process.
- **Don't** promote this implementation snapshot into a claim that the full product or release gates are complete.
