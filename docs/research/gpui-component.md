# Adopting gpui-component for the native workbench

Research date: 2026-10-19. Resolves the evidence question in [Decide whether to adopt gpui-component for the native workbench](https://github.com/yoelfme/rosm-2/issues/74). It does not make the decision. No gpui-component widget was run in a window. No workbench code was changed. Two scratch crates were compiled to measure cost. Their numbers are stated with their limits below.

"Documented" means the cited source was read. "Measured" means the number came from a command run on this machine. "Inference" means a consequence proposed from the evidence. "Unverified" means an experiment is still required.

## Finding

`gpui-component` had a release line that works with `gpui = "=0.2.2"` from crates.io. That line is 0.3.0 through 0.5.1. Its last release was 0.5.1 on 2026-02-05. Every release since 0.6.0 (2026-09-03) depends on `gpui-pre` instead of `gpui`. `gpui-pre` is a separate crate name. It is a weekly snapshot of Zed's GPUI published by the gpui-component maintainer. Cargo cannot unify `gpui-pre` with `gpui`. So the workbench can use gpui-component 0.5.1 and nothing newer while it keeps the pinned crates.io GPUI.

gpui-component 0.5.1 compiles against gpui 0.2.2 on Rust 1.93. It adds 69 crates and about 11 seconds to a cold debug build on this machine. It contains no accessibility code. The workbench's AppKit accessibility bridge would not conflict with it at the native level. The bridge would also not describe any of its controls. The owned scene viewport can live inside its dock area as a panel view. The dock takes over focus of the active panel when a tab is activated. The library's `Root` wrapper binds Tab and Shift-Tab, which the workbench root also handles.

The library's theme has 108 colour slots plus font and radius settings. DESIGN.md has 12 colours. Nine of them have a theme slot. The library's control sizes, paddings and dock chrome are fixed by the library, not by DESIGN.md.

The recommendation at the end is a recommendation for a human decision. It is negative while the workbench stays on gpui 0.2.2. Its boundary is stated.

## Sources and version discipline

- crates.io API, read 2026-10-19: [`gpui-component`](https://crates.io/api/v1/crates/gpui-component), [`gpui`](https://crates.io/api/v1/crates/gpui), [`gpui-pre`](https://crates.io/api/v1/crates/gpui-pre), [`gpui-kit`](https://crates.io/api/v1/crates/gpui-kit), [`gpui-fast`](https://crates.io/api/v1/crates/gpui-fast), and the per-version dependency lists at `https://crates.io/api/v1/crates/gpui-component/<version>/dependencies` for 0.2.0, 0.3.0, 0.3.1, 0.4.0, 0.4.2, 0.5.0, 0.5.1, 0.6.0, 0.6.6, 0.7.0, 0.7.3 and 0.8.0. Owner lists came from the `owner_user` endpoint of each crate.
- GitHub repository: `longbridge/gpui-component` now redirects to [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit). The crates.io record for gpui-component points at the new name. The v0.5.1 manifest still names the old one.
- Source inspected at tag `v0.5.1`, commit [`0f0ab35233212f8f3277028995caf0c41e13ee6c`](https://github.com/longbridge/gpui-kit/tree/0f0ab35233212f8f3277028995caf0c41e13ee6c) (2026-02-05). This is the last release that works with gpui 0.2.2.
- Source inspected at tag `v0.8.0`, commit [`1676826d9d49b90f4d7b6808b69924f58796f6f1`](https://github.com/longbridge/gpui-kit/tree/1676826d9d49b90f4d7b6808b69924f58796f6f1) (2026-10-19). This was the `main` head at research time.
- Release notes: [v0.3.0](https://github.com/longbridge/gpui-kit/releases/tag/v0.3.0), [v0.5.1](https://github.com/longbridge/gpui-kit/releases/tag/v0.5.1), [v0.6.0](https://github.com/longbridge/gpui-kit/releases/tag/v0.6.0), and [`release-notes.md` at v0.8.0](https://github.com/longbridge/gpui-kit/blob/1676826d9d49b90f4d7b6808b69924f58796f6f1/release-notes.md). No file named `CHANGELOG.md` exists at either tag. The task asked for a CHANGELOG. GitHub Releases and `release-notes.md` are what the project uses instead.
- GPUI 0.2.2 documentation: [docs.rs/gpui/0.2.2](https://docs.rs/gpui/0.2.2/gpui/). The page reports version 0.2.2 and 100% documented.
- gpui-pre 0.3.9 source from the local cargo registry, as fetched by cargo for the measurement below. Its crates.io description reads "gpui-pre snapshot of zed@93d7456".
- Workbench source at commit `8876e5f` on this branch: [`crates/rosm-workbench/Cargo.toml`](../../crates/rosm-workbench/Cargo.toml), [`accessibility.rs`](../../crates/rosm-workbench/src/accessibility.rs), [`ui.rs`](../../crates/rosm-workbench/src/ui.rs) and [`DESIGN.md`](../../DESIGN.md).

Line numbers below refer to the tagged commits above.

## Question 1: release pinning and cadence

**Documented.** crates.io has three non-yanked `gpui` releases from Zed: 0.2.0 (2025-10-09), 0.2.1 (2025-10-14) and 0.2.2 (2025-10-22). A 0.1.0 from 2022 is yanked. Its owners are `maxbrunsfeld`, `mikayla-maki` and `MrSubidubi`. No `gpui` release has been published since 2025-10-22. That is 362 days before this report.

**Documented.** The table below is the `gpui` requirement each gpui-component release declares on crates.io. The requirement is what Cargo resolves against. It is the primary fact for this question.

| gpui-component | Published | GPUI dependency on crates.io | Days after the GPUI release it tracks |
|---|---|---|---|
| 0.2.0 | 2025-10-09 | `gpui ^0.2.0` | 0 |
| 0.3.0 | 2025-10-24 | `gpui ^0.2.2` | 2 |
| 0.3.1, 0.4.0, 0.4.1, 0.4.2, 0.5.0 | 2025-10-27 to 2025-12-08 | `gpui ^0.2.2` | — |
| 0.5.1 | 2026-02-05 | `gpui ^0.2.2` | — |
| 0.6.0 | 2026-09-03 | `gpui-pre ^0.3.1` | 0 (gpui-pre 0.3.1 was published 2026-09-03) |
| 0.6.6 | 2026-09-21 | `gpui-pre =0.3.6` | 0 |
| 0.7.0 | 2026-09-28 | `gpui-pre =0.3.7` | 0 |
| 0.7.3 | 2026-10-12 | `gpui-pre =0.3.9` | 0 |
| 0.8.0 | 2026-10-19 | `gpui-pre =0.3.9` | 7 |

Answer to the first half: yes. Releases 0.3.0 through 0.5.1 require `gpui ^0.2.2`. A caret requirement on 0.2.2 resolves to 0.2.2 because no higher 0.2.x exists. It unifies with the workbench's `=0.2.2` pin. **Measured:** a scratch crate with `gpui = "=0.2.2"` and `gpui-component = "=0.5.1"` locks to one `gpui 0.2.2` and compiles.

Answer to the second half: gpui-component tracked crates.io GPUI for one release cycle. 0.2.0 was published the same day as gpui 0.2.0. 0.3.0 followed gpui 0.2.2 by two days. Then crates.io GPUI stopped. gpui-component shipped five more releases on 0.2.2 and then paused for seven months. Since 2026-09-03 it tracks `gpui-pre` on a weekly cadence. gpui-pre 0.3.0 through 0.3.9 were published 2026-09-03, 09-03, 09-03, 09-03, 09-07, 09-14, 09-21, 09-28, 10-05 and 10-12. gpui-pre's sole crates.io owner is `huacnlee`. `huacnlee` is also the sole owner of gpui-component. So the maintainer now publishes the GPUI snapshots the library compiles against.

**Documented.** The v0.8.0 workspace manifest explains the exact pins. Its comment reads: "GPUI comes from the `gpui-pre-*` snapshots of Zed's crates, and any snapshot may change GPUI's API. These requirements are what the published gpui-kit crates carry to crates.io, so they pin the exact snapshot the release was built against: a caret requirement let the weekly release move applications onto a newer snapshot that gpui-component did not compile with (#3156)." The manifest aliases `gpui = { package = "gpui-pre", version = "=0.3.9" }`. It also offers an optional `gpui-fast` backend. [Workspace Cargo.toml at v0.8.0](https://github.com/longbridge/gpui-kit/blob/1676826d9d49b90f4d7b6808b69924f58796f6f1/Cargo.toml)

**Inference.** `gpui-pre` and `gpui` are different package names. Cargo treats them as different crates. Their `App`, `Window`, `Entity` and `FocusHandle` types do not unify. A workbench on `gpui 0.2.2` cannot use gpui-component 0.6.0 or newer. **Measured:** the lockfile of a scratch crate depending on `gpui-kit = "=0.8.0"` contains `gpui-pre 0.3.9` and no `gpui` package.

**Inference.** The compatible line is frozen. Its last change was a macOS `core-text` compile fix on 2026-02-05. Any fix the workbench needs in that line would be the workbench's own fork.

## Question 2: license

**Documented.** Every gpui-component release from 0.3.0-preview1 onward records `Apache-2.0` on crates.io. The repository holds a single `LICENSE-APACHE` file at both tags. At v0.5.1 it reads "Copyright 2024 - 2025 Longbridge". At v0.8.0 it reads "Copyright 2024 - 2026 Longbridge". The v0.5.1 crate manifest declares `license = "Apache-2.0"`. [LICENSE-APACHE at v0.5.1](https://github.com/longbridge/gpui-kit/blob/0f0ab35233212f8f3277028995caf0c41e13ee6c/LICENSE-APACHE)

**Documented.** The GitHub API reports the repository license as `NOASSERTION`. That is GitHub's detector failing on the file name, not a different license. gpui-component 0.1.0 and 0.2.0 record `non-standard` on crates.io. Their license text was not read.

**Documented.** gpui 0.2.2 and gpui-pre 0.3.9 both record `Apache-2.0` on crates.io. The v0.8.0 repository also carries a `LICENSE-DOCS.md`. It was not read.

**Inference.** Apache-2.0 is compatible with the workbench's existing GPUI dependency. The README at v0.8.0 says the example uses Lucide icons and that applications supply their own SVG files named after `IconName`. Icon asset licensing is the application's responsibility and was not audited.

## Question 3: which parts the workbench would use

The question names four parts. Each exists at v0.5.1. The table states what each requires. All paths are under `crates/ui/src/` at v0.5.1.

| Part | Entry points at v0.5.1 | What the workbench must supply |
|---|---|---|
| Dock area with saved layout | `dock/mod.rs`: `DockArea::set_root`, `set_left_dock`, `set_right_dock`, `set_bottom_dock`, `load(&mut self, state: DockAreaState, window, cx) -> Result<()>` (line 898), `dump(&self, cx) -> DockAreaState` (line 927). `dock/state.rs`: `DockAreaState` derives serde `Serialize` and `Deserialize`. `dock/panel.rs`: `register_panel(cx, panel_name, deserialize)` (line 356) rebuilds a panel from its name. `DockEvent::LayoutChanged` (mod.rs line 36) signals when to save. | One view per panel. Each implements `Panel: EventEmitter<PanelEvent> + Render + Focusable` with a `panel_name` (panel.rs lines 54 to 59). A registered deserializer per panel name. A place to store the JSON. |
| Virtualized table | `table/delegate.rs`: `TableDelegate` with `rows_count` (line 21) and `visible_rows_changed(visible_range)` (line 173). `table/state.rs` renders rows through `uniform_list` (line 16) and scrolls columns through `VirtualListScrollHandle` (line 98). | A delegate per table. Column definitions. Cell rendering. |
| Text input | `input/state.rs`: `InputState::new(window, cx)` (line 343). `input/input.rs`: `Input::new(&state)` (line 59). Key context `Input` binds enter, escape, the four arrows, tab and shift-tab (state.rs lines 118 to 128). | An `InputState` entity per field. |
| Dropdown | `select.rs`: `Select<D>` and `SelectState<D: SelectDelegate>` (lines 342 and 358), `SelectItem` (line 36). Key context binds up, down, enter and escape (lines 23 to 31). Its focus handle is a tab stop (line 1041). | A delegate and item type per dropdown. |

**Documented.** Using any part requires `gpui_component::init(cx)` at startup. That call initialises the theme and registers key bindings for about fifteen modules (`lib.rs` lines 97 to 115). The README says the first view in a window "should be a `Root`" (README line 69 at v0.5.1). `Root` owns dialogs, sheets and notifications. It binds `tab` and `shift-tab` in context `Root` (`root.rs` lines 21 and 22).

**Documented.** Today the workbench has no table, no text input and no dropdown. Its controls are one shared labelled control (DESIGN.md, "Controls and peer navigation"). Its layout is a fixed three-region work area with width thresholds (DESIGN.md, "Layout"). Workspace, runtime and program selection use native path prompts, not dropdowns (DESIGN.md, "Native integration").

**Inference.** The dock area is the only one of the four parts that replaces something the workbench already has. The other three would be new surfaces. Whether the accepted workbench contract needs them is a product question. It is outside this report.

## Question 4: the owned viewport, focus and accessibility inside the dock

### The custom element can live in a panel

**Documented.** The viewport is a `div` with `track_focus(&self.camera_focus)`, a `tab_index`, mouse handlers, an `on_key_down` listener for arrows, plus, minus and zero, and a `canvas` child. The canvas paint callback calls `window.paint_image(bounds, ..., image, 0, false)` with the owned `RenderImage` and pushes an accessibility node with the visible bounds (`ui.rs` lines 340 to 450). This is ordinary GPUI 0.2.2 element code.

**Documented.** A dock panel is a GPUI view that implements `Render`. The dock places the active panel's rendered element inside a `TabPanel` (`tab_panel.rs` lines 1176 to 1198). No restriction on element types was found in `dock/`.

**Inference.** The viewport can render unchanged inside a view that implements `Panel`. `paint_image` works wherever a canvas paints. The transport in ADR 0002 is untouched by this. Layout clamping of the scene height (DESIGN.md, "Layout") would move from the workbench's thresholds to the dock's resizable panels.

### Keyboard focus

**Documented.** `TabPanel::focus_handle` returns the active panel's focus handle when a panel is active (`tab_panel.rs` lines 1167 to 1172). `focus_active_panel` calls `active_panel.focus_handle(cx).focus(window)` (lines 1091 to 1095). The tab panel renders with `.track_focus(&focus_handle).tab_group()` (lines 1191 and 1192).

**Inference.** The dock decides which handle receives focus when a tab is activated. The viewport panel would choose whether `Panel::focus_handle` returns `camera_focus` or a container handle. Either choice is possible. The current behaviour, where only a click or the entity buttons focus the camera, would change on tab activation.

**Documented.** The dock registers no key bindings at v0.5.1. `dock::init` and `PanelRegistry::init` register nothing (`dock/mod.rs` line 25, `dock/panel.rs` line 309). `TabPanel` handles `ToggleZoom` and `ClosePanel` actions from its own buttons (`tab_panel.rs` lines 1160 and 1161). The library's arrow-key bindings belong to the contexts `Input`, `Select`, `List`, `Tree`, `PopupMenu`, `AppMenuBar` and `NumberInput`. They match only while an element with that context is focused.

**Documented.** The workbench root element has context `Workbench` and an `on_key_down` listener. On `tab` it cycles focus through its own registry of enabled controls and calls `cx.stop_propagation()` (`ui.rs` lines 1074 to 1098). The library's `Root` binds `tab` and `shift-tab` to its own `Tab` and `TabPrev` actions in context `Root`.

**Inference.** Two Tab traversals would exist in one window. GPUI resolves key bindings against the focused element's context path and also delivers `on_key_down` events. Which handler runs first, and whether `stop_propagation` in the listener suppresses the action, was not tested. The arrow keys in the viewport are unaffected, because the viewport listener stops propagation and no library context is focused at that moment.

### Accessibility

**Documented.** `crates/ui/src` at v0.5.1 contains no `NSAccessibility`, `accesskit`, `objc` or `msg_send` usage. Its manifest has no `accesskit`, `objc` or `cocoa` dependency. gpui 0.2.2 declares no `accesskit` dependency. So nothing in gpui-component 0.5.1 touches the AppKit accessibility tree.

**Documented.** The workbench bridge retains the GPUI `NSView` from the raw window handle, marks it an `AXGroup`, and replaces its accessibility children on every update (`accessibility.rs` lines 97 to 118 and `update_nodes`). It also swaps the view's class to a subclass that answers `accessibilityFocusedUIElement` (`install_focus_delegate`, lines 172 to 220). The nodes it publishes are the ones the workbench's own canvases push during paint (`ui.rs` lines 263 to 310 and 426 to 440). The bridge validation record states that the integrated window was not exercised ([phase2-accessibility.md](../validation/phase2-accessibility.md)).

**Inference.** There is no native-level conflict with gpui-component 0.5.1. There is a coverage gap. Dock tabs, inputs, dropdowns and table rows would paint without pushing nodes. VoiceOver would not see them. Closing the gap means collecting bounds, labels, enabled state and focus state from library components the workbench does not own. Whether those components expose enough for that was not checked.

**Documented, outside the compatible line.** gpui-pre 0.3.9 declares `accesskit ^0.24` and contains `src/window/a11y.rs` and `src/_accessibility.rs`. gpui-base at v0.8.0 sets AccessKit roles and labels on its controls and tests them. The v0.8.0 README says "AccessKit roles, names, states, relationships, and actions are built into the interaction layer". No `accesskit_macos` dependency was found in gpui-pre 0.3.9 or gpui-pre-platform 0.3.9. No file under gpui-pre's `src/platform/mac` mentions accessibility. How the GPUI accessibility tree reaches AppKit was therefore not located.

**Inference.** If a future GPUI installs its own accessibility children on the same `NSView`, the workbench bridge and GPUI would overwrite each other's children and disagree on the focused element. That is a real conflict. It only applies after a move off gpui 0.2.2. It is unverified.

## Question 5: build-time and dependency-closure cost

**Measured** on this machine. Apple M4 Max, 14 cores, macOS 27, `rustc 1.93.0`. Each crate was an empty `fn main() {}` with the dependencies shown. `cargo fetch` ran first. Each build was `cargo build --locked --offline` into a fresh target directory with the workbench's `[profile.dev] debug = 0`. Closure counts are `cargo tree --target aarch64-apple-darwin -e normal,build` with duplicates removed.

| Scratch crate | Dependencies | Lockfile packages | macOS closure | Crates compiled | Cold debug build | Target directory |
|---|---|---|---|---|---|---|
| baseline | `gpui =0.2.2` (`font-kit`, `runtime_shaders`, no defaults), `image =0.25.10`, `objc =0.2.7`, `raw-window-handle =0.6.2` | 609 | 439 | 439 | 27 s | 1.1 GB |
| with gpui-component | baseline plus `gpui-component =0.5.1` | 762 | 508 | 508 | 38 s | 1.4 GB |
| gpui-kit 0.8.0 | `gpui-kit =0.8.0` alone | 799 | 414 | not completed | not measured | not measured |

The gpui-kit 0.8.0 build stopped after 87 crates with "No space left on device". The host disk was full. It was not rerun. Its lockfile and closure numbers are valid because they come from resolution, not compilation.

**Inference from the measurement.** gpui-component 0.5.1 adds 69 crates to the macOS build. It adds about 11 seconds, or 41 percent, to a 27-second cold build. It adds about 0.3 GB of build artifacts. These are empty-program numbers. The real workbench adds its own four crates on top. The ratio is the useful figure, not the seconds.

**Documented.** gpui-component 0.5.1 depends on `gpui` with default features. gpui 0.2.2's `default` feature enables `font-kit`, `wayland`, `x11` and `windows-manifest`. **Measured:** in the combined crate, Cargo enabled `wayland`, `x11` and their optional dependencies on `gpui` even though the workbench manifest says `default-features = false`. Feature unification works that way. The macOS closure of 508 already includes whatever those features pull onto the macOS target. Which of the 69 added crates come from those features and which from gpui-component's own list was not separated.

**Documented.** gpui-component 0.5.1's own direct dependencies include `ropey`, `sum-tree`, `smol`, `notify`, `rust-i18n`, `schemars`, `regex`, `uuid`, `itertools` and `unicode-segmentation`. `tree-sitter` grammars and `wry` are optional and off by default. [crates/ui/Cargo.toml at v0.5.1](https://github.com/longbridge/gpui-kit/blob/0f0ab35233212f8f3277028995caf0c41e13ee6c/crates/ui/Cargo.toml)

**Unverified.** Binary size. An empty program links none of the library, so it says nothing about the final executable. Incremental build cost was not measured.

## Question 6: how much of DESIGN.md it would override

**Documented.** DESIGN.md defines 12 colour tokens, three typography roles, one radius, five spacing values and five component rules. Its button is `panel` background, `text` colour, body typography, 6 px radius and `8px 12px` padding. It says application surfaces are flat with no shadows.

**Documented.** gpui-component's `ThemeColor` has 108 `Hsla` fields (`theme/theme_color.rs` at v0.5.1). The `Theme` struct adds `font_family` (default `.SystemUIFont`), `font_size` (16 px), `mono_font_family` (Menlo on macOS), `mono_font_size` (13 px), `radius` (6 px), `radius_lg` (8 px), `shadow` (true), `scrollbar_show` and tile settings (`theme/mod.rs` lines 40 to 80 and 183 to 207). Components read these through `cx.theme()` (`button/button.rs` lines 626 to 682). Button heights and paddings are fixed per size variant: default is `h_8().px_4()`, small is `h_6().px_3()`, extra small is `h_5().px_1()` (`button/button.rs` lines 480 to 483).

**Inference.** The mapping below shows which DESIGN.md tokens have a theme slot. It is a proposal, not a tested theme.

| DESIGN.md token | Theme slot | Note |
|---|---|---|
| `base` | `background` | direct |
| `panel` | `sidebar`, `secondary`, `popover` | one value into several slots |
| `line` | `border`, `sidebar_border`, `table_row_border` | one value into several slots |
| `text` | `foreground` | direct |
| `muted` | `muted_foreground` | direct |
| `accent` | `ring` | focus ring. Whether `primary` should also take it is a design choice |
| `selected-view` | `tab_active`, `list_active` | the dock tab bar reads `tab_*` |
| `control-hover` | `secondary_hover` | direct |
| `disabled-text` | none found | disabled rendering is library-defined |
| `viewport` | none | application-owned surface, unaffected |
| `diagnostic-background`, `diagnostic-text` | `warning`, `warning_foreground` | approximate |

Nine of 12 colours have a slot. The remaining 96 or so theme fields would carry library defaults unless the workbench sets them. `font_size` must be set to 14 px to match the body role. `shadow` must be set to false to match "no shadows". The radius already matches. The title role and the header weight stay application code.

**Inference.** The five spacing values and the component rules are where the override is largest. The library decides the padding inside inputs, dropdowns, table cells, dock tab bars and buttons. No library button size reproduces `8px 12px`. DESIGN.md's rule that one shared labelled control implements actions, view tabs and rows would stop being true for every surface that becomes a library table row, dock tab or dropdown. DESIGN.md's own rule requires that code and the record change together.

**Unverified.** Whether `.SystemUIFont` and `.AppleSystemUIFont` resolve to the same face on macOS 27. Whether the library's focus ring matches the current one-unit `accent` border.

## What this report could not verify

- Runtime behaviour. gpui-component 0.5.1 was compiled, not run. Rendering, hit testing and the dock in a live window on macOS 27 with gpui 0.2.2 were not exercised.
- The order in which GPUI 0.2.2 resolves the `Root` Tab binding against the workbench's `on_key_down` Tab handler.
- Whether library components expose enough geometry and state for the workbench bridge to publish accessibility nodes for them.
- Where gpui-pre's accessibility tree reaches AppKit, and whether it would collide with the bridge.
- Binary size for any configuration. Build time for gpui-kit 0.8.0. Build-time delta on the real workbench.
- Whether Zed will publish `gpui` above 0.2.2 to crates.io. Whether gpui-component will ever return to crates.io `gpui`.
- The license text of gpui-component 0.1.0 and 0.2.0, the contents of `LICENSE-DOCS.md`, and icon asset licensing.
- The table's claimed capacity of hundreds of thousands of rows (README at v0.8.0).
- Font family equivalence between the two system font names.

## Recommendation and its boundary

This is a recommendation for a human decision. The issue states that a negative result keeps the current approach.

**Recommendation:** do not adopt gpui-component while the workbench depends on `gpui = "=0.2.2"` from crates.io.

The reasons, in order of weight:

1. The only compatible line is 0.3.0 to 0.5.1. It has had no release since 2026-02-05. Upstream moved to weekly `gpui-pre` snapshots and will not fix that line. Adopting it means adopting a fork the project maintains alone.
2. gpui-component 0.5.1 brings no accessibility. The workbench bridge would describe its own controls and none of the library's. The accessibility work in Phase 2 would cover less of the window, not more.
3. The dock is the only one of the four parts that replaces existing workbench code. The other three are new surfaces the accepted contract does not yet require.
4. The build cost is moderate and is not the deciding factor. 69 crates and about 41 percent on a cold build are affordable if the other reasons change.
5. Feature unification silently re-enables gpui's `wayland` and `x11` features. That is a maintenance surprise, not a blocker.

**Boundary.** This recommendation ends if the project decides to leave crates.io `gpui 0.2.2` for a Zed snapshot. That is a separate decision with its own costs. If it is taken, `gpui-kit` 0.8.0 or later becomes the relevant candidate. It carries AccessKit in its interaction layer, dock layout serialisation, and an unstyled `gpui-base` layer that could carry DESIGN.md without the styled components. At that point the workbench bridge in `accessibility.rs` must be re-evaluated against GPUI's own accessibility tree before any accessibility claim is repeated.

**Bounded reuse that does not require adoption.** The dock state shape in `dock/state.rs` and the `Panel` trait in `dock/panel.rs` are a worked example of serialisable layout for GPUI. Reading them as a design reference costs nothing. Copying code requires the Apache-2.0 notice.

## Decisions exposed by this investigation

- Does the accepted workbench contract require a user-rearrangeable, persisted layout, or is the fixed three-region layout with thresholds the contract?
- Does the first release need a text input, a dropdown or a table at all, given native path prompts and the current labelled rows?
- Is staying on crates.io `gpui 0.2.2` a fixed constraint for the first release, or is a Zed snapshot an option the project will evaluate?
- If library controls are ever adopted, is partial VoiceOver coverage acceptable for a release, or must every interactive control be reachable?

These choices remain open. This report supports answering them. It does not assume the answers.
