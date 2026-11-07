use crate::backend::{Command, Controller, Startup, StateRevision};
use crate::console::{
    CLOSE_SESSION_ACTION, CLOSE_WINDOW_BUTTONS, CLOSE_WINDOW_DETAIL, CLOSE_WINDOW_TITLE,
    CONSOLE_EMPTY_STATE, CONSOLE_STATUS_ID, CellColor, NEW_SESSION_ACTION, PTY_OPEN_FAILED, Pty,
    Session, Snapshot, TERMINAL_BOLD_WEIGHT, TERMINAL_FONT_SIZE, TERMINAL_GROUP_ID,
    TERMINAL_GROUP_LABEL, TERMINAL_LINE_HEIGHT, TERMINAL_START_FAILED, cell_at, cell_rgb,
    console_message, encode_key, selection_status,
};
use crate::layout::{
    CLOCK_WALL_BELOW_WIDTH, Layout, OutputTab, Splitter, Thresholds, banner_line,
    inline_diagnostics, journal_path, letterbox, region_sizes,
};
use crate::overlays::SceneOverlay;
use crate::run_record::{DELETE_ACTION, arguments_line, delete_dialog, public_arguments};
use crate::settings::{
    Appearance, PendingArguments, SelectionEntry, SelectionWrite, SentArguments, SettingsStore,
};
use crate::state::{Axis, drag_command};
use crate::state::{
    CAPABILITIES, CameraAction, EVALUATION_RUN, EVALUATION_TITLE, EXTERNAL_OWNERSHIP,
    FailureAction, GENERATION_TOOLTIP, GraphSelection, Inspector, LAUNCH_FORM_BODY,
    LAUNCH_FORM_OPEN, LAUNCH_FORM_TITLE, LogLine, Modal, ModalState, NO_ARGUMENTS, OwnershipTag,
    ProgramIdentity, ResetDialog, SHORTCUTS_EMPTY, SIDEBAR_CAPABILITIES, SUPPORTED_CAPABILITIES,
    SceneView, SelectedNode, StartOperation, StatusNode, Tone, View, WorkbenchState, World,
    arguments_field_label, capability_tone, choose_launch_value, join_arguments,
    launch_argument_row, launch_form_pairs, shortcuts_matching,
};
use crate::tokens::{
    self, PANEL_PADDING_X, ROW_PADDING, SIZE_BODY, SIZE_SECONDARY, VIEW_PADDING, palette as theme,
};
use crate::views;
use gpui::{prelude::*, *};
use rosm_scene::CameraCommand;
use rosm_workbench::accessibility::{
    Accessibility, Action as AxAction, MODAL_CLOSE, MODAL_CONFIRM, Node as AxNode, Role as AxRole,
    capabilities_modal_nodes, in_modal, reset_modal_nodes,
};
use serde_json::Value;
use std::{
    borrow::Cow,
    cell::Cell,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use std::{cell::RefCell, collections::BTreeMap};

actions!(
    workbench,
    [
        Quit,
        CloseWindow,
        ShowCapabilities,
        ToggleInspector,
        ToggleRunOutput,
        ToggleSidebar,
        ToggleSplit,
        OpenWorkspace,
        ShowShortcuts,
        ShowAbout,
        AppearanceSystem,
        AppearanceLight,
        AppearanceDark,
        ViewKey1,
        ViewKey2,
        ViewKey3,
        ViewKey4,
        ViewKey5
    ]
);

/// The interface family with tabular figures on every number (#143).
fn ui_font() -> Font {
    Font {
        family: tokens::UI_FAMILY.into(),
        features: FontFeatures(Arc::new(vec![(tokens::TABULAR_FEATURE.into(), 1)])),
        fallbacks: None,
        weight: FontWeight::NORMAL,
        style: FontStyle::Normal,
    }
}
/// The height of one sidebar row: 4 px above and below a 13 px line (#148).
const SIDEBAR_ROW: f32 = tokens::ROW_PADDING[0] * 2. + SIZE_BODY * tokens::LINE_HEIGHT;
/// `1 node`, `3 nodes`: a sidebar heading's count.
/// The outlined ownership tag (#166): the same geometry for both kinds,
/// which differ only in border, text color and weight.
fn ownership_tag(tag: OwnershipTag) -> Div {
    scaled_tag(tag, 1.)
}

/// The tag inside a diagram box, scaled with the diagram's zoom (#169).
fn scaled_tag(tag: OwnershipTag, zoom: f32) -> Div {
    let style = tokens::tag(tag == OwnershipTag::Owned);
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .h(px(tokens::TAG_HEIGHT * zoom))
        .px(px(tokens::TAG_PADDING_X * zoom))
        .rounded(px(tokens::TAG_RADIUS * zoom))
        .border(px(tokens::TAG_BORDER))
        .border_color(rgb(style.border))
        .text_size(px(tokens::TAG_FONT_SIZE * zoom))
        .font_weight(FontWeight(f32::from(style.weight)))
        .text_color(rgb(style.text))
        .child(tag.word())
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
/// The grid a session starts with until its element has been laid out.
/// The command the one Start control sends (#146).
fn start_command(operation: StartOperation) -> Command {
    match operation {
        StartOperation::World => Command::StartSimulation,
        StartOperation::Program => Command::Start,
    }
}
const TERMINAL_INITIAL_COLUMNS: usize = 80;
const TERMINAL_INITIAL_ROWS: usize = 24;

#[derive(Clone)]
enum Action {
    Send(Command),
    /// A choice in the launch arguments form: the argument and the value.
    LaunchChoice(String, String),
    /// Open simulation in the launch arguments form (#326).
    ConfirmLaunch,
    Pick(Picker),
    View(View),
    /// Select a view in the second pane of the split view (#351).
    SplitView(View),
    /// The close button of the second pane: one pane again (#351).
    CloseSplit,
    Topic(Value),
    Entity(u64),
    FocusCamera,
    /// Select the Scene's left-button drag mode, Orbit or Pan (#352).
    CameraMode(CameraAction),
    /// Show or hide the scene worker's diagnostics in the inspector (#352).
    ToggleSceneDiagnostics,
    /// Open or close the Scene's Overlays menu (#354).
    OverlaysMenu,
    /// Open or close the camera toolbar's More menu in a narrow pane (#350).
    CameraMenu,
    /// Open or close the header's Appearance menu (#349).
    AppearanceMenu,
    /// A choice in the header's Appearance menu, as View → Appearance (#349).
    Appearance(Appearance),
    /// Turn one Scene overlay on or off (#354).
    ToggleOverlay(SceneOverlay),
    ToggleEntityDetails,
    /// Show or hide the selected topic's latest message as decoded (#149).
    ToggleRawMessage,
    /// Show or hide the banners' full text in the inspector (#353).
    BannerDetails,
    History(String),
    /// Open the reset confirmation in the in-window modal (#147).
    Reset,
    /// Reset world in the reset confirmation: close it, then send the reset.
    ConfirmReset,
    /// Open the delete confirmation for a historical record (#80).
    DeleteRecord(String),
    ToggleInspector,
    ToggleRunOutput,
    /// Select a tab of the run-output region (#100). Selecting Terminal
    /// without a session opens one.
    OutputTab(OutputTab),
    /// Open or close the run selector's choices (#153).
    JournalMenu,
    /// Open or close the Program picker: the file choice, the launch
    /// arguments and the arguments field (#165).
    ProgramMenu,
    /// Show an earlier run's output, or this session's with `None`.
    JournalRun(Option<String>),
    /// Open a console session on a new pseudo-terminal (#100).
    OpenConsole,
    /// Close the console session: a hangup, then the usual escalation.
    CloseConsole,
    /// Give the terminal keyboard focus from its accessibility node.
    FocusTerminal,
    /// Select a node in the Graph view and list its parameters (#79).
    SelectNode(SelectedNode),
    /// Make the named parameter the one the value field edits.
    ParameterRow(String),
    /// Send the value field text as a single set for the selected parameter.
    SetCurrent,
    /// Keep the value field text for the selected parameter and mark it.
    MarkCurrent,
    /// Send every marked value in one atomic set.
    SetMarked,
    ClearMarks,
    /// Give one text field keyboard focus from its accessibility node.
    FocusField(Field),
    /// Close the open modal and return focus to its opener (#145).
    CloseModal,
    /// Open the Supported capabilities modal from the sidebar (#148).
    ShowCapabilities,
    /// Draw around the selection or every topic in the Graph diagram (#167).
    GraphScope(views::Scope),
    /// Draw the Graph diagram at this zoom factor (#169).
    GraphZoom(f32),
    /// `Fit`: the zoom that shows the whole drawing, at least 75% so node
    /// names stay readable (#358), scrolled to the top-left (#174).
    GraphFit,
    /// Open or close the Graph legend popover (#169).
    GraphLegend,
    /// The wrapped action drawn as underlined text, such as the center
    /// views' `Select program…`, `Build` and `Open` (#151).
    Link(Box<Action>),
}
/// The two single-line text fields, both built on the one `ValueField` and
/// the one input handler: the parameter value field of the inspector (#79)
/// and the arguments field under the selected program (#89).
use crate::state::InputField as Field;
/// The muted text shown while the field is empty.
fn placeholder(field: Field) -> &'static str {
    match field {
        Field::ParameterValue => "Value",
        Field::Arguments => NO_ARGUMENTS,
        Field::LogFilter => "severity, node, text",
        Field::LaunchArguments => "name:=value",
        Field::ShortcutSearch => "Key or action",
    }
}
#[derive(Clone, Copy)]
enum Picker {
    Workspace,
    Runtime,
    Program,
    Simulation,
}

struct Workbench {
    controller: Controller,
    state: WorkbenchState,
    state_revision: StateRevision,
    /// Which regions are collapsed (#85). The window renders from it and
    /// remembers it per workspace through `settings`.
    layout: Layout,
    /// View → Appearance, an application setting (#356).
    appearance: Appearance,
    settings: Result<SettingsStore, String>,
    /// The last settings read or write fault, with the original error text.
    /// It is held here and not in the published state, because every
    /// published revision replaces that state whole (#85). It is cleared by
    /// the next successful read or write.
    settings_diagnostic: Option<String>,
    /// The canonical root of the open workspace, as the backend reports it.
    /// A change loads that workspace's layout before its first paint.
    workspace_root: Option<PathBuf>,
    /// The identity of the selected program, as the published state gives
    /// it. A change loads that program's remembered arguments text (#91).
    program_identity: Option<ProgramIdentity>,
    /// The `sim_time_filled_for` the field last took the backend's
    /// use_sim_time text for (#194), so one fill reaches the field once.
    sim_time_adopted: Option<String>,
    /// A startup JSON `arguments` list is still to prefill the field. It is
    /// consumed by the first program selection; after that the field is the
    /// source of truth and the remembered text is read instead (#91).
    startup_prefill: bool,
    focus: FocusHandle,
    selected_entity: Option<u64>,
    entity_details: bool,
    /// The inspector shows the banners' full text (#353).
    banner_details: bool,
    /// The left button's drag mode in the Scene, Orbit or Pan (#352).
    camera_mode: CameraAction,
    /// The inspector lists what the scene worker did not render (#352).
    scene_diagnostics_shown: bool,
    raw_message: bool,
    view_feedback_request: Option<u64>,
    camera_focus: FocusHandle,
    _refresh: Task<()>,
    image: Option<Arc<RenderImage>>,
    image_key: Option<(String, u64, u64)>,
    /// The Inspector's Image preview picture (#227) and the frame it shows.
    picture: Option<Arc<RenderImage>>,
    picture_key: Option<(String, u64)>,
    viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Where the frame was last painted inside the viewport, for picks.
    painted: Rc<Cell<Bounds<Pixels>>>,
    viewport_size: (u32, u32),
    drag: Option<Point<Pixels>>,
    /// The splitter the user drags (#351). While it is set, the pointer
    /// moves the splitter and never the camera.
    splitter: Option<Splitter>,
    /// The second pane of the split view has focus: the last click was in
    /// it. Close split keeps its view, and the inspector follows it.
    split_focused: bool,
    /// The run output list (#153): virtualized, following the newest line
    /// until the user scrolls up. `log_rows` are the lines it shows, rebuilt
    /// when `log_rows_key` changes.
    log_list: ListState,
    log_rows: Rc<Vec<LogLine>>,
    log_rows_key: (OutputTab, String, Option<String>, usize, u64, usize),
    /// The run selector's choices are open.
    journal_menu: bool,
    /// The Program picker's popover is open (#165).
    program_menu: bool,
    /// The Scene's Overlays menu is open (#354).
    overlays_menu: bool,
    /// The camera toolbar's More menu is open (#350).
    camera_menu: bool,
    /// The header's Appearance menu is open (#349).
    appearance_menu: bool,
    /// What the Graph diagram draws (#167).
    graph_scope: views::Scope,
    /// The Graph diagram's zoom, fitted on a new selection or scope (#174),
    /// and whether its legend is open (#169).
    graph_zoom: views::GraphZoom,
    graph_legend: bool,
    /// The diagram frame's size and pan, so `Fit` and a new selection
    /// scroll it to the top-left (#174).
    graph_scroll: ScrollHandle,
    /// The disabled control or the chip under the pointer, whose reason or
    /// sentence shows above it (#174, #175, #352).
    hovered_unavailable: Option<&'static str>,
    /// The Filter field of the run output (#153).
    log_filter: ValueField,
    accessibility: Option<Accessibility>,
    ax_nodes: Rc<RefCell<Vec<AxNode>>>,
    ax_registry: RefCell<BTreeMap<String, (Action, FocusHandle, bool)>>,
    ax_text_sequence: Cell<u64>,
    /// The open in-window modal and its opener (#145).
    modal: ModalState,
    /// Set when a modal opens; the next render focuses its Close button.
    modal_focus_pending: bool,
    /// The reset confirmation's text as it opened (#147).
    reset_dialog: ResetDialog,
    /// The launch arguments form (#326): its field, its refusal and the ids
    /// of the form and the evaluation request already shown.
    launch_arguments_field: ValueField,
    /// The Keyboard shortcuts modal's search field (#355).
    shortcut_search: ValueField,
    launch_form_error: Option<String>,
    launch_form_seen: u64,
    evaluation_seen: u64,
    /// The value field of the parameter inspector (#79).
    value_field: ValueField,
    /// The arguments field under the selected program (#89). Each change is
    /// sent to the backend, which splits it, and marked pending for the
    /// settings store (#91); the field keeps its text while a run is active
    /// and the vector applies to the next Start only.
    arguments_field: ValueField,
    /// The arguments text the backend holds, so a change is sent once.
    arguments_sent: SentArguments,
    /// The change waiting for its write moment: `flush_arguments` writes it
    /// when the field loses focus, when Start is pressed, when the program
    /// changes, and when the workspace or the window closes (#91).
    arguments_pending: PendingArguments,
    /// The selection entry the window wrote to the settings store (#98). It
    /// follows the published workspace root and selection path and is
    /// removed when the workspace or the window closes.
    selection_entry: SelectionEntry,
    /// The focus-out listener of the arguments field, held for the window's
    /// lifetime.
    _subscriptions: Vec<Subscription>,
    /// The parameter the value field edits, by name.
    current_parameter: Option<String>,
    /// The values marked for one atomic set, by parameter name.
    marked: BTreeMap<String, String>,
    /// The selected tab of the run-output region (#100), for the session.
    output_tab: OutputTab,
    /// The terminal of the console session: the window's end of the
    /// pseudo-terminal, its grid and the task that repaints on its wake
    /// channel (#100). It outlives the session so the last screen stays
    /// visible until a new session replaces it.
    terminal: Option<TerminalHost>,
    /// The terminal's keyboard focus. While it is focused the raw command
    /// shortcuts are taken and dropped.
    terminal_focus: FocusHandle,
    /// An open was sent and the backend has not answered yet. A refusal
    /// (the diagnostic without an active session) drops the terminal.
    console_requested: bool,
    /// Where the grid was last painted: its origin and the cell size, so a
    /// pointer position maps to a cell for the selection (#102).
    terminal_metrics: Option<(Point<Pixels>, Pixels, Pixels)>,
}
/// The window's side of one console session.
struct TerminalHost {
    session: Session,
    snapshot: Snapshot,
    /// Fractional wheel lines not yet scrolled, so a trackpad scrolls.
    scroll_remainder: f32,
    /// True once the session ended and the reader was stopped.
    closed: bool,
    _wake: Task<()>,
}
/// A Scene pane narrower than this puts Top-down, Follow, Select robot and
/// Reset camera in the More menu, so the camera toolbar keeps one row (#350).
const CAMERA_TOOLBAR_COMPACT_BELOW: f32 = 860.;

impl Workbench {
    fn new(startup: Startup, cx: &mut Context<Self>) -> Self {
        let startup_prefill = !startup.arguments.is_empty();
        let controller = Controller::start(startup);
        let refresh = cx.spawn(async move |entity, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                if entity
                    .update(cx, |view, cx| {
                        if let Some(next) = view
                            .controller
                            .snapshot_if_changed(&mut view.state_revision)
                        {
                            if view.state.scene_identity != next.scene_identity {
                                view.selected_entity = None;
                            }
                            if view.state.picked != next.picked {
                                view.selected_entity =
                                    next.picked.as_ref().and_then(|p| p["entity"].as_u64());
                            }
                            // The value field and the marks belong to one node.
                            if view.state.parameters.node != next.parameters.node {
                                view.current_parameter = None;
                                view.marked.clear();
                                view.value_field.set_content(String::new());
                            }
                            let old_view = view.state.view;
                            view.state = next;
                            view.follow_console_state();
                            let root = view
                                .state
                                .workspace
                                .as_ref()
                                .and_then(|workspace| workspace["root"].as_str())
                                .map(PathBuf::from);
                            let identity = view.state.program_identity();
                            let root_changed = root != view.workspace_root;
                            if root_changed || identity != view.program_identity {
                                // The pending text belongs to the program that
                                // is being left, so it is written first.
                                view.flush_arguments();
                            }
                            if root_changed {
                                view.workspace_root = root;
                                view.load_layout(cx);
                            } else if view.layout.follow_first(old_view, view.state.view) {
                                view.save_layout(cx);
                            }
                            if root_changed || identity != view.program_identity {
                                view.program_identity = identity;
                                view.load_arguments();
                            }
                            view.adopt_sim_time_prefill();
                            view.follow_selection();
                        }
                        if view.state.frame.is_some() {
                            if view.scene_shown() {
                                let bounds = view.viewport_bounds.get();
                                let size = (
                                    f32::from(bounds.size.width).round().clamp(0., 1920.) as u32,
                                    f32::from(bounds.size.height).round().clamp(0., 1080.) as u32,
                                );
                                if size != view.viewport_size {
                                    view.controller.send(Command::Camera(CameraCommand::Resize {
                                        width: size.0,
                                        height: size.1,
                                    }));
                                    view.viewport_size = size;
                                }
                            }
                        } else {
                            view.viewport_size = (0, 0);
                        }
                        // AX publishes the previous paint and drains native actions
                        // during render. Preserve that cadence even while idle;
                        // only the expensive state copy is revision-gated.
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            controller,
            state: WorkbenchState::default(),
            state_revision: StateRevision::default(),
            layout: Layout::default(),
            appearance: Appearance::default(),
            settings: SettingsStore::in_application_support(),
            settings_diagnostic: None,
            workspace_root: None,
            program_identity: None,
            sim_time_adopted: None,
            startup_prefill,
            focus: cx.focus_handle(),
            selected_entity: None,
            entity_details: false,
            banner_details: false,
            camera_mode: CameraAction::Orbit,
            scene_diagnostics_shown: false,
            raw_message: false,
            view_feedback_request: None,
            camera_focus: cx.focus_handle().tab_stop(true),
            _refresh: refresh,
            image: None,
            image_key: None,
            picture: None,
            picture_key: None,
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            painted: Rc::new(Cell::new(Bounds::default())),
            viewport_size: (0, 0),
            drag: None,
            splitter: None,
            split_focused: false,
            log_list: ListState::new(0, ListAlignment::Bottom, px(200.)),
            log_rows: Rc::new(Vec::new()),
            log_rows_key: Default::default(),
            journal_menu: false,
            program_menu: false,
            overlays_menu: false,
            camera_menu: false,
            appearance_menu: false,
            graph_scope: views::Scope::AroundSelection,
            graph_zoom: views::GraphZoom::default(),
            graph_legend: false,
            graph_scroll: ScrollHandle::new(),
            hovered_unavailable: None,
            log_filter: ValueField::new(cx),
            accessibility: None,
            ax_nodes: Rc::new(RefCell::new(Vec::new())),
            ax_registry: RefCell::new(BTreeMap::new()),
            ax_text_sequence: Cell::new(0),
            modal: ModalState::default(),
            modal_focus_pending: false,
            reset_dialog: ResetDialog::default(),
            launch_arguments_field: ValueField::new(cx),
            shortcut_search: ValueField::new(cx),
            launch_form_error: None,
            launch_form_seen: 0,
            evaluation_seen: 0,
            value_field: ValueField::new(cx),
            arguments_field: ValueField::new(cx),
            arguments_sent: SentArguments::default(),
            arguments_pending: PendingArguments::default(),
            selection_entry: SelectionEntry::default(),
            _subscriptions: Vec::new(),
            current_parameter: None,
            marked: BTreeMap::new(),
            output_tab: OutputTab::default(),
            terminal: None,
            terminal_focus: cx.focus_handle(),
            console_requested: false,
            terminal_metrics: None,
        }
    }
    /// Open a console session (#100): a new pseudo-terminal whose replica
    /// path goes to the backend, and a task on the background executor that
    /// awaits the session's wake channel and repaints. Nothing polls the
    /// terminal. The old terminal, if any, is replaced.
    fn open_console(&mut self, cx: &mut Context<Self>) {
        if self.state.console.is_active() || self.console_requested {
            return;
        }
        let pty = match Pty::open(TERMINAL_INITIAL_COLUMNS, TERMINAL_INITIAL_ROWS) {
            Ok(pty) => pty,
            Err(error) => {
                self.state.diagnostic = Some(console_message(PTY_OPEN_FAILED, error));
                return;
            }
        };
        let replica = pty.replica_path().to_owned();
        let mut session = match Session::new(pty) {
            Ok(session) => session,
            Err(error) => {
                self.state.diagnostic = Some(console_message(TERMINAL_START_FAILED, error));
                return;
            }
        };
        // The recorded output goes to the backend, which writes the record
        // (#101). Taken before the shell exists, so nothing precedes it.
        let output = session
            .take_output()
            .expect("a new session gives its output once");
        let wake = session.wake();
        let task = cx.spawn(async move |entity, cx| {
            loop {
                let receiver = wake.clone();
                let woke = cx
                    .background_executor()
                    .spawn(async move { receiver.recv().await.is_ok() })
                    .await;
                if !woke {
                    break;
                }
                let alive = entity.update(cx, |view, cx| {
                    view.refresh_terminal();
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        let snapshot = session.snapshot();
        self.terminal = Some(TerminalHost {
            session,
            snapshot,
            scroll_remainder: 0.,
            closed: false,
            _wake: task,
        });
        self.console_requested = true;
        self.controller
            .send(Command::OpenConsole { replica, output });
    }
    fn refresh_terminal(&mut self) {
        if let Some(host) = &mut self.terminal {
            host.snapshot = host.session.snapshot();
        }
    }
    /// Follow the published console state: an accepted open clears the
    /// request, a refusal drops the terminal, and an ended session stops the
    /// reader while its last screen stays.
    fn follow_console_state(&mut self) {
        if self.state.console.is_active() {
            self.console_requested = false;
        } else if self.console_requested && self.state.diagnostic.is_some() {
            self.console_requested = false;
            self.terminal = None;
        } else if let Some(host) = &mut self.terminal
            && !host.closed
            && !self.console_requested
        {
            host.closed = true;
            host.snapshot = host.session.snapshot();
            host.session.shutdown();
        }
    }
    /// Fit the terminal to its element: called from prepaint with the cell
    /// count that fits. A changed size reaches the shell at once.
    fn fit_terminal(&mut self, columns: usize, rows: usize, cell_width: u16, cell_height: u16) {
        if let Some(host) = &mut self.terminal
            && !host.closed
            && host.session.resize(columns, rows, cell_width, cell_height)
        {
            host.snapshot = host.session.snapshot();
        }
    }
    /// One keystroke in the terminal. Cmd-C copies the selection and Cmd-V
    /// pastes (#102); Cmd-O, Cmd-B, Cmd-R and Cmd-. are taken and dropped
    /// while it is focused; the other Cmd shortcuts stay with the window.
    /// Every other key is encoded for the shell and clears the selection,
    /// and a key without a sequence is left to the window.
    fn terminal_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.platform {
            if modifiers.alt {
                return false;
            }
            return match keystroke.key.as_str() {
                "c" => {
                    if let Some(text) = self
                        .terminal
                        .as_ref()
                        .and_then(|host| host.snapshot.selected_text.clone())
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    true
                }
                "v" => {
                    if self.state.console.is_active()
                        && let Some(host) = &mut self.terminal
                        && let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                    {
                        host.session.clear_selection();
                        host.session.paste(&text);
                        host.snapshot = host.session.snapshot();
                    }
                    true
                }
                "o" | "b" | "r" | "." => true,
                _ => false,
            };
        }
        if !self.state.console.is_active() {
            return false;
        }
        let Some(host) = &mut self.terminal else {
            return false;
        };
        let Some(bytes) = encode_key(
            keystroke.key.as_str(),
            keystroke.key_char.as_deref(),
            modifiers.control,
            modifiers.alt,
            host.snapshot.app_cursor,
        ) else {
            return false;
        };
        if host.snapshot.selected_text.is_some() {
            host.session.clear_selection();
            host.snapshot = host.session.snapshot();
        }
        host.session.write(&bytes);
        true
    }
    /// The cell under a window position, from where the grid was last
    /// painted.
    fn terminal_cell(&self, position: Point<Pixels>) -> Option<(usize, usize, bool)> {
        let (origin, cell_width, cell_height) = self.terminal_metrics?;
        Some(cell_at(
            f32::from(position.x - origin.x),
            f32::from(position.y - origin.y),
            f32::from(cell_width),
            f32::from(cell_height),
        ))
    }
    /// A press in the grid starts a selection at the cell under the pointer;
    /// a double click starts a word selection (#102).
    fn terminal_mouse_down(&mut self, event: &MouseDownEvent) {
        let Some((column, row, right_half)) = self.terminal_cell(event.position) else {
            return;
        };
        if let Some(host) = &mut self.terminal {
            host.session
                .begin_selection(column, row, right_half, event.click_count >= 2);
            host.snapshot = host.session.snapshot();
        }
    }
    /// A drag moves the end of the selection to the cell under the pointer.
    fn terminal_mouse_move(&mut self, event: &MouseMoveEvent) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let Some((column, row, right_half)) = self.terminal_cell(event.position) else {
            return;
        };
        if let Some(host) = &mut self.terminal {
            host.session.extend_selection(column, row, right_half);
            host.snapshot = host.session.snapshot();
        }
    }
    /// A release ends the selection; one that covers nothing is dropped.
    fn terminal_mouse_up(&mut self) {
        if let Some(host) = &mut self.terminal {
            host.session.end_selection();
            host.snapshot = host.session.snapshot();
        }
    }
    /// Scroll the terminal history by a wheel or trackpad delta, in lines.
    fn scroll_terminal(&mut self, delta_y: f32) {
        if let Some(host) = &mut self.terminal {
            let lines = host.scroll_remainder + delta_y / TERMINAL_LINE_HEIGHT;
            let whole = lines.trunc();
            host.scroll_remainder = lines - whole;
            if whole != 0. {
                host.session.scroll(whole as i32);
                host.snapshot = host.session.snapshot();
            }
        }
    }
    /// Close the window, asking first while a console session is starting,
    /// live or closing (#100). Either way the close writes the pending
    /// arguments text and removes the selection entry (#98). Returns true
    /// when the window closes now.
    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.state.console.is_active() {
            self.closing();
            return true;
        }
        let prompt = window.prompt(
            PromptLevel::Warning,
            CLOSE_WINDOW_TITLE,
            Some(CLOSE_WINDOW_DETAIL),
            &CLOSE_WINDOW_BUTTONS,
            cx,
        );
        let handle = window.window_handle();
        cx.spawn(async move |entity, cx| {
            if prompt.await == Ok(1) {
                let _ = entity.update(cx, |view, _| view.closing());
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
        false
    }
    /// Apply the remembered layout of the open workspace, or the default when
    /// no workspace is open. A settings fault becomes the inline diagnostic
    /// and leaves both regions shown, so a fault never hides a region.
    fn load_layout(&mut self, cx: &mut Context<Self>) {
        self.layout = Layout::default();
        if let Some(root) = &self.workspace_root {
            match self
                .settings
                .as_ref()
                .map_err(String::clone)
                .and_then(|store| store.read_layout(root))
            {
                Ok(layout) => {
                    self.layout = layout;
                    self.settings_diagnostic = None;
                }
                Err(error) => {
                    self.settings_diagnostic =
                        Some(format!("Cannot read application settings: {error}"))
                }
            }
        }
        // One view shows in one pane only: a remembered split on the first
        // pane's view opens on the other one (#351).
        if self.layout.split == Some(self.state.view) {
            self.layout.split = None;
            self.layout.toggle_split(self.state.view);
        }
        self.controller.send(Command::Split(self.layout.split));
        self.controller
            .send(Command::SceneOverlays(self.layout.scene_overlays));
        cx.set_menus(menus(self.layout, self.appearance));
    }
    /// Load the arguments text of the selected program into the field when
    /// the workspace or the program changes (#91). The first program selected
    /// takes the startup JSON prefill the backend published, once (#89).
    /// Every later change reads the text remembered for that program in the
    /// settings store, or empty text; a read fault becomes the inline
    /// diagnostic and the field starts empty but stays usable. Without a
    /// program the field is empty. The backend replaced its text on the
    /// change, so the field text is sent when it differs from the text the
    /// backend published, and the next Start sends what the field shows
    /// (#282).
    fn load_arguments(&mut self) {
        let text = match (&self.workspace_root, &self.program_identity) {
            (Some(_), Some(_)) if self.startup_prefill => {
                self.startup_prefill = false;
                self.state.arguments.text.clone()
            }
            (Some(root), Some(identity)) => match self
                .settings
                .as_ref()
                .map_err(String::clone)
                .and_then(|store| store.read_arguments(root, identity))
            {
                Ok(text) => {
                    self.settings_diagnostic = None;
                    text
                }
                Err(error) => {
                    self.settings_diagnostic =
                        Some(format!("Cannot read application settings: {error}"));
                    String::new()
                }
            },
            _ => String::new(),
        };
        self.arguments_field.set_content(text);
        self.arguments_sent
            .backend_holds(&self.state.arguments.text);
        self.send_arguments();
    }
    /// The backend decided the use_sim_time fill for a new selection (#194):
    /// an empty field takes the text once and sends it as any other change
    /// of the text, without a write to the settings store, as the startup
    /// prefill. A field with text, the remembered text loaded just before,
    /// is left alone, and a decision already adopted is never applied
    /// again, so a cleared field stays cleared (#89).
    fn adopt_sim_time_prefill(&mut self) {
        if self.state.sim_time_filled_for == self.sim_time_adopted {
            return;
        }
        self.sim_time_adopted = self.state.sim_time_filled_for.clone();
        if self.sim_time_adopted.is_some() && self.arguments_field.content.is_empty() {
            self.arguments_field
                .set_content(self.state.arguments.text.clone());
            self.send_arguments();
        }
    }
    /// Send the arguments field text once per change and mark it pending for
    /// the settings store (#91). The backend splits the text and the vector
    /// goes to the next Start. Nothing is written here: a keystroke, an IME
    /// composition step included, never rewrites the file.
    fn sync_arguments(&mut self) {
        if self.send_arguments() {
            self.arguments_pending.edit(&self.arguments_field.content);
        }
    }
    /// Write the pending arguments text for the selected program, once, at a
    /// write moment (#91): focus leaves the field, Start is pressed, the
    /// program changes, or the workspace or the window closes. A text that
    /// does not parse is not written, so an unbalanced quote is never
    /// remembered. A write fault becomes the inline diagnostic and the field
    /// stays usable for the session.
    fn flush_arguments(&mut self) {
        let (Some(root), Some(identity)) = (&self.workspace_root, &self.program_identity) else {
            return;
        };
        if let Some(text) = self.arguments_pending.take() {
            self.settings_diagnostic = self
                .settings
                .as_ref()
                .map_err(String::clone)
                .and_then(|store| store.write_arguments(root, identity, &text))
                .err()
                .map(|error| format!("Cannot write application settings: {error}"));
        }
    }
    /// Remember that the user chose to evaluate the launch `file` (#335).
    /// The window thread is the one writer of the settings file, so this
    /// write and a layout or arguments write never race.
    fn remember_evaluation(&mut self, file: &std::path::Path) {
        let Some(root) = &self.workspace_root else {
            return;
        };
        self.settings_diagnostic = self
            .settings
            .as_ref()
            .map_err(String::clone)
            .and_then(|store| store.approve_evaluation(root, file))
            .err()
            .map(|error| format!("Cannot write application settings: {error}"));
    }
    /// Whether the user chose to evaluate the launch `file` and it has not
    /// changed since (#335). A read fault asks again, as an unknown file does.
    fn evaluation_approved(&self, file: &std::path::Path) -> bool {
        self.workspace_root.as_ref().is_some_and(|root| {
            self.settings
                .as_ref()
                .is_ok_and(|store| store.evaluation_approved(root, file) == Ok(true))
        })
    }
    /// Write the selection entry for the open workspace when the published
    /// root or selection path changes (#98): the command line in an external
    /// terminal reads it for the workspace that contains its directory. The
    /// entry of a workspace being left is removed first. A write fault
    /// becomes the inline diagnostic.
    fn follow_selection(&mut self) {
        let selection = self.state.selection_path.as_deref().map(Path::new);
        let writes = self
            .selection_entry
            .follow(self.workspace_root.as_deref(), selection);
        self.write_selection(writes);
    }
    /// Remove the selection entry when the window closes (#98), so the file
    /// names a selection only while a window shows it.
    fn close_selection(&mut self) {
        let writes = self.selection_entry.close();
        self.write_selection(writes);
    }
    fn write_selection(&mut self, writes: Vec<SelectionWrite>) {
        for write in writes {
            let result =
                self.settings
                    .as_ref()
                    .map_err(String::clone)
                    .and_then(|store| match &write {
                        SelectionWrite::Set { root, selection } => {
                            store.write_selection(root, Some(selection))
                        }
                        SelectionWrite::Remove { root } => store.write_selection(root, None),
                    });
            if let Err(error) = result {
                self.settings_diagnostic =
                    Some(format!("Cannot write application settings: {error}"));
            }
        }
    }
    /// The window closes: the pending arguments text is written and the
    /// selection entry is removed.
    fn closing(&mut self) {
        self.flush_arguments();
        self.close_selection();
    }
    /// Send the field text to the backend when it differs from the text the
    /// backend holds. True when a command was sent.
    fn send_arguments(&mut self) -> bool {
        let Some(text) = self.arguments_sent.send(&self.arguments_field.content) else {
            return false;
        };
        self.controller.send(Command::SetArguments(text));
        true
    }
    /// A field's text changed: the arguments go to the backend, and the
    /// first edit of a refused field clears its error (#139).
    fn field_changed(&mut self, which: Field) {
        match which {
            Field::Arguments => {
                self.sync_arguments();
            }
            Field::ParameterValue => {
                if self.state.field_error(which).is_some() {
                    self.controller.send(Command::FieldEdited(which));
                }
            }
            // The window reads the filter text at the next render.
            Field::LogFilter => {}
            Field::LaunchArguments => self.launch_form_error = None,
            // The modal reads the search text at the next render.
            Field::ShortcutSearch => {}
        }
    }
    /// The refusal under a field, outlined in the coral tone (#139). The
    /// arguments field also shows its live parse error here.
    fn shown_field_error(&self, which: Field) -> Option<StatusNode> {
        if which == Field::LaunchArguments {
            return self.launch_form_error.clone().map(|label| StatusNode {
                id: which.error_id(),
                label,
                tone: Tone::Coral,
            });
        }
        self.state.field_error_node(which).or_else(|| {
            let error = self.state.arguments.error.clone();
            (which == Field::Arguments)
                .then_some(error)
                .flatten()
                .map(|label| StatusNode {
                    id: which.error_id(),
                    label,
                    tone: Tone::Coral,
                })
        })
    }
    fn field_error_block(&self, which: Field) -> Option<AnyElement> {
        self.shown_field_error(which)
            .map(|node| self.status_block(node))
    }
    fn field(&self, which: Field) -> &ValueField {
        match which {
            Field::ParameterValue => &self.value_field,
            Field::Arguments => &self.arguments_field,
            Field::LogFilter => &self.log_filter,
            Field::LaunchArguments => &self.launch_arguments_field,
            Field::ShortcutSearch => &self.shortcut_search,
        }
    }
    fn field_mut(&mut self, which: Field) -> &mut ValueField {
        match which {
            Field::ParameterValue => &mut self.value_field,
            Field::Arguments => &mut self.arguments_field,
            Field::LogFilter => &mut self.log_filter,
            Field::LaunchArguments => &mut self.launch_arguments_field,
            Field::ShortcutSearch => &mut self.shortcut_search,
        }
    }
    /// The field the platform input handler edits: the one with keyboard
    /// focus. Both fields register the workbench as their handler.
    fn focused_field(&self, window: &Window) -> Field {
        if self.arguments_field.focus.is_focused(window) {
            Field::Arguments
        } else if self.log_filter.focus.is_focused(window) {
            Field::LogFilter
        } else if self.launch_arguments_field.focus.is_focused(window) {
            Field::LaunchArguments
        } else if self.shortcut_search.focus.is_focused(window) {
            Field::ShortcutSearch
        } else {
            Field::ParameterValue
        }
    }
    /// Toggle one region. The change applies to the session at once. It is
    /// written for the open workspace, and a write fault becomes the inline
    /// diagnostic without undoing the toggle. The menus are set again so the
    /// View items read Show or Hide for the new state.
    fn toggle_region(&mut self, toggle: fn(&mut Layout), cx: &mut Context<Self>) {
        toggle(&mut self.layout);
        self.save_layout(cx);
    }
    /// Open the split view, or close it (#351). Closing keeps the view of
    /// the pane that has focus.
    fn toggle_split(&mut self, cx: &mut Context<Self>) {
        if let Some(second) = self.layout.split.filter(|_| self.split_focused) {
            self.controller.send(Command::View(second));
        }
        self.layout.toggle_split(self.state.view);
        self.split_focused = false;
        self.hovered_unavailable = None;
        self.save_layout(cx);
    }
    /// Whether a pane shows Scene: the first pane or the split (#351).
    fn scene_shown(&self) -> bool {
        self.state.view == View::Scene || self.layout.split == Some(View::Scene)
    }
    /// The view of the pane that has focus. The inspector follows it.
    fn focused_view(&self) -> View {
        match self.layout.split {
            Some(view) if self.split_focused => view,
            _ => self.state.view,
        }
    }
    /// Apply a layout change: write it for the open workspace (a write fault
    /// becomes the inline diagnostic and the change stays), tell the backend
    /// whether the split shows Scene, and set the menus again so the View
    /// items read the new state.
    /// Send a camera command. The first camera move in a workspace hides
    /// the gesture hint for good (#352).
    fn send_camera(&mut self, command: CameraCommand, cx: &mut Context<Self>) {
        self.controller.send(Command::Camera(command));
        if !self.layout.camera_hint_seen {
            self.layout.camera_hint_seen = true;
            self.save_layout(cx);
        }
    }
    /// Paint the palette that `appearance` and the macOS appearance of
    /// `window` select (#356), and the title bar with it (#359). The Scene
    /// worker follows on its next turn.
    fn apply_appearance(&mut self, window: &Window, cx: &mut Context<Self>) {
        set_titlebar_appearance(window, self.appearance, cx);
        let macos_light = matches!(
            window.appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        );
        tokens::set_light(self.appearance.is_light(macos_light));
        cx.set_menus(menus(self.layout, self.appearance));
        cx.notify();
    }
    /// View → Appearance: keep the choice in the app settings and paint it.
    fn choose_appearance(
        &mut self,
        appearance: Appearance,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.appearance = appearance;
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(String::clone)
            .and_then(|store| store.write_appearance(appearance))
        {
            self.settings_diagnostic = Some(format!("Cannot write application settings: {error}"));
        }
        self.apply_appearance(window, cx);
    }
    fn save_layout(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = &self.workspace_root {
            self.settings_diagnostic = self
                .settings
                .as_ref()
                .map_err(String::clone)
                .and_then(|store| store.write_layout(root, self.layout))
                .err()
                .map(|error| format!("Cannot write application settings: {error}"));
        }
        self.controller.send(Command::Split(self.layout.split));
        cx.set_menus(menus(self.layout, self.appearance));
        cx.notify();
    }
    /// Open `modal` over the window. The control that has keyboard focus is
    /// its opener; the next render moves focus to the modal's Close button.
    fn open_modal(&mut self, modal: Modal, window: &Window, cx: &mut Context<Self>) {
        let opener = self
            .ax_registry
            .borrow()
            .iter()
            .find(|(_, (_, focus, _))| focus.is_focused(window))
            .map(|(id, _)| id.clone());
        self.modal.open(modal, opener);
        self.modal_focus_pending = true;
        cx.notify();
    }
    /// Hand focus back to a closed modal's opener, or to the window when the
    /// opener is gone or the modal opened from the menu bar.
    fn return_focus(
        &mut self,
        opener: Option<Option<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(opener) = opener else { return };
        let target = opener
            .and_then(|id| {
                self.ax_registry
                    .borrow()
                    .get(&id)
                    .map(|(_, focus, _)| focus.clone())
            })
            .unwrap_or_else(|| self.focus.clone());
        target.focus(window);
        self.modal_focus_pending = false;
        cx.notify();
    }
    /// The Supported capabilities modal (#145): a 60% deep scrim over the
    /// window and a centered panel with the title, the environment name and
    /// the Capability, Status, Notes table, then Close. Every text is painted
    /// with the id and label `capabilities_modal_nodes` lists.
    fn render_capabilities_modal(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let environment = self.state.environment_label();
        let nodes = capabilities_modal_nodes(&environment);
        let label = |id: &str| -> String {
            nodes
                .iter()
                .find(|(node, _, _)| node == id)
                .map(|(_, _, label)| label.clone())
                .unwrap_or_default()
        };
        let text = |id: String| -> AnyElement {
            let label = label(&id);
            div()
                .relative()
                .child(label.clone())
                .child(static_text_node(self.ax_nodes.clone(), id, label))
                .into_any_element()
        };
        // Name and status columns take fixed shares; notes take the rest.
        let row = |cells: [AnyElement; 3]| {
            let [name, status, notes] = cells;
            div()
                .flex()
                .py(px(tokens::HEADING_GAP))
                .gap(px(10.))
                .child(div().w(relative(0.3)).flex_shrink_0().child(name))
                .child(div().w(relative(0.14)).flex_shrink_0().child(status))
                .child(div().flex_1().min_w_0().child(notes))
        };
        let mut table = div().flex().flex_col().text_size(px(SIZE_SECONDARY)).child(
            row(["Capability", "Status", "Notes"].map(|c| text(format!("modal-column-{c}"))))
                .text_color(rgb(theme().muted))
                .border_b_1()
                .border_color(rgb(theme().line)),
        );
        let rows = crate::state::CAPABILITIES.len();
        for index in 0..rows {
            let status = label(&format!("modal-row-{index}-status"));
            let tone = tokens::color(capability_tone(&status).tokens().text);
            table = table.child(
                row([
                    text(format!("modal-row-{index}-name")),
                    div()
                        .text_color(rgb(tone))
                        .child(text(format!("modal-row-{index}-status")))
                        .into_any_element(),
                    div()
                        .text_color(rgb(theme().text_secondary))
                        .child(text(format!("modal-row-{index}-notes")))
                        .into_any_element(),
                ])
                .when(index + 1 < rows, |el| {
                    el.border_b_1().border_color(rgb(theme().raised))
                }),
            );
        }
        let width = tokens::MODAL_MAX_WIDTH.min(f32::from(viewport.width) * 0.92);
        let panel = div()
            .id("modal-panel")
            .relative()
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .w(px(width))
            .max_h(px(f32::from(viewport.height) * 0.8))
            .overflow_y_scroll()
            .px(px(VIEW_PADDING[1]))
            .py(px(VIEW_PADDING[0]))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .child(ax_node(
                self.ax_nodes.clone(),
                "modal".into(),
                AxRole::Dialog,
                label("modal"),
            ))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(tokens::SECTION_GAP))
                    .child(
                        div()
                            .text_size(px(tokens::SIZE_DIALOG_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text("modal-title".into())),
                    )
                    .child(
                        div()
                            .font_family(tokens::MONO_FAMILY)
                            .text_size(px(SIZE_SECONDARY))
                            .text_color(rgb(theme().muted))
                            .child(text("modal-environment".into())),
                    ),
            )
            .child(table)
            .child(div().flex().justify_end().child(self.button(
                MODAL_CLOSE,
                label(MODAL_CLOSE),
                Action::CloseModal,
                true,
                cx,
            )));
        scrim(panel)
    }
    /// The Keyboard shortcuts modal (#355): the capabilities panel with a
    /// search field and the `SHORTCUTS` rows that match it, by area, then
    /// Close. Each row is one static text node, keys then action.
    fn render_shortcuts_modal(&self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let title = "Keyboard shortcuts";
        let text = |id: String, label: String| -> AnyElement {
            div()
                .relative()
                .child(label.clone())
                .child(static_text_node(self.ax_nodes.clone(), id, label))
                .into_any_element()
        };
        let mut table = div().flex().flex_col().gap(px(tokens::SECTION_GAP));
        let areas = shortcuts_matching(&self.shortcut_search.content);
        if areas.is_empty() {
            table = table.child(
                div()
                    .text_color(rgb(theme().muted))
                    .child(text("modal-empty".into(), SHORTCUTS_EMPTY.into())),
            );
        }
        for (area, rows) in areas {
            let mut group = div().flex().flex_col().text_size(px(SIZE_SECONDARY)).child(
                div()
                    .text_color(rgb(theme().muted))
                    .pb(px(tokens::HEADING_GAP))
                    .border_b_1()
                    .border_color(rgb(theme().line))
                    .child(text(format!("modal-area-{area}"), area.into())),
            );
            for (keys, action) in rows {
                group = group.child(
                    div()
                        .relative()
                        .flex()
                        .py(px(tokens::HEADING_GAP))
                        .gap(px(10.))
                        .child(
                            div()
                                .w(relative(0.3))
                                .flex_shrink_0()
                                .font_family(tokens::MONO_FAMILY)
                                .child(keys),
                        )
                        .child(div().flex_1().min_w_0().child(action))
                        .child(static_text_node(
                            self.ax_nodes.clone(),
                            format!("modal-shortcut-{keys}"),
                            format!("{keys}, {action}"),
                        )),
                );
            }
            table = table.child(group);
        }
        let width = tokens::MODAL_MAX_WIDTH.min(f32::from(viewport.width) * 0.92);
        let panel = div()
            .id("modal-panel")
            .relative()
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .w(px(width))
            // A fixed height keeps the top edge still while the search
            // filters rows; only the rows scroll, so Close stays shown (#350).
            .h(px(f32::from(viewport.height) * 0.8))
            .px(px(VIEW_PADDING[1]))
            .py(px(VIEW_PADDING[0]))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .child(ax_node(
                self.ax_nodes.clone(),
                "modal".into(),
                AxRole::Dialog,
                title.into(),
            ))
            .child(
                div()
                    .text_size(px(tokens::SIZE_DIALOG_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text("modal-title".into(), title.into())),
            )
            .child(self.value_field_element(
                Field::ShortcutSearch,
                true,
                "Search shortcuts".into(),
                cx,
            ))
            .child(
                div()
                    .id("shortcuts-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(table),
            )
            .child(div().flex().justify_end().child(self.button(
                MODAL_CLOSE,
                "Close",
                Action::CloseModal,
                true,
                cx,
            )));
        scrim(panel)
    }
    /// The reset confirmation (#147): a 420 px panel with the title, the body,
    /// the amber sentence and the external node names in mono when discovery
    /// listed any, then Cancel and the raised Reset world. Every text is
    /// painted with the id and label `reset_modal_nodes` lists.
    /// Open the launch arguments form for a new form, and the evaluation
    /// dialog for a new request, once each (#326, spec #320 Q10).
    fn launch_dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.state.launch_form
            && form.id != self.launch_form_seen
        {
            self.launch_form_seen = form.id;
            self.launch_arguments_field.set_content(String::new());
            self.launch_form_error = None;
            self.modal.open(Modal::LaunchArguments, None);
            self.modal_focus_pending = true;
        }
        if let Some(request) = self.state.evaluation_request.clone()
            && request.id != self.evaluation_seen
        {
            self.evaluation_seen = request.id;
            let answer = window.prompt(
                PromptLevel::Info,
                EVALUATION_TITLE,
                Some(&request.sentence),
                &[EVALUATION_RUN, "Cancel"],
                cx,
            );
            cx.spawn(async move |entity, cx| {
                if answer.await == Ok(0) {
                    let _ = entity.update(cx, |view, _| {
                        view.remember_evaluation(&request.file);
                        view.controller.send(Command::SimulationFromLaunch {
                            file: request.file,
                            arguments: request.arguments,
                            evaluate: true,
                        })
                    });
                }
            })
            .detach();
        }
    }
    /// The launch arguments form (#326): one row per declared argument with
    /// its default, choices and description, a button per choice, the
    /// `name:=value` field, then Cancel and Open simulation.
    fn render_launch_modal(&self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.state.launch_form else {
            return div().into_any_element();
        };
        let name = form
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = LAUNCH_FORM_TITLE.replace("{file}", &name);
        // Only `modal` ids reach accessibility while a modal is open.
        let text = |id: String, label: String| -> AnyElement {
            div()
                .relative()
                .child(label.clone())
                .child(static_text_node(self.ax_nodes.clone(), id, label))
                .into_any_element()
        };
        let mut panel = div()
            .id("modal-panel")
            .relative()
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .w(px(
                tokens::DIALOG_WIDTH.min(f32::from(viewport.width) * 0.92)
            ))
            .px(px(VIEW_PADDING[1]))
            .py(px(VIEW_PADDING[0]))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .text_size(px(SIZE_BODY))
            .child(ax_node(
                self.ax_nodes.clone(),
                "modal".into(),
                AxRole::Dialog,
                title.clone(),
            ))
            .child(
                div()
                    .text_size(px(tokens::SIZE_DIALOG_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme().text))
                    .child(text("modal-title".into(), title)),
            )
            .child(
                div()
                    .text_color(rgb(theme().text_secondary))
                    .child(text("modal-body".into(), LAUNCH_FORM_BODY.into())),
            );
        for (index, argument) in form.declared.iter().enumerate() {
            let mut choices = div().flex().flex_wrap().gap(px(8.));
            for (choice_index, choice) in argument.choices.iter().enumerate() {
                choices = choices.child(self.button(
                    SharedString::from(format!("modal-choice-{index}-{choice_index}")),
                    choice.clone(),
                    Action::LaunchChoice(argument.name.clone(), choice.clone()),
                    true,
                    cx,
                ));
            }
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_family(tokens::MONO_FAMILY)
                            .text_color(rgb(theme().muted))
                            .child(text(
                                format!("modal-argument-{index}"),
                                launch_argument_row(argument),
                            )),
                    )
                    .child(choices),
            );
        }
        panel = panel
            .child(self.value_field_element(
                Field::LaunchArguments,
                true,
                "Launch arguments".into(),
                cx,
            ))
            .children(self.field_error_block(Field::LaunchArguments));
        scrim(
            panel.child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(10.))
                    .pt(px(4.))
                    .child(self.button(MODAL_CLOSE, "Cancel", Action::CloseModal, true, cx))
                    .child(self.button(
                        MODAL_CONFIRM,
                        LAUNCH_FORM_OPEN,
                        Action::ConfirmLaunch,
                        true,
                        cx,
                    )),
            ),
        )
    }
    fn render_reset_modal(&self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let dialog = &self.reset_dialog;
        let nodes = reset_modal_nodes(dialog);
        let label = |id: &str| -> String {
            nodes
                .iter()
                .find(|(node, _, _)| node == id)
                .map(|(_, _, label)| label.clone())
                .unwrap_or_default()
        };
        let text = |id: &str| -> AnyElement {
            let label = label(id);
            div()
                .relative()
                .child(label.clone())
                .child(static_text_node(
                    self.ax_nodes.clone(),
                    id.to_owned(),
                    label,
                ))
                .into_any_element()
        };
        let mut panel = div()
            .id("modal-panel")
            .relative()
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .w(px(
                tokens::DIALOG_WIDTH.min(f32::from(viewport.width) * 0.92)
            ))
            .px(px(VIEW_PADDING[1]))
            .py(px(VIEW_PADDING[0]))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .text_size(px(SIZE_BODY))
            .child(ax_node(
                self.ax_nodes.clone(),
                "modal".into(),
                AxRole::Dialog,
                label("modal"),
            ))
            .child(
                div()
                    .text_size(px(tokens::SIZE_DIALOG_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text("modal-title")),
            )
            .child(
                div()
                    .text_color(rgb(theme().text_secondary))
                    .child(text("modal-body")),
            );
        if !dialog.external_nodes.is_empty() {
            let mut names = div()
                .flex()
                .flex_wrap()
                .gap_x(px(8.))
                .font_family(tokens::MONO_FAMILY);
            for index in 0..dialog.external_nodes.len() {
                names = names.child(text(&format!("modal-external-{index}")));
            }
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_color(rgb(theme().amber))
                    .child(text("modal-external"))
                    .child(names),
            );
        }
        scrim(
            panel.child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(10.))
                    .pt(px(4.))
                    .child(self.button(
                        MODAL_CLOSE,
                        label(MODAL_CLOSE),
                        Action::CloseModal,
                        true,
                        cx,
                    ))
                    .child(self.button(
                        MODAL_CONFIRM,
                        label(MODAL_CONFIRM),
                        Action::ConfirmReset,
                        true,
                        cx,
                    )),
            ),
        )
    }
    fn invoke(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        // A choice in the More menu, or any other action, closes it.
        if !matches!(action, Action::CameraMenu) {
            self.camera_menu = false;
        }
        match action {
            Action::Link(action) => self.invoke(*action, window, cx),
            Action::Send(Command::Camera(command)) => self.send_camera(command, cx),
            Action::Send(command) => {
                if matches!(command, Command::Start) {
                    self.flush_arguments();
                }
                self.controller.send(command)
            }
            Action::CameraMode(mode) => self.camera_mode = mode,
            Action::ToggleSceneDiagnostics => {
                self.scene_diagnostics_shown = !self.scene_diagnostics_shown
            }
            Action::OverlaysMenu => self.overlays_menu = !self.overlays_menu,
            Action::CameraMenu => self.camera_menu = !self.camera_menu,
            Action::AppearanceMenu => self.appearance_menu = !self.appearance_menu,
            Action::Appearance(appearance) => {
                self.appearance_menu = false;
                self.choose_appearance(appearance, window, cx);
            }
            Action::ToggleOverlay(overlay) => {
                let on = &mut self.layout.scene_overlays[overlay as usize];
                *on = !*on;
                self.controller
                    .send(Command::SceneOverlays(self.layout.scene_overlays));
                self.save_layout(cx);
            }
            Action::ToggleInspector => self.toggle_region(Layout::toggle_inspector, cx),
            Action::SplitView(view) => {
                let first = self.layout.select_in_split(self.state.view, view);
                // Split goes first: the Scene stays shown while it moves
                // pane, never hidden for a frame (#349).
                self.save_layout(cx);
                if let Some(first) = first {
                    self.controller.send(Command::View(first));
                }
            }
            Action::CloseSplit => {
                self.layout.split = None;
                self.split_focused = false;
                // The button goes away under the pointer: no hover end clears its tooltip.
                self.hovered_unavailable = None;
                self.save_layout(cx);
            }
            Action::CloseModal => {
                let opener = self.modal.close();
                self.return_focus(opener, window, cx);
            }
            Action::ShowCapabilities => self.open_modal(Modal::Capabilities, window, cx),
            Action::LaunchChoice(name, value) => {
                let text = choose_launch_value(&self.launch_arguments_field.content, &name, &value);
                self.launch_arguments_field.set_content(text);
                self.launch_form_error = None;
            }
            Action::ConfirmLaunch => {
                let Some(form) = self.state.launch_form.clone() else {
                    return;
                };
                match launch_form_pairs(&self.launch_arguments_field.content, &form.declared) {
                    Err(error) => self.launch_form_error = Some(error),
                    Ok(arguments) => {
                        let opener = self.modal.close();
                        self.return_focus(opener, window, cx);
                        let evaluate = self.evaluation_approved(&form.file);
                        self.controller.send(Command::SimulationFromLaunch {
                            file: form.file,
                            arguments,
                            evaluate,
                        });
                    }
                }
            }
            Action::ToggleRunOutput => self.toggle_region(Layout::toggle_run_output, cx),
            Action::OutputTab(tab) => {
                self.output_tab = tab;
                if tab == OutputTab::Terminal {
                    if self.terminal.is_none() {
                        self.open_console(cx);
                    }
                    self.terminal_focus.focus(window);
                }
            }
            Action::JournalMenu => self.journal_menu = !self.journal_menu,
            Action::GraphScope(scope) => self.graph_scope = scope,
            Action::GraphZoom(zoom) => {
                self.graph_zoom.zoom = zoom.clamp(tokens::ZOOM_MIN, tokens::ZOOM_MAX)
            }
            Action::GraphFit => {
                let frame = self.graph_frame();
                self.graph_zoom.fit(&self.state, self.graph_scope, frame);
                self.graph_scroll.set_offset(Point::default());
            }
            Action::GraphLegend => self.graph_legend = !self.graph_legend,
            Action::ProgramMenu => {
                // Closing removes the arguments field, a write moment (#91).
                if self.program_menu {
                    self.flush_arguments();
                }
                self.program_menu = !self.program_menu;
            }
            Action::JournalRun(run) => {
                self.journal_menu = false;
                self.controller.send(Command::JournalRun(run));
            }
            Action::OpenConsole => {
                self.output_tab = OutputTab::Terminal;
                self.open_console(cx);
                self.terminal_focus.focus(window);
            }
            Action::CloseConsole => self.controller.send(Command::CloseConsole),
            Action::FocusTerminal => self.terminal_focus.focus(window),
            Action::View(view) => {
                self.view_feedback_request = self.controller.presentation_probe().view_requested(
                    self.state.view,
                    view,
                    std::time::Instant::now(),
                );
                self.controller.send(Command::View(view));
            }
            Action::ToggleEntityDetails => self.entity_details = !self.entity_details,
            Action::ToggleRawMessage => self.raw_message = !self.raw_message,
            Action::BannerDetails => {
                self.banner_details = !self.banner_details;
                if self.banner_details && self.layout.inspector_collapsed {
                    self.toggle_region(Layout::toggle_inspector, cx);
                }
            }
            Action::FocusCamera => self.camera_focus.focus(window),
            Action::Entity(id) => {
                self.selected_entity = Some(id);
                self.send_camera(CameraCommand::Focus { entity: id }, cx);
            }
            Action::SelectNode(node) => {
                // A node and a topic are never both selected.
                self.state.sample = None;
                self.current_parameter = None;
                self.marked.clear();
                self.value_field.set_content(String::new());
                self.controller.send(Command::SelectNode {
                    name: node.name,
                    namespace: node.namespace,
                });
            }
            Action::ParameterRow(name) => {
                let text = self
                    .marked
                    .get(&name)
                    .cloned()
                    .or_else(|| {
                        self.state
                            .parameters
                            .rows
                            .iter()
                            .find(|row| row.name == name)
                            .and_then(|row| row.value.as_ref().map(|value| value.text.clone()))
                    })
                    .unwrap_or_default();
                self.current_parameter = Some(name);
                self.value_field.set_content(text);
                // The new text is not the refused one (#139).
                if self.state.field_error(Field::ParameterValue).is_some() {
                    self.controller
                        .send(Command::FieldEdited(Field::ParameterValue));
                }
                self.value_field.focus.focus(window);
            }
            Action::SetCurrent => self.set_current_parameter(),
            Action::MarkCurrent => {
                if let Some(name) = &self.current_parameter {
                    self.marked
                        .insert(name.clone(), self.value_field.content.clone());
                }
            }
            Action::SetMarked => {
                let values = self
                    .marked
                    .iter()
                    .map(|(name, text)| (name.clone(), text.clone()))
                    .collect();
                self.controller
                    .send(Command::SetParametersAtomically { values });
            }
            Action::ClearMarks => self.marked.clear(),
            Action::FocusField(which) => self.field(which).focus.clone().focus(window),
            Action::Topic(topic) => {
                self.state.sample = None;
                if let (Some(name), Some(kind)) =
                    (topic["name"].as_str(), topic["types"][0].as_str())
                {
                    self.controller.send(Command::Sample {
                        name: name.into(),
                        kind: kind.into(),
                    });
                }
            }
            Action::History(run) => self.controller.send(Command::History(run)),
            Action::Pick(kind) => {
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    files: !matches!(kind, Picker::Workspace),
                    directories: matches!(kind, Picker::Workspace),
                    multiple: false,
                    prompt: Some(
                        match kind {
                            Picker::Workspace => "Open ROS workspace",
                            Picker::Runtime => "Select runtime JSON",
                            Picker::Program => "Select Python program",
                            Picker::Simulation => {
                                "Select a simulation configuration or a launch file"
                            }
                        }
                        .into(),
                    ),
                });
                cx.spawn(async move |entity, cx| {
                    if let Ok(Ok(Some(paths))) = prompt.await
                        && let Some(path) = paths.into_iter().next()
                    {
                        let _ = entity.update(cx, |view, _| {
                            view.controller.send(match kind {
                                Picker::Workspace => Command::Open(path),
                                Picker::Runtime => Command::SelectRuntime(path),
                                Picker::Program => Command::SelectProgram(path),
                                Picker::Simulation if rosm_workspace::is_launch_file(&path) => {
                                    Command::LaunchForm(path)
                                }
                                Picker::Simulation => Command::Simulation(path),
                            })
                        });
                    }
                })
                .detach();
            }
            // The dialog keeps the external nodes discovery listed as it
            // opened (#147).
            Action::Reset => {
                self.reset_dialog = self.state.reset_dialog();
                self.open_modal(Modal::Reset, window, cx);
            }
            Action::ConfirmReset => {
                let opener = self.modal.close();
                self.return_focus(opener, window, cx);
                self.controller.send(Command::Reset);
            }
            Action::DeleteRecord(id) => {
                // Nothing is removed before the native dialog answers. The
                // strings come from the run record module, the one source the
                // tests read (#80).
                if let Some(record) = self.state.runs.iter().find(|run| run["id"] == id.as_str()) {
                    let dialog = delete_dialog(record);
                    let prompt = window.prompt(
                        PromptLevel::Warning,
                        dialog.title,
                        Some(&dialog.body),
                        &dialog.buttons,
                        cx,
                    );
                    cx.spawn(async move |entity, cx| {
                        if prompt.await == Ok(1) {
                            let _ = entity.update(cx, |view, _| {
                                view.controller.send(Command::DeleteRecord(id))
                            });
                        }
                    })
                    .detach();
                }
            }
        }
        cx.notify();
    }
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = id.into();
        let label = label.into();
        let active = matches!(&action,Action::View(view) if *view==self.state.view)
            || matches!(&action, Action::SplitView(view) if Some(*view) == self.layout.split)
            || matches!(&action, Action::OutputTab(tab) if *tab == self.output_tab)
            || matches!(&action, Action::CameraMode(mode) if *mode == self.camera_mode)
            || self.top_down_active(&action);
        // Stop owned run is the one live action while a run is active (#146).
        // Reset world in the reset confirmation is raised too (#147).
        let emphasized = matches!(&action, Action::Send(Command::Stop))
            && self.state.live_run.is_some()
            || matches!(&action, Action::ConfirmReset);
        let picker = matches!(&action, Action::ProgramMenu | Action::JournalMenu);
        let base = div()
            .id(id.clone())
            .relative()
            .flex()
            .items_center()
            .flex_shrink_0()
            .text_size(px(SIZE_BODY));
        // A view tab is a word with a 2 px underline when active, `Open in
        // editor` is underlined text, and every other control is a 28 px
        // outlined button (#144).
        let styled = match &action {
            Action::View(_) | Action::SplitView(_) | Action::OutputTab(_) => base
                .h_full()
                .px(px(PANEL_PADDING_X))
                .border_1()
                .border_color(transparent_black())
                .text_color(rgb(if active { theme().text } else { theme().muted }))
                .when(active, |el| {
                    el.font_weight(FontWeight::SEMIBOLD).child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(2.))
                            .bg(rgb(tokens::color("tab-underline"))),
                    )
                }),
            Action::Send(Command::Editor) | Action::Link(_) => base
                .px_1()
                .border_1()
                .border_color(transparent_black())
                .underline()
                .text_color(rgb(if enabled { theme().text } else { theme().muted })),
            // The program picker: the mono name and a chevron, no outline (#146).
            Action::ProgramMenu => base
                .h(px(tokens::BUTTON_HEIGHT))
                .px_2()
                .gap_1p5()
                .rounded(px(tokens::RADIUS_CONTROL))
                .border_1()
                .border_color(transparent_black())
                .when(self.state.program_name().is_some(), |el| {
                    el.font_family(tokens::MONO_FAMILY)
                })
                .text_color(rgb(if enabled { theme().text } else { theme().muted })),
            _ => base
                .h(px(tokens::BUTTON_HEIGHT))
                .px(px(tokens::BUTTON_PADDING_X))
                .rounded(px(tokens::RADIUS_CONTROL))
                .border_1()
                .border_color(rgb(theme().line))
                .text_color(rgb(if enabled { theme().text } else { theme().muted }))
                .bg(rgb(if active || emphasized {
                    theme().raised
                } else {
                    theme().panel
                }))
                .when(emphasized, |el| el.font_weight(FontWeight::MEDIUM))
                // A selected camera mode reads apart from hover: the
                // selection fill, a secondary text border and weight 600 (#350).
                .when(active, |el| {
                    el.bg(rgb(tokens::color("selection-fill")))
                        .border_color(rgb(theme().text_secondary))
                        .font_weight(FontWeight::SEMIBOLD)
                }),
        };
        self.control(
            id,
            label.to_string(),
            // A link's label may shrink below its longest word, so a long ROS
            // name wraps inside its table column (#162).
            styled
                .map(|el| match &action {
                    Action::Link(_) => el.child(div().min_w_0().child(label.clone())),
                    _ => el.child(label.clone()),
                })
                .when(picker, |el| {
                    el.child(div().text_color(rgb(theme().muted)).child("\u{2304}"))
                }),
            action,
            enabled,
            cx,
        )
    }
    /// A disabled outlined button that says why on hover and as its
    /// accessibility value (#174, #353).
    fn unavailable(
        &self,
        id: &'static str,
        label: &'static str,
        reason: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let styled = div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(tokens::BUTTON_HEIGHT))
            .px(px(tokens::BUTTON_PADDING_X))
            .rounded(px(tokens::RADIUS_CONTROL))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .text_size(px(SIZE_BODY))
            .text_color(rgb(theme().muted))
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                if *hovered {
                    view.hovered_unavailable = Some(id);
                } else if view.hovered_unavailable == Some(id) {
                    view.hovered_unavailable = None;
                }
                cx.notify();
            }))
            .child(label)
            // The reason sits just above the button, so it covers no other
            // control the way a tooltip at the pointer does (#175), and
            // moves left when the button is near the window's right edge.
            .when(self.hovered_unavailable == Some(id), |el| {
                el.child(hover_tip(reason))
            });
        self.control_with_value(
            id.into(),
            label.to_owned(),
            reason.to_owned(),
            styled,
            // Never invoked: the control is disabled, and control() needs an action.
            Action::Send(Command::ListParameters),
            false,
            cx,
        )
    }
    /// The focus, click and accessibility handling every control shares:
    /// `styled` is the drawn element, `ax_label` what VoiceOver reads.
    fn control(
        &self,
        id: ElementId,
        ax_label: String,
        styled: Stateful<Div>,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.control_with_value(id, ax_label, String::new(), styled, action, enabled, cx)
    }
    /// `control` with an accessibility value read after the label, such as
    /// a disabled button's reason (#353).
    #[allow(clippy::too_many_arguments)]
    fn control_with_value(
        &self,
        id: ElementId,
        ax_label: String,
        ax_value: String,
        styled: Stateful<Div>,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ax_id = id.to_string();
        let focus = {
            let mut registry = self.ax_registry.borrow_mut();
            let entry = registry
                .entry(ax_id.clone())
                .or_insert_with(|| (action.clone(), cx.focus_handle().tab_stop(true), enabled));
            entry.0 = action.clone();
            entry.2 = enabled;
            entry.1.clone()
        };
        let nodes = self.ax_nodes.clone();
        // A box or row that holds the one selection is pressed (#167).
        let selected = match &action {
            Action::SelectNode(node) => self.state.selected() == GraphSelection::Node(node.clone()),
            Action::Topic(topic) => topic["name"]
                .as_str()
                .is_some_and(|name| self.state.selected() == GraphSelection::Topic(name.into())),
            Action::CameraMode(mode) => *mode == self.camera_mode,
            Action::Appearance(appearance) => *appearance == self.appearance,
            action => self.top_down_active(action),
        };
        styled
            .when(enabled, |el| {
                el.cursor_pointer()
                    .track_focus(&focus)
                    .tab_index(0)
                    .hover(|s| s.bg(rgb(theme().raised)))
                    .focus(|s| s.border_color(rgb(theme().text)))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        focus.focus(window);
                        view.invoke(action.clone(), window, cx)
                    }))
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let bounds = bounds.intersect(&window.content_mask().bounds);
                        if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                            nodes.borrow_mut().push(AxNode {
                                id: ax_id,
                                label: ax_label,
                                value: ax_value,
                                role: AxRole::Button,
                                enabled,
                                bounds,
                                focused: false,
                                selected,
                            });
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .into_any_element()
    }
    /// The sidebar (#148): Workspace, Connected system with Topics, and
    /// Environment, separated by hairlines. The node and topic lists are
    /// virtualized and scroll inside the sidebar.
    fn render_sidebar(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let section = || {
            div()
                .flex()
                .flex_col()
                .py(px(tokens::HEADING_GAP))
                .border_b_1()
                .border_color(rgb(theme().line))
        };
        let mut workspace = section();
        if self.state.workspace.is_some() {
            // The Packages table's rows, so a program has its one name, the
            // entry point's, built or not and selected or not (#163).
            let packages = self.state.package_rows(0);
            workspace = workspace
                .child(self.sidebar_heading("Workspace", count(packages.len(), "package")));
            for package in packages {
                workspace = workspace.child(self.sidebar_line(
                    package.name,
                    package.build_type,
                    Tone::Muted,
                    false,
                    0.,
                ));
                for entry in package.programs.into_iter().chain(package.launch_files) {
                    let selected = self
                        .state
                        .selected_entry_point
                        .as_ref()
                        .is_some_and(|s| s.package == entry.package && s.name == entry.name);
                    workspace = workspace.child(self.sidebar_line(
                        entry.name,
                        entry.role.to_owned(),
                        Tone::Muted,
                        selected,
                        12.,
                    ));
                }
            }
        } else {
            workspace = workspace.child(self.sidebar_heading("Workspace", String::new()));
        }
        let nodes = self.state.node_rows().len();
        let topics = self.topic_count();
        // Shrinks with Environment when the notes fill the sidebar, and
        // clips, so its text never draws over Environment (#274).
        let mut connected = section()
            .min_h_0()
            .overflow_hidden()
            .child(self.sidebar_heading("Connected system", count(nodes, "node")))
            .child(
                uniform_list(
                    "sidebar-nodes",
                    nodes,
                    cx.processor(|view, range: Range<usize>, _, cx| {
                        let rows = view.state.node_rows();
                        rows[range.start.min(rows.len())..range.end.min(rows.len())]
                            .iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let selected =
                                    view.state.selected() == GraphSelection::Node(row.node.clone());
                                view.sidebar_row(
                                    ("sidebar-node", range.start + i),
                                    row.node.display_name(),
                                    row.tag.word().to_owned(),
                                    Some(row.tag),
                                    selected,
                                    Action::SelectNode(row.node.clone()),
                                    view.state.context.is_some(),
                                    cx,
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                // Every node row shows whole; the topic list below scrolls (#173).
                .flex_shrink_0()
                .h(px(SIDEBAR_ROW * nodes as f32)),
            )
            .child(self.sidebar_heading("Topics", count(topics, "topic")))
            .child(
                uniform_list(
                    "sidebar-topics",
                    topics,
                    cx.processor(|view, range: Range<usize>, _, cx| {
                        let topics = view
                            .state
                            .graph
                            .as_ref()
                            .and_then(|graph| graph["topics"].as_array())
                            .cloned()
                            .unwrap_or_default();
                        topics[range.start.min(topics.len())..range.end.min(topics.len())]
                            .iter()
                            .enumerate()
                            .map(|(i, topic)| {
                                let name = topic["name"].as_str().unwrap_or("").to_owned();
                                let selected =
                                    view.state.selected() == GraphSelection::Topic(name.clone());
                                view.sidebar_row(
                                    ("sidebar-topic", range.start + i),
                                    name,
                                    view.state.topic_word(topic),
                                    None,
                                    selected,
                                    Action::Topic(topic.clone()),
                                    true,
                                    cx,
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_shrink()
                .min_h_0()
                .h(px(SIDEBAR_ROW * topics as f32)),
            );
        if self.state.graph.is_none() {
            connected = connected.child(self.sidebar_note("No graph observed yet".into()));
        }
        let mut environment = section()
            .border_b_0()
            .child(self.sidebar_heading("Environment", String::new()));
        let profile = self.state.environment_row();
        let (name, status) = profile.as_ref().map_or_else(
            || (self.state.environment_label(), String::new()),
            |row| (row.name.clone(), row.status.clone()),
        );
        environment = environment.child(self.sidebar_row(
            "sidebar-runtime",
            name,
            status,
            None,
            false,
            Action::Pick(Picker::Runtime),
            !self.state.is_busy(),
            cx,
        ));
        for issue in profile.iter().flat_map(|row| &row.issues) {
            environment = environment.child(self.sidebar_note(issue.clone()));
        }
        if let Some(install) = self.state.install_button() {
            environment = environment.child(self.sidebar_row(
                "install-packages",
                install.label,
                String::new(),
                None,
                false,
                Action::Send(Command::Install),
                install.enabled,
                cx,
            ));
        }
        environment = environment.child(self.sidebar_row(
            SIDEBAR_CAPABILITIES,
            SUPPORTED_CAPABILITIES.to_owned(),
            format!("{} listed", CAPABILITIES.len()),
            None,
            false,
            Action::ShowCapabilities,
            true,
            cx,
        ));
        // Long environment notes scroll inside their section (#274). The
        // large shrink weight on Connected system makes it shrink first (#291);
        // a weight below 1 on Environment would cap its shrink, so its notes
        // and "Install packages" fell out of view with no scroll (#312).
        let environment = environment
            .id("sidebar-environment")
            .min_h_0()
            .overflow_y_scroll();
        connected.style().flex_shrink = Some(1000.);
        div()
            .w(px(width))
            .flex_shrink_0()
            .bg(rgb(theme().panel))
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_hidden()
            .border_r_1()
            .border_color(rgb(theme().line))
            .child(workspace)
            .child(connected)
            .child(environment)
            .into_any_element()
    }
    fn topic_count(&self) -> usize {
        self.state
            .graph
            .as_ref()
            .and_then(|graph| graph["topics"].as_array())
            .map_or(0, Vec::len)
    }
    /// A sidebar section heading (600, 13 px) with its count at the right
    /// (muted, 12 px).
    fn sidebar_heading(&self, title: &'static str, count: String) -> Div {
        div()
            .flex_shrink_0()
            .flex()
            .justify_between()
            .items_center()
            .px(px(tokens::ROW_PADDING[1]))
            .py(px(tokens::HEADING_GAP))
            .text_size(px(SIZE_BODY))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .text_size(px(SIZE_SECONDARY))
                    .text_color(rgb(theme().muted))
                    .child(count),
            )
    }
    /// A muted 12 px line under a sidebar row, such as an environment issue.
    fn sidebar_note(&self, text: String) -> AnyElement {
        let index = self.ax_text_sequence.get();
        self.ax_text_sequence.set(index + 1);
        div()
            .relative()
            .flex_shrink_0()
            .px(px(tokens::ROW_PADDING[1]))
            .pb(px(tokens::ROW_PADDING[0]))
            .text_size(px(SIZE_SECONDARY))
            .text_color(rgb(theme().muted))
            .child(text.clone())
            .child(self.static_text_node(format!("text-{index}"), text))
            .into_any_element()
    }
    /// The two cells of a sidebar row: the name, truncated and mono for a ROS
    /// name, and the word at the right in its tone, or a node's ownership
    /// tag (#166). A selected row is raised with the name in 600.
    fn sidebar_cells(
        name: String,
        word: String,
        tag: Option<OwnershipTag>,
        tone: Tone,
        selected: bool,
        mono: bool,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .w_full()
            .h(px(SIDEBAR_ROW))
            .px(px(tokens::ROW_PADDING[1]))
            .text_size(px(SIZE_BODY))
            .when(selected, |el| el.bg(rgb(theme().raised)))
            .child(
                // gpui 0.2.2 keeps the first measure of unwrapped text, taken
                // before the row shrinks it; a one-line clamp measures again
                // at the final width, so the ellipsis is drawn (#162).
                div()
                    .flex_1()
                    .min_w_0()
                    .text_ellipsis()
                    .line_clamp(1)
                    .when(mono, |el| el.font_family(tokens::MONO_FAMILY))
                    .when(selected, |el| el.font_weight(FontWeight::SEMIBOLD))
                    .child(name),
            )
            .child(match tag {
                Some(tag) => ownership_tag(tag),
                None => div()
                    .flex_shrink_0()
                    .text_size(px(SIZE_SECONDARY))
                    .text_color(rgb(tokens::color(tone.tokens().text)))
                    .child(word),
            })
    }
    /// A sidebar line that only reads, such as a package or a file.
    fn sidebar_line(
        &self,
        name: String,
        word: String,
        tone: Tone,
        selected: bool,
        indent: f32,
    ) -> AnyElement {
        let index = self.ax_text_sequence.get();
        self.ax_text_sequence.set(index + 1);
        let label = if word.is_empty() {
            name.clone()
        } else {
            format!("{name}, {word}")
        };
        Self::sidebar_cells(name, word, None, tone, selected, true)
            .relative()
            .pl(px(tokens::ROW_PADDING[1] + indent))
            .child(self.static_text_node(format!("text-{index}"), label))
            .into_any_element()
    }
    /// A sidebar row that acts: a node, a topic, the runtime profile or
    /// Supported capabilities. VoiceOver reads the name and the word.
    #[allow(clippy::too_many_arguments)]
    fn sidebar_row(
        &self,
        id: impl Into<ElementId>,
        name: String,
        word: String,
        tag: Option<OwnershipTag>,
        selected: bool,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tone = match &action {
            Action::Pick(_) => self.state.environment_row().map_or(Tone::Plain, |r| r.tone),
            Action::SelectNode(_) | Action::Topic(_) | Action::ShowCapabilities => Tone::Muted,
            _ => Tone::Plain,
        };
        let id = id.into();
        let label = if word.is_empty() {
            name.clone()
        } else {
            format!("{name}, {word}")
        };
        let mono = !matches!(action, Action::ShowCapabilities | Action::Send(_));
        let styled = Self::sidebar_cells(name, word, tag, tone, selected, mono)
            .id(id.clone())
            .relative()
            .border_1()
            .border_color(transparent_black())
            .text_color(rgb(if enabled { theme().text } else { theme().muted }));
        self.control(id, label, styled, action, enabled, cx)
    }
    /// The arguments field under the selected program, labelled for it, with
    /// the refusal under the field and one static text row per argument of
    /// the split vector (#89). The field stays enabled while a run is active:
    /// the text applies to the next Start only.
    fn arguments_block(&self, program: &str, cx: &mut Context<Self>) -> AnyElement {
        let label = arguments_field_label(program);
        let mut block = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.text_block(label.clone()))
            .child(self.value_field_element(Field::Arguments, true, label, cx))
            .children(self.field_error_block(Field::Arguments));
        for row in self.state.arguments.rows() {
            block = block.child(self.text_block(row));
        }
        block.into_any_element()
    }
    /// The launch bar's Program picker (#165): the program name with a
    /// chevron, opening a popover with the file choice, the selected launch
    /// file's arguments and the arguments field. The toggle stays enabled
    /// while a run is active, as the field does; only the file choice is
    /// gated.
    fn program_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.state;
        let menu = self.program_menu.then(|| {
            let mut menu = div()
                .absolute()
                // It takes every click, so the view under it never takes the
                // focus from the arguments field (#279).
                .occlude()
                // A press outside closes it and does nothing more (#349).
                .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                    // Closing removes the arguments field, a write moment (#91).
                    view.flush_arguments();
                    view.program_menu = false;
                    cx.notify();
                    cx.stop_propagation();
                }))
                .top(px(tokens::BUTTON_HEIGHT + 4.))
                .left_0()
                .w(px(tokens::INSPECTOR_WIDTH))
                .p(px(tokens::SECTION_GAP))
                .flex()
                .flex_col()
                .gap_2()
                .bg(rgb(theme().panel))
                .border_1()
                .border_color(rgb(theme().line))
                .rounded(px(tokens::RADIUS_CONTROL))
                .child(self.button(
                    "program-file",
                    "Choose a Python file…",
                    Action::Pick(Picker::Program),
                    !state.is_busy(),
                    cx,
                ));
            if let Some(selected) = &state.selected_entry_point {
                for argument in &state.launch_arguments {
                    menu = menu.child(self.text_block(launch_argument_row(argument)));
                }
                menu = menu.child(self.arguments_block(&selected.name, cx));
            } else if let Some(program) = state.program_name() {
                menu = menu.child(self.arguments_block(&program, cx));
            }
            deferred(menu).with_priority(1)
        });
        div()
            .relative()
            .flex_shrink_0()
            .child(
                self.button(
                    "program",
                    state
                        .program_name()
                        .unwrap_or_else(|| "Select program…".into()),
                    Action::ProgramMenu,
                    true,
                    cx,
                ),
            )
            .children(menu)
            .into_any_element()
    }
    fn text_block(&self, text: impl Into<SharedString>) -> AnyElement {
        self.sized_text_block(text, SIZE_BODY)
    }
    /// A muted text block at the given token size, such as the 12 px
    /// secondary labels of the launch bar (#146).
    fn sized_text_block(&self, text: impl Into<SharedString>, size: f32) -> AnyElement {
        let text = text.into();
        let label = text.to_string();
        let index = self.ax_text_sequence.get();
        self.ax_text_sequence.set(index + 1);
        div()
            .relative()
            .text_size(px(size))
            .text_color(rgb(theme().muted))
            .child(text)
            .child(self.static_text_node(format!("text-{index}"), label))
            .into_any_element()
    }
    /// A ROS identifier (topic, node, package, file or path name, frame
    /// id) as a text block in the bundled mono family (#143, #144). Every
    /// identifier render site goes through here, so a review greps one name.
    fn mono_block(&self, text: impl Into<SharedString>) -> AnyElement {
        div()
            .font_family(tokens::MONO_FAMILY)
            .child(self.text_block(text))
            .into_any_element()
    }
    fn static_text_node(&self, id: String, label: String) -> AnyElement {
        static_text_node(self.ax_nodes.clone(), id, label)
    }
    /// The inline diagnostic treatment for an error shown next to the thing
    /// it concerns, such as a failed delete under its run record (#80).
    fn diagnostic_block(&self, text: impl Into<SharedString>) -> AnyElement {
        let text = text.into();
        let label = text.to_string();
        let index = self.ax_text_sequence.get();
        self.ax_text_sequence.set(index + 1);
        div()
            .relative()
            .text_size(px(SIZE_BODY))
            .px_4()
            .py_2()
            .text_color(rgb(theme().amber))
            .child(text)
            .child(self.static_text_node(format!("text-{index}"), label))
            .into_any_element()
    }
    /// A status region rendered from `WorkbenchState::status_nodes`. The node's
    /// label is the display string and its id is stable, so the accessibility
    /// node announces the same words the sighted user reads.
    fn status_block(&self, node: StatusNode) -> AnyElement {
        self.sized_status_block(node, SIZE_BODY)
    }
    fn sized_status_block(&self, node: StatusNode, size: f32) -> AnyElement {
        let StatusNode { id, label, tone } = node;
        let tokens = tone.tokens();
        let block = div()
            .relative()
            .text_size(px(size))
            .text_color(rgb(tokens::color(tokens.text)))
            .child(label.clone());
        block
            .child(self.static_text_node(id.to_owned(), label))
            .into_any_element()
    }
    /// The inline diagnostics (#107, #258) the fault banner shows.
    fn banners(&self) -> Vec<StatusNode> {
        inline_diagnostics(
            self.state.diagnostic.as_deref(),
            self.state.bridge_fault().as_deref(),
            self.settings_diagnostic.as_deref(),
        )
    }
    /// The launch bar (#146): the Program group, the Simulation group and
    /// the sim and wall clock with the simulation phrase. It keeps one line
    /// at and above `tokens::WRAP_BELOW_WIDTH` and wraps below it.
    fn launch_bar(&self, height: f32, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.state;
        let separator = || {
            div()
                .flex_shrink_0()
                .w(px(tokens::HAIRLINE))
                .h_5()
                .bg(rgb(theme().line))
        };
        let label = |text: &'static str| div().flex_shrink_0().child(self.text_block(text));
        let small = |text: &'static str| self.sized_text_block(text, SIZE_SECONDARY);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let (start, start_enabled) = state.start_program();
        let mut bar = div()
            .min_h(px(height))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2p5()
            .px(px(PANEL_PADDING_X))
            .bg(rgb(theme().panel))
            .border_b_1()
            .border_color(rgb(theme().line))
            .map(|bar| {
                if f32::from(window.viewport_size().width) < tokens::WRAP_BELOW_WIDTH {
                    bar.flex_wrap()
                } else {
                    bar.overflow_hidden()
                }
            })
            .child(label("Program"))
            .child(self.program_picker(cx))
            .child(self.button(
                "build",
                match state.build_disabled_reason() {
                    Some(reason) => format!("Build, {reason}"),
                    None => "Build".to_owned(),
                },
                Action::Send(Command::Build),
                state.can_build(),
                cx,
            ))
            .child(self.sized_status_block(state.build_status(now), SIZE_SECONDARY))
            // The button reads Start program; a disabled reason is its
            // tooltip and VoiceOver value (#353).
            .child(match state.start_disabled_reason() {
                Some(reason) => self.unavailable("start", "Start program", reason, cx),
                None => self.button(
                    "start",
                    "Start program",
                    Action::Send(start_command(start)),
                    start_enabled,
                    cx,
                ),
            })
            // Stop owned run shows only while a started run is there to stop (#163, #178).
            .when(state.stop_owned_run_shown(), |bar| {
                bar.child(self.button(
                    "stop",
                    "Stop owned run",
                    Action::Send(Command::Stop),
                    state.can_stop(),
                    cx,
                ))
            })
            .child(separator())
            .child(label("Simulation"));
        if state.simulation_open() {
            let paused = state.world == World::Paused;
            let settled = !matches!(state.world, World::Pending(_));
            bar = bar
                .child(
                    self.mono_block(
                        state
                            .simulation_configuration()
                            .unwrap_or_else(|| "simulation".into()),
                    ),
                )
                .child(if paused {
                    self.button(
                        "resume",
                        "Resume world",
                        Action::Send(Command::Resume),
                        state.scene.is_some() && settled,
                        cx,
                    )
                } else {
                    self.button(
                        "pause",
                        "Pause world",
                        Action::Send(Command::Pause),
                        state.scene.is_some() && settled,
                        cx,
                    )
                })
                .child(self.button(
                    "reset",
                    "Reset world…",
                    Action::Reset,
                    state.scene.is_some() && settled,
                    cx,
                ))
                // Closes the simulation by the Stop path; nothing owned is
                // active (#178), started or not (#259).
                .when(state.can_close_simulation(), |bar| {
                    bar.child(self.button(
                        "close-simulation",
                        "Close simulation",
                        Action::Send(Command::Stop),
                        true,
                        cx,
                    ))
                })
                .child(separator());
            // One compact clock chip (#353): it shrinks with an ellipsis
            // last, and a narrow window drops the wall time first.
            let wide = f32::from(window.viewport_size().width) >= CLOCK_WALL_BELOW_WIDTH;
            let mut chip = div()
                .flex()
                .items_baseline()
                .gap_1p5()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .px_2()
                .py_0p5()
                .rounded(px(tokens::RADIUS_CONTROL))
                .border_1()
                .border_color(rgb(theme().line));
            if let Some((sim, wall)) = state.clock() {
                chip = chip
                    .child(small("sim"))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme().text))
                            .child(sim),
                    )
                    .when(wide, |chip| {
                        chip.child(small("wall"))
                            .child(div().flex_shrink_0().child(self.text_block(wall)))
                    });
            }
            // The phrase is the clamped div's own text, as the fault
            // banner's is: a one-line clamp measures again at the final
            // width, so a cut status ends with the ellipsis (#162, #349).
            let phrase = state.simulation_phrase();
            bar = bar.child(
                chip.child(
                    div()
                        .relative()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_normal()
                        .text_ellipsis()
                        .line_clamp(1)
                        .text_size(px(SIZE_BODY))
                        .text_color(rgb(tokens::color(phrase.tone.tokens().text)))
                        .child(phrase.label.clone())
                        .child(self.static_text_node(phrase.id.to_owned(), phrase.label)),
                ),
            );
        } else {
            bar = bar
                .child(self.text_block("none"))
                .child(self.button(
                    "open-simulation",
                    "Open simulation…",
                    Action::Pick(Picker::Simulation),
                    !state.is_busy(),
                    cx,
                ))
                .child(small("the graph and your program work without one"));
        }
        bar.into_any_element()
    }
    fn viewport(&self, cx: &mut Context<Self>) -> AnyElement {
        let bounds_store = self.viewport_bounds.clone();
        let ax_nodes = self.ax_nodes.clone();
        let camera_focus = self.camera_focus.clone();
        self.ax_registry.borrow_mut().insert(
            "scene-camera".into(),
            (
                Action::FocusCamera,
                camera_focus.clone(),
                self.state.frame.is_some(),
            ),
        );
        let image = self.image.clone();
        let painted = self.painted.clone();
        let frame_size = self
            .state
            .frame_descriptor
            .as_ref()
            .map(|f| (f.width as f32, f.height as f32));
        let probe = self.controller.presentation_probe();
        let measurement = self
            .state
            .scene_identity
            .clone()
            .zip(self.state.frame_descriptor.clone())
            .zip(self.state.frame_received_at);
        div()
            .id("scene-viewport")
            .flex()
            .flex_shrink_0()
            .relative()
            .size_full()
            .bg(rgb(theme().deep))
            .border_1()
            .border_color(rgb(theme().deep))
            .track_focus(&self.camera_focus)
            .tab_index(0)
            .focus(|s| s.border_color(rgb(theme().text)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, _| {
                    view.camera_focus.focus(window);
                    view.drag = Some(event.position);
                }),
            )
            // The middle button always pans (#352).
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|view, event: &MouseDownEvent, window, _| {
                    view.camera_focus.focus(window);
                    view.drag = Some(event.position);
                }),
            )
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                // A splitter drag that crosses the viewport never orbits (#351).
                if view.splitter.is_some() {
                    view.drag = None;
                    return;
                }
                let middle = event.pressed_button == Some(MouseButton::Middle);
                if middle || event.pressed_button == Some(MouseButton::Left) {
                    // Only a press in the viewport starts a drag (#349).
                    if let Some(previous) = view.drag {
                        let delta = event.position - previous;
                        let x = f32::from(delta.x) as f64;
                        let y = f32::from(delta.y) as f64;
                        if x != 0. || y != 0. {
                            let command = drag_command(
                                view.camera_mode,
                                middle,
                                event.modifiers.shift,
                                x,
                                y,
                            );
                            view.send_camera(command, cx);
                        }
                        view.drag = Some(event.position);
                    }
                } else {
                    view.drag = None;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, _| {
                    view.drag = None;
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|view, _, _, _| {
                    view.drag = None;
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, event: &MouseDownEvent, _, _| {
                    let bounds = view.painted.get();
                    if let Some(frame) = &view.state.frame_descriptor {
                        let point = event.position - bounds.origin;
                        let x = f32::from(point.x) as f64 / f32::from(bounds.size.width) as f64;
                        let y = f32::from(point.y) as f64 / f32::from(bounds.size.height) as f64;
                        view.controller.send(Command::Camera(CameraCommand::Pick {
                            x,
                            y,
                            sequence: frame.sequence,
                        }));
                    }
                }),
            )
            .on_scroll_wheel(cx.listener(|view, event: &ScrollWheelEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(16.));
                view.send_camera(
                    CameraCommand::Zoom {
                        amount: f32::from(delta.y) as f64 * 0.01,
                    },
                    cx,
                );
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                // Arrows orbit, Shift+arrows pan (#352). Cmd keys belong to
                // the window (Cmd-0 hides the sidebar, #351).
                if event.keystroke.modifiers.platform {
                    return;
                }
                let step = |x, y| {
                    let mode = if event.keystroke.modifiers.shift {
                        CameraAction::Pan
                    } else {
                        CameraAction::Orbit
                    };
                    Some(drag_command(mode, false, false, x, y))
                };
                let command = match event.keystroke.key.as_str() {
                    "left" => step(-10., 0.),
                    "right" => step(10., 0.),
                    "up" => step(0., -10.),
                    "down" => step(0., 10.),
                    "+" | "=" => Some(CameraCommand::Zoom { amount: 0.2 }),
                    "-" => Some(CameraCommand::Zoom { amount: -0.2 }),
                    "0" => Some(CameraCommand::ResetCamera),
                    _ => None,
                };
                if let Some(command) = command {
                    view.send_camera(command, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                canvas(
                    move |bounds, _, _| {
                        bounds_store.set(bounds);
                    },
                    move |bounds, _, window, _| {
                        let visible = bounds.intersect(&window.content_mask().bounds);
                        if visible.size.width > px(0.) && visible.size.height > px(0.) {
                            ax_nodes.borrow_mut().push(AxNode {
                                id: "scene-camera".into(),
                                label: "Scene camera. Arrow keys orbit, Shift and arrow keys pan, plus and minus zoom, zero resets.".into(),
                                value: String::new(),
                                role: AxRole::Button, enabled: image.is_some(),
                                bounds: visible, focused: camera_focus.is_focused(window), selected: false,
                            });
                        }
                        let bounds = frame_size.map_or(bounds, |frame| {
                            let (x, y, w, h) = letterbox(
                                (f32::from(bounds.size.width), f32::from(bounds.size.height)),
                                frame,
                            );
                            Bounds::new(
                                bounds.origin + point(px(x), px(y)),
                                size(px(w), px(h)),
                            )
                        });
                        painted.set(bounds);
                        if let Some(image) = image
                            && window
                                .paint_image(bounds, Corners::all(px(0.)), image, 0, false)
                                .is_ok()
                            && let Some(((identity, descriptor), received)) = measurement
                        {
                            probe.submitted(&identity, descriptor.sequence, received);
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
    /// The Scene view (#152): the frame letterboxed on the deep ground with
    /// the HUD over it, or the empty state when no simulation is open. It
    /// fills the center view the layout leaves, so banner rows above the tabs
    /// shrink it and never push the HUD's actions off screen (#252).
    fn render_scene(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let hud = match self.state.scene_view(self.selected_entity) {
            SceneView::Empty { message, action } => {
                return div()
                    .size_full()
                    .bg(rgb(theme().deep))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(self.text_block(message))
                    .child(self.button(
                        "simulation-file",
                        action,
                        Action::Pick(Picker::Simulation),
                        !self.state.is_busy(),
                        cx,
                    ))
                    .into_any_element();
            }
            SceneView::Live(hud) => hud,
        };
        let mut breadcrumb = div()
            .flex()
            .gap_1()
            .font_family(tokens::MONO_FAMILY)
            .text_size(px(SIZE_BODY))
            .text_color(rgb(theme().text))
            .child(hud.configuration.clone());
        if let Some(model) = &hud.model {
            breadcrumb = breadcrumb.child("/").child(model.clone());
        }
        if let Some(frame) = &hud.frame {
            breadcrumb = breadcrumb
                .child("/")
                .child(div().font_weight(FontWeight::MEDIUM).child(frame.clone()));
        }
        let label = [
            Some(hud.configuration.clone()),
            hud.model.clone(),
            hud.frame.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" / ");
        breadcrumb = breadcrumb
            .relative()
            .child(self.static_text_node("scene-breadcrumb".into(), label));
        // The breadcrumb and the generation get the action links' opaque
        // backing, so they read on a light world too (#274).
        let mut top = div()
            .flex()
            .items_center()
            .gap_3()
            .px_1()
            .rounded(px(tokens::RADIUS_CONTROL))
            .bg(rgb(theme().deep))
            .child(breadcrumb);
        if let Some(generation) = hud.generation {
            let chip = StatusNode {
                id: "scene-generation",
                label: format!("generation {generation}"),
                tone: Tone::Plain,
            };
            top = top.child(self.frame_chip(chip, GENERATION_TOOLTIP.into(), cx));
        }
        // The camera toolbar (#352) has no backing of its own: each button
        // keeps its opaque fill, so it reads on a light world (#260, #349).
        // It is one row: a narrow pane moves all but Orbit and Pan into
        // More (#350).
        let compact = width < CAMERA_TOOLBAR_COMPACT_BELOW;
        let mut actions = div()
            .flex()
            .flex_shrink_0()
            .ml_auto()
            .items_center()
            .gap_2();
        let live = self.state.frame.is_some();
        for action in CameraAction::ALL
            .into_iter()
            .filter(|a| !compact || a.is_mode())
        {
            actions = actions.child(self.camera_button(action, live, cx));
        }
        if compact {
            actions = actions.child(self.camera_more(live, cx));
        }
        actions = actions.child(self.overlays_control(cx));
        // The gizmo, the chips and the hint get the toolbar's opaque
        // backing, so they read on a light world too (#289).
        let backing = || {
            div()
                .px_1()
                .rounded(px(tokens::RADIUS_CONTROL))
                .bg(rgb(theme().deep))
        };
        let gizmo = self.gizmo(live, cx);
        let inset = px(VIEW_PADDING[0]);
        let mut status = div()
            .flex()
            .items_center()
            .gap_2()
            .child(self.frame_chip(hud.frames, hud.status, cx));
        if !hud.not_rendered.is_empty() {
            let count = format!("{} not rendered", hud.not_rendered.len());
            status = status.child(
                self.control(
                    "scene-not-rendered".into(),
                    format!("{count}. Show the list in the Inspector."),
                    div()
                        .id("scene-not-rendered")
                        .relative()
                        .px_1()
                        .rounded(px(tokens::RADIUS_CONTROL))
                        .border_1()
                        .border_color(rgb(theme().amber))
                        .bg(rgb(theme().deep))
                        .text_size(px(SIZE_SECONDARY))
                        .text_color(rgb(theme().amber))
                        .child(count),
                    Action::ToggleSceneDiagnostics,
                    true,
                    cx,
                ),
            );
        }
        if let Some(readout) = self.state.nearest_return_label() {
            status = status.child(backing().child(self.text_block(readout)));
        }
        // One HUD line cut with an ellipsis at the pane's width (#350).
        // gpui 0.2.2's `text_ellipsis` measured these lines at a few
        // characters here, so the line is cut before layout.
        let room = width - 2. * VIEW_PADDING[0] - 8.;
        let one_line = |id: &str, text: String, font: Font, size: f32| {
            let shown = cx
                .text_system()
                .line_wrapper(font.clone(), px(size))
                .truncate_line(text.clone().into(), px(room), "\u{2026}", &mut Vec::new());
            backing()
                .relative()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .font(font)
                .text_size(px(size))
                .text_color(rgb(theme().muted))
                .child(shown)
                .child(self.static_text_node(id.into(), text))
        };
        // The latest /rosout line (#354).
        let rosout = self.state.latest_rosout().map(|line| {
            one_line(
                "scene-rosout",
                line,
                font(tokens::MONO_FAMILY),
                SIZE_SECONDARY,
            )
        });
        let hint = (!self.layout.camera_hint_seen).then(|| {
            one_line(
                "scene-camera-hint",
                "Drag to orbit. Shift-drag or middle-drag to pan. Scroll to zoom. Right-click to select.".into(),
                ui_font(),
                SIZE_BODY,
            )
        });
        div()
            .relative()
            .size_full()
            .child(self.viewport(cx))
            .child(
                div()
                    .absolute()
                    .top(inset)
                    .left(inset)
                    .right(inset)
                    .flex()
                    .justify_between()
                    .items_start()
                    .gap_3()
                    .child(top),
            )
            .child(
                div()
                    .absolute()
                    .bottom(inset)
                    .left(inset)
                    .right(inset)
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(gizmo)
                    .children(hint)
                    // The chips and the toolbar share a row; a narrow pane
                    // puts the toolbar on its own row under the chips (#350).
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .items_end()
                            .gap_2()
                            .child(status)
                            .child(actions),
                    )
                    .children(rosout),
            )
            .into_any_element()
    }
    /// One camera toolbar button (#352): Orbit and Pan select a drag mode,
    /// the others send their camera command.
    fn camera_button(
        &self,
        action: CameraAction,
        live: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(format!("camera-{action:?}"));
        let label = self.state.camera_label(action);
        // Select robot with nothing to select says why (#355).
        if let Some(reason) = self.state.camera_unavailable(action, self.selected_entity) {
            return self.unavailable("camera-SelectRobot", label, reason, cx);
        }
        if action.is_mode() {
            return self.button(id, label, Action::CameraMode(action), live, cx);
        }
        let command = self.state.camera_command(action, self.selected_entity);
        let enabled = command.is_some() && live;
        self.button(
            id,
            label,
            // Select robot also selects the entity it focuses.
            match command {
                Some(CameraCommand::Focus { entity }) => Action::Entity(entity),
                command => Action::Send(Command::Camera(
                    command.unwrap_or(CameraCommand::ResetCamera),
                )),
            },
            enabled,
            cx,
        )
    }
    /// The More button of a narrow pane's camera toolbar and its menu
    /// (#350): Top-down, Follow, Select robot and Reset camera, one per row.
    fn camera_more(&self, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let menu = self.camera_menu.then(|| {
            let rows = CameraAction::ALL
                .into_iter()
                .filter(|action| !action.is_mode())
                .map(|action| self.camera_button(action, live, cx))
                .collect::<Vec<_>>();
            deferred(
                div()
                    .absolute()
                    // It takes every click, so nothing under a row acts (#279).
                    .occlude()
                    // A press outside closes it and does nothing more (#349).
                    .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                        view.camera_menu = false;
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .bottom(px(tokens::BUTTON_HEIGHT + 4.))
                    .right_0()
                    .p_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .bg(rgb(theme().panel))
                    .border_1()
                    .border_color(rgb(theme().line))
                    .rounded(px(tokens::RADIUS_CONTROL))
                    .children(rows),
            )
            .with_priority(1)
        });
        div()
            .relative()
            .child(self.button("camera-more", "More", Action::CameraMenu, true, cx))
            .children(menu)
            .into_any_element()
    }
    /// Top-down, and the gizmo's centre, read as selected while the camera
    /// looks straight down (#350).
    fn top_down_active(&self, action: &Action) -> bool {
        let exit = self.state.camera.toggle_top_down();
        self.state.camera.is_top_down()
            && matches!(action, Action::Send(Command::Camera(CameraCommand::Look { yaw, pitch }))
                if *yaw == exit.yaw && *pitch == exit.pitch)
    }
    /// The camera toolbar's Overlays button and its menu (#354): one row
    /// per overlay with a check while on, or muted with the reason it is
    /// disabled.
    fn overlays_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let menu = self.overlays_menu.then(|| {
            let mut menu = div()
                .absolute()
                // It takes every click, so nothing under a row acts (#279).
                .occlude()
                // A press outside closes it and does nothing more (#349).
                .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                    view.overlays_menu = false;
                    cx.notify();
                    cx.stop_propagation();
                }))
                .bottom(px(tokens::BUTTON_HEIGHT + 4.))
                .right_0()
                .min_w(px(tokens::MENU_MIN_WIDTH))
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .bg(rgb(theme().panel))
                .border_1()
                .border_color(rgb(theme().line))
                .rounded(px(tokens::RADIUS_CONTROL));
            for row in self.state.overlay_rows() {
                let id = SharedString::from(format!("overlay-{:?}", row.overlay));
                let enabled = row.reason.is_none();
                let styled = div()
                    .id(id.clone())
                    .relative()
                    .flex()
                    .items_start()
                    .gap_2()
                    .px(px(tokens::BUTTON_PADDING_X))
                    .py_1()
                    .rounded(px(tokens::RADIUS_CONTROL))
                    .text_size(px(SIZE_BODY))
                    .text_color(rgb(if enabled { theme().text } else { theme().muted }))
                    .child(div().w(px(12.)).child(if row.on { "\u{2713}" } else { "" }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().whitespace_nowrap().child(row.label.clone()))
                            .children(row.reason.clone().map(|reason| {
                                div()
                                    .whitespace_nowrap()
                                    .text_size(px(SIZE_SECONDARY))
                                    .child(reason)
                            })),
                    );
                let value = row
                    .reason
                    .unwrap_or_else(|| if row.on { "On" } else { "Off" }.to_owned());
                menu = menu.child(self.control_with_value(
                    id.into(),
                    row.label,
                    value,
                    styled,
                    Action::ToggleOverlay(row.overlay),
                    enabled,
                    cx,
                ));
            }
            deferred(menu).with_priority(1)
        });
        div()
            .relative()
            .child(self.button(
                "camera-overlays",
                "Overlays",
                Action::OverlaysMenu,
                true,
                cx,
            ))
            .children(menu)
            .into_any_element()
    }
    /// The header's Appearance button and its menu (#349): System, Light
    /// and Dark, the same choice as View → Appearance, with a check on the
    /// current one.
    fn appearance_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let menu = self.appearance_menu.then(|| {
            let mut menu = div()
                .absolute()
                // It takes every click, so nothing under a row acts (#279).
                .occlude()
                // A press outside closes it and does nothing more (#349).
                .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                    view.appearance_menu = false;
                    cx.notify();
                    cx.stop_propagation();
                }))
                .top(px(tokens::BUTTON_HEIGHT + 4.))
                .right_0()
                .min_w(px(tokens::MENU_MIN_WIDTH))
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .bg(rgb(theme().panel))
                .border_1()
                .border_color(rgb(theme().line))
                .rounded(px(tokens::RADIUS_CONTROL));
            for appearance in Appearance::ALL {
                let id = SharedString::from(format!("appearance-{appearance:?}"));
                let on = appearance == self.appearance;
                let styled = div()
                    .id(id.clone())
                    .relative()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px(px(tokens::BUTTON_PADDING_X))
                    .py_1()
                    .rounded(px(tokens::RADIUS_CONTROL))
                    .text_size(px(SIZE_BODY))
                    .text_color(rgb(theme().text))
                    .child(div().w(px(12.)).child(if on { "\u{2713}" } else { "" }))
                    .child(div().whitespace_nowrap().child(appearance.label()));
                menu = menu.child(self.control_with_value(
                    id.into(),
                    appearance.label().to_owned(),
                    if on { "Selected" } else { "Not selected" }.to_owned(),
                    styled,
                    Action::Appearance(appearance),
                    true,
                    cx,
                ));
            }
            deferred(menu).with_priority(1)
        });
        div()
            .relative()
            .child(self.button(
                "appearance",
                format!("Appearance: {}", self.appearance.label()),
                Action::AppearanceMenu,
                true,
                cx,
            ))
            .children(menu)
            .into_any_element()
    }
    /// The live axis gizmo (#352): each world axis drawn from the camera
    /// direction in its token colour, its end a button that looks along it,
    /// and the centre a button for Top-down.
    fn gizmo(&self, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        const SIZE: f32 = 64.;
        const LENGTH: f32 = 22.;
        const END: f32 = 16.;
        let camera = self.state.camera;
        let ends: Vec<_> = Axis::ALL
            .into_iter()
            .zip(camera.axes())
            .map(|(axis, (x, y))| (axis, x as f32 * LENGTH, y as f32 * LENGTH))
            .collect();
        let colour = |axis: Axis| match axis {
            Axis::X => tokens::color("axis-x"),
            Axis::Y => tokens::color("axis-y"),
            Axis::Z => tokens::color("axis-z"),
        };
        let lines = ends.clone();
        let mut gizmo = div()
            .relative()
            .w(px(SIZE))
            .h(px(SIZE))
            .rounded(px(tokens::RADIUS_CONTROL))
            .bg(rgb(theme().deep))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let centre = bounds.center();
                        for (axis, x, y) in &lines {
                            let mut line = PathBuilder::stroke(px(2.));
                            line.move_to(centre);
                            line.line_to(centre + point(px(*x), px(*y)));
                            if let Ok(path) = line.build() {
                                window.paint_path(path, rgb(colour(*axis)));
                            }
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        let at = |x: f32, y: f32, size: f32| (SIZE / 2. + x - size / 2., SIZE / 2. + y - size / 2.);
        let (left, top) = at(0., 0., 10.);
        gizmo = gizmo.child(
            div().absolute().left(px(left)).top(px(top)).child(
                self.control(
                    "gizmo-top-down".into(),
                    self.state.camera_label(CameraAction::TopDown).into(),
                    div()
                        .id("gizmo-top-down")
                        .size(px(10.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(theme().text_secondary))
                        .bg(rgb(theme().deep)),
                    Action::Send(Command::Camera(camera.toggle_top_down().look())),
                    enabled,
                    cx,
                ),
            ),
        );
        for (axis, x, y) in ends {
            let id = SharedString::from(format!("gizmo-axis-{}", axis.label()));
            let (left, top) = at(x, y, END);
            gizmo = gizmo.child(
                div().absolute().left(px(left)).top(px(top)).child(
                    self.control(
                        id.clone().into(),
                        format!("Look along the {} axis", axis.label()),
                        div()
                            .id(id)
                            .size(px(END))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(transparent_black())
                            .text_size(px(SIZE_SECONDARY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colour(axis)))
                            .child(axis.label()),
                        Action::Send(Command::Camera(camera.snap(axis).look())),
                        enabled,
                        cx,
                    ),
                ),
            );
        }
        gizmo.into_any_element()
    }
    /// The second pane's close button: a square with a cross, read as
    /// Close split by VoiceOver and shown as its tooltip (#350).
    fn close_split(&self, cx: &mut Context<Self>) -> AnyElement {
        let id = "close-split";
        let styled = div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(tokens::BUTTON_HEIGHT))
            .rounded(px(tokens::RADIUS_CONTROL))
            .border_1()
            .border_color(rgb(theme().line))
            .bg(rgb(theme().panel))
            .text_size(px(SIZE_BODY))
            .text_color(rgb(theme().text))
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                if *hovered {
                    view.hovered_unavailable = Some(id);
                } else if view.hovered_unavailable == Some(id) {
                    view.hovered_unavailable = None;
                }
                cx.notify();
            }))
            .child("\u{d7}")
            .when(self.hovered_unavailable == Some(id), |el| {
                el.child(hover_tip("Close split"))
            });
        self.control(
            id.into(),
            "Close split".to_owned(),
            styled,
            Action::CloseSplit,
            true,
            cx,
        )
    }
    /// A mono chip with a sentence (#352): the frame chip `25/26 fps`, amber
    /// below 90 %, and the run generation (#355). A hover shows the
    /// sentence above it, which is also its VoiceOver value.
    fn frame_chip(&self, chip: StatusNode, sentence: String, cx: &mut Context<Self>) -> AnyElement {
        let nodes = self.ax_nodes.clone();
        let (id, label) = (chip.id, chip.label.clone());
        let value = sentence.clone();
        div()
            .id(id)
            .relative()
            .px_1()
            .rounded(px(tokens::RADIUS_CONTROL))
            .bg(rgb(theme().deep))
            .font_family(tokens::MONO_FAMILY)
            .text_size(px(SIZE_SECONDARY))
            .text_color(rgb(tokens::color(chip.tone.tokens().text)))
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                if *hovered {
                    view.hovered_unavailable = Some(id);
                } else if view.hovered_unavailable == Some(id) {
                    view.hovered_unavailable = None;
                }
                cx.notify();
            }))
            .child(chip.label)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let bounds = bounds.intersect(&window.content_mask().bounds);
                        if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                            nodes.borrow_mut().push(AxNode {
                                id: id.into(),
                                label,
                                value,
                                role: AxRole::StaticText,
                                enabled: true,
                                bounds,
                                focused: false,
                                selected: false,
                            });
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .when(self.hovered_unavailable == Some(id), |el| {
                el.child(hover_tip(sentence))
            })
            .into_any_element()
    }
    /// The 4 px hit area of one splitter (#351), `at` px from the region
    /// edge it follows: the left of the row for the sidebar and the panes,
    /// the right for the inspector, the top of the bottom pane for it. A
    /// press starts a drag and never reaches the region under it; a
    /// double-click sets the drawn size.
    fn splitter(&self, splitter: Splitter, at: f32, cx: &mut Context<Self>) -> AnyElement {
        let half = px(2.);
        let el = div()
            .id(match splitter {
                Splitter::Sidebar => "splitter-sidebar",
                Splitter::Inspector => "splitter-inspector",
                Splitter::Output => "splitter-output",
                Splitter::Panes => "splitter-panes",
            })
            .absolute();
        match splitter {
            Splitter::Sidebar | Splitter::Panes => el.top_0().bottom_0().left(px(at) - half),
            Splitter::Inspector => el.top_0().bottom_0().right(px(at) - half),
            Splitter::Output => el.left_0().right_0().top(px(at) - half),
        }
        .map(|el| match splitter {
            Splitter::Output => el.h(half * 2.).cursor(CursorStyle::ResizeUpDown),
            _ => el.w(half * 2.).cursor(CursorStyle::ResizeLeftRight),
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                if event.click_count == 2 {
                    view.splitter = None;
                    view.layout.reset(splitter);
                    view.save_layout(cx);
                } else {
                    view.splitter = Some(splitter);
                }
                cx.stop_propagation();
            }),
        )
        .into_any_element()
    }
    /// The active center view (#151). Only the active view is built, so a
    /// view that is not shown does no work and registers no controls.
    fn render_main(
        &mut self,
        view: View,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = div()
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .py(px(VIEW_PADDING[0]))
            .px(px(VIEW_PADDING[1]));
        match view {
            View::Scene => self.render_scene(width, cx),
            View::Packages => self.render_packages(content, cx),
            View::Graph => {
                let frame = self.graph_frame();
                if self.graph_zoom.follow(&self.state, self.graph_scope, frame) {
                    self.graph_scroll.set_offset(Point::default());
                } else if frame.0 <= 0. {
                    // The frame is not laid out yet: fit on the next frame.
                    window.request_animation_frame();
                }
                self.render_graph(content, cx)
            }
            View::Runs => self.render_runs(content, cx),
            View::Recordings => self.render_recordings(content, cx),
        }
    }
    /// A view heading: the title in weight 600 and a 12 px muted note, or
    /// a control, at the right.
    fn view_heading(&self, title: impl Into<SharedString>, note: AnyElement) -> AnyElement {
        div()
            .flex()
            .items_baseline()
            .justify_between()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
            .child(note)
            .into_any_element()
    }
    /// One 12 px table cell in the text colour, in the mono family for a ROS
    /// name, with its static text node.
    fn cell(&self, text: impl Into<SharedString>, mono: bool, color: u32) -> AnyElement {
        let text = text.into();
        let label = text.to_string();
        let index = self.ax_text_sequence.get();
        self.ax_text_sequence.set(index + 1);
        div()
            .relative()
            .min_w_0()
            .text_size(px(SIZE_SECONDARY))
            .text_color(rgb(color))
            .when(mono, |el| el.font_family(tokens::MONO_FAMILY))
            .child(text)
            .child(self.static_text_node(format!("text-{index}"), label))
            .into_any_element()
    }
    /// A table as drawn: a muted header row over a line hairline, then the
    /// rows over raised hairlines. `widths` are column fractions; a raised
    /// row has the raised fill.
    fn table(
        &self,
        headers: &[&'static str],
        widths: &[f32],
        rows: Vec<(bool, Vec<AnyElement>)>,
    ) -> AnyElement {
        let row = |cells: Vec<AnyElement>| {
            div()
                .flex()
                .items_start()
                .children(cells.into_iter().zip(widths).map(|(cell, width)| {
                    div()
                        .w(relative(*width))
                        .min_w_0()
                        .py(px(ROW_PADDING[0]))
                        .pr(px(ROW_PADDING[0] * 2.))
                        .child(cell)
                }))
        };
        let header = headers
            .iter()
            .map(|header| self.cell(*header, false, theme().muted))
            .collect();
        div()
            .flex()
            .flex_col()
            .child(row(header).border_b_1().border_color(rgb(theme().line)))
            .children(rows.into_iter().map(|(raised, cells)| {
                row(cells)
                    .border_b_1()
                    .border_color(rgb(theme().raised))
                    .when(raised, |el| el.bg(rgb(theme().raised)))
            }))
            .into_any_element()
    }
    fn paragraph(&self, text: &'static str) -> AnyElement {
        div()
            .max_w(px(SIZE_SECONDARY * 35.))
            .child(self.cell(text, false, theme().text_secondary))
            .into_any_element()
    }
    fn render_packages(&self, mut content: Div, cx: &mut Context<Self>) -> AnyElement {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let Some((title, note)) = self.state.packages_heading(now) else {
            return content
                .child(self.view_heading("Packages", div().into_any_element()))
                .child(self.button(
                    "open-main",
                    "Open workspace…",
                    Action::Pick(Picker::Workspace),
                    true,
                    cx,
                ))
                .into_any_element();
        };
        content = content.child(self.view_heading(title, self.cell(note, false, theme().muted)));
        let mut entry_index = 0usize;
        let mut entry_cell = |entry: &views::PackageEntry, cx: &mut Context<Self>| {
            entry_index += 1;
            if entry.deferred {
                return div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.cell(entry.name.clone(), true, theme().text))
                    .child(self.cell(views::DEFERRED_LAUNCH_FILE, false, theme().muted))
                    .into_any_element();
            }
            let package = &entry.entry;
            div()
                .font_family(tokens::MONO_FAMILY)
                .text_size(px(SIZE_SECONDARY))
                .child(self.button(
                    ("entry", entry_index),
                    entry.name.clone(),
                    Action::Link(Box::new(Action::Send(Command::SelectEntryPoint {
                        package: entry.package.clone(),
                        name: package.name.clone(),
                    }))),
                    self.state.can_select_entry_point(package),
                    cx,
                ))
                .into_any_element()
        };
        let mut rows = Vec::new();
        for package in self.state.package_rows(now) {
            let mut entries = |entries: &[views::PackageEntry], cx: &mut Context<Self>| {
                div()
                    .flex()
                    .flex_col()
                    .children(entries.iter().map(|entry| entry_cell(entry, cx)))
                    .into_any_element()
            };
            let programs = entries(&package.programs, cx);
            let launch_files = entries(&package.launch_files, cx);
            rows.push((
                false,
                vec![
                    // A package name is one word: cut with an ellipsis, never
                    // broken mid-word (#162). The readability notes sit under
                    // it, inside the row (#165).
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().truncate().child(self.cell(
                            package.name.clone(),
                            true,
                            theme().text,
                        )))
                        .children(
                            package
                                .notes
                                .iter()
                                .map(|note| self.sized_text_block(note.clone(), SIZE_SECONDARY)),
                        )
                        .into_any_element(),
                    self.cell(package.build_type.clone(), false, theme().text),
                    programs,
                    launch_files,
                    self.cell(package.build.clone(), false, theme().text),
                ],
            ));
        }
        content = content
            .child(self.table(
                &["Package", "Build type", "Programs", "Launch files", "Build"],
                &[0.24, 0.14, 0.2, 0.28, 0.14],
                rows,
            ))
            .child(self.paragraph(views::PACKAGES_PARAGRAPH));
        content.into_any_element()
    }
    /// The Graph view (#167): the header row with the scope toggle, the
    /// note naming the topics not drawn and `Show all topics`, then the
    /// diagram frame filling the height left. Edges are painted under the
    /// boxes; boxes are buttons that select.
    fn render_graph(&self, content: Div, cx: &mut Context<Self>) -> AnyElement {
        let diagram = self.state.diagram(self.graph_scope, self.graph_zoom.zoom);
        // The row wraps, so a split pane keeps the zoom group and Fit (#358).
        let mut header = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("ROS graph"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .line_clamp(1)
                    .child(self.cell(
                        self.state.graph_note().unwrap_or_default(),
                        false,
                        theme().muted,
                    )),
            );
        for (scope, label) in [
            (views::Scope::AroundSelection, "Around the selection"),
            (views::Scope::AllTopics, "All topics"),
        ] {
            let active = self.graph_scope == scope;
            let id = ElementId::from(("graph-scope", scope as usize));
            let styled = div()
                .id(id.clone())
                .relative()
                .flex_shrink_0()
                .border_1()
                .border_color(transparent_black())
                .text_size(px(SIZE_SECONDARY))
                .text_color(rgb(if active { theme().text } else { theme().muted }))
                .when(active, |el| el.underline())
                .child(label);
            header = header.child(self.control(
                id,
                label.to_owned(),
                styled,
                Action::GraphScope(scope),
                true,
                cx,
            ));
        }
        header = header.child(self.graph_zoom_controls(cx));
        let mut content = content.size_full().child(header);
        // The selection's name with its tag, then the topics not drawn and
        // `Show all topics` (spec #164: the strip's header moved here).
        let chosen = diagram.boxes.iter().find(|b| b.selected);
        if chosen.is_some() || diagram.not_drawn.is_some() {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when_some(chosen, |el, chosen| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.cell(chosen.name.clone(), true, theme().text)),
                        )
                        .children(chosen.tag.map(ownership_tag))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .line_clamp(1)
                            .children(
                                diagram
                                    .not_drawn
                                    .clone()
                                    .map(|note| self.cell(note, true, theme().muted)),
                            ),
                    )
                    .when(diagram.not_drawn.is_some(), |el| {
                        el.child(self.button(
                            "graph-show-all",
                            "Show all topics",
                            Action::Link(Box::new(Action::GraphScope(views::Scope::AllTopics))),
                            true,
                            cx,
                        ))
                    }),
            );
        }
        let frame = div()
            .id("graph-frame")
            .track_scroll(&self.graph_scroll)
            .relative()
            .flex_1()
            .min_h(px(tokens::GRAPH_FRAME_MIN_HEIGHT))
            .overflow_scroll()
            .bg(rgb(theme().deep))
            .border(px(tokens::HAIRLINE))
            .border_color(rgb(theme().graph_frame_border));
        let frame = if self.state.graph.is_none() {
            frame.p(px(tokens::GRAPH_MARGIN)).child(
                self.text_block("No live graph snapshot. Select a runtime to observe this domain."),
            )
        } else if let Some(empty) = diagram.empty.clone() {
            frame
                .p(px(tokens::GRAPH_MARGIN))
                .child(self.cell(empty, false, theme().muted))
        } else {
            frame.child(self.render_diagram(diagram, cx))
        };
        content
            .child(frame)
            .when(!self.state.simulation_open(), |el| {
                el.child(self.cell(views::GRAPH_NO_SIMULATION, false, theme().muted))
            })
            .into_any_element()
    }
    /// The inside of the diagram frame as last laid out, zero before the
    /// Graph view is first drawn.
    fn graph_frame(&self) -> (f32, f32) {
        let size = self.graph_scroll.bounds().size;
        let border = 2. * tokens::HAIRLINE;
        (
            f32::from(size.width) - border,
            f32::from(size.height) - border,
        )
    }
    /// The header's right end (#169): hairline, `−`, the percentage, `+`,
    /// `Fit`, hairline, then the `i` button with the legend popover under it.
    fn graph_zoom_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let separator = || {
            div()
                .flex_shrink_0()
                .w(px(tokens::HAIRLINE))
                .h(px(tokens::TAG_HEIGHT))
                .bg(rgb(theme().line))
        };
        let zoom = self.graph_zoom.zoom;
        let text = |id: &'static str| {
            div()
                .id(id)
                .relative()
                .flex_shrink_0()
                .text_size(px(SIZE_SECONDARY))
                .text_color(rgb(theme().text))
        };
        let mut step = |id: &'static str, label: &'static str, ax: &str, action: Action| {
            self.control(
                id.into(),
                ax.to_owned(),
                text(id).px_1().child(label),
                action,
                true,
                cx,
            )
        };
        let legend = self.graph_legend.then(|| {
            let lines = views::GRAPH_LEGEND.iter().enumerate().map(|(i, line)| {
                div()
                    .when(i == 0, |el| el.font_weight(FontWeight::SEMIBOLD))
                    .child(self.cell(
                        *line,
                        false,
                        if i == 0 { theme().text } else { theme().muted },
                    ))
            });
            deferred(
                div()
                    .absolute()
                    // It takes every click, so nothing in the graph under it acts (#283).
                    .occlude()
                    .top(px(tokens::LEGEND_BUTTON_SIZE + 4.))
                    .right_0()
                    .w(px(tokens::LEGEND_WIDTH))
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .bg(rgb(theme().panel))
                    .border(px(tokens::HAIRLINE))
                    .border_color(rgb(theme().line))
                    .rounded(px(tokens::RADIUS_CONTROL))
                    .children(lines),
            )
            .with_priority(1)
        });
        let info = div()
            .id("graph-legend")
            .relative()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .size(px(tokens::LEGEND_BUTTON_SIZE))
            .border(px(tokens::HAIRLINE))
            .border_color(rgb(theme().line))
            .rounded(px(tokens::RADIUS_CONTROL))
            .text_size(px(SIZE_SECONDARY))
            .text_color(rgb(theme().text))
            .child("i");
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(separator())
            .child(step(
                "graph-zoom-out",
                "\u{2212}",
                "Zoom out",
                Action::GraphZoom(views::step_zoom(zoom, -1)),
            ))
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(tokens::ZOOM_READOUT_WIDTH))
                    .flex()
                    .justify_center()
                    .child(self.cell(views::zoom_label(zoom), false, theme().muted)),
            )
            .child(step(
                "graph-zoom-in",
                "+",
                "Zoom in",
                Action::GraphZoom(views::step_zoom(zoom, 1)),
            ))
            .child(step("graph-fit", "Fit", "Fit", Action::GraphFit))
            .child(separator())
            .child(
                div()
                    .relative()
                    .child(self.control(
                        "graph-legend".into(),
                        "Legend".to_owned(),
                        info,
                        Action::GraphLegend,
                        true,
                        cx,
                    ))
                    .children(legend),
            )
            .into_any_element()
    }
    /// The drawing inside the frame: one canvas painting every edge with
    /// its arrowhead, then the boxes over it.
    fn render_diagram(&self, diagram: views::Diagram, cx: &mut Context<Self>) -> AnyElement {
        let edges = diagram.edges.clone();
        let paint = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
                for edge in &edges {
                    let points = &edge.points;
                    let (stroke, width, opacity) = if edge.highlighted {
                        (
                            theme().amber,
                            tokens::EDGE_HIGHLIGHT_WIDTH,
                            tokens::EDGE_HIGHLIGHT_OPACITY,
                        )
                    } else if edge.dimmed {
                        (
                            theme().graph_external_border,
                            tokens::EDGE_WIDTH,
                            tokens::DIMMED_EDGE_OPACITY,
                        )
                    } else {
                        (
                            theme().graph_external_border,
                            tokens::EDGE_WIDTH,
                            tokens::EDGE_OPACITY,
                        )
                    };
                    let color = Hsla::from(rgb(stroke)).opacity(opacity);
                    let mut line = PathBuilder::stroke(px(width));
                    line.move_to(at(points[0]));
                    for pair in points.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        if a.0 != b.0 && a.1 != b.1 {
                            // A stretch across a gap leaves and enters level.
                            let middle = (a.0 + b.0) / 2.;
                            line.cubic_bezier_to(at(b), at((middle, a.1)), at((middle, b.1)));
                        } else {
                            line.line_to(at(b));
                        }
                    }
                    if let Ok(path) = line.build() {
                        window.paint_path(path, color);
                    }
                    // The arrowhead at the end, along the last segment.
                    let (tip, from) = (points[points.len() - 1], points[points.len() - 2]);
                    let from = if from.0 != tip.0 && from.1 != tip.1 {
                        ((from.0 + tip.0) / 2., tip.1)
                    } else {
                        from
                    };
                    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
                    let length = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
                    let (ux, uy) = (dx / length, dy / length);
                    let size = tokens::EDGE_ARROWHEAD;
                    let base = (tip.0 - ux * size, tip.1 - uy * size);
                    let mut head = PathBuilder::fill();
                    head.add_polygon(
                        &[
                            at(tip),
                            at((base.0 - uy * size / 2., base.1 + ux * size / 2.)),
                            at((base.0 + uy * size / 2., base.1 - ux * size / 2.)),
                        ],
                        true,
                    );
                    if let Ok(path) = head.build() {
                        window.paint_path(path, color);
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        // The drawing fills the frame at least, so a wheel anywhere in it
        // reaches this listener before the frame scrolls: Cmd-wheel zooms
        // and stops the pan, the plain wheel pans (#169).
        let offset = self.graph_scroll.offset();
        let (width, height) = views::zoom_extent(
            (diagram.width, diagram.height),
            self.graph_frame(),
            (f32::from(offset.x), f32::from(offset.y)),
        );
        let mut drawing = div()
            .id("graph-drawing")
            .relative()
            .flex_shrink_0()
            .w(px(width))
            .h(px(height))
            .min_w_full()
            .min_h_full()
            .on_scroll_wheel(cx.listener(|view, event: &ScrollWheelEvent, _, cx| {
                if !event.modifiers.platform {
                    return;
                }
                let delta = f32::from(event.delta.pixel_delta(px(16.)).y);
                let offset = view.graph_scroll.offset();
                // The drawing starts inside the frame's hairline border.
                let pointer = event.position
                    - view.graph_scroll.bounds().origin
                    - point(px(tokens::HAIRLINE), px(tokens::HAIRLINE));
                let (zoom, (x, y)) = views::wheel_zoom(
                    view.graph_zoom.zoom,
                    (f32::from(offset.x), f32::from(offset.y)),
                    (f32::from(pointer.x), f32::from(pointer.y)),
                    delta,
                );
                view.graph_zoom.zoom = zoom;
                view.graph_scroll.set_offset(point(px(x), px(y)));
                cx.notify();
                cx.stop_propagation();
            }))
            .child(paint);
        let zoom = diagram.zoom;
        let enabled = self.state.context.is_some();
        for (i, item) in diagram.boxes.into_iter().enumerate() {
            let id = ElementId::from(("graph-box", i));
            let (fill, border) = match item.kind {
                views::BoxKind::OwnedNode => (theme().panel, theme().text),
                views::BoxKind::ExternalNode => (theme().panel, theme().graph_external_border),
                views::BoxKind::Topic => (theme().ground, theme().line),
            };
            let outline =
                tokens::SELECTED_OUTLINE_OFFSET + tokens::SELECTED_OUTLINE + tokens::HAIRLINE;
            let second = div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .overflow_hidden()
                .text_size(px(tokens::TAG_FONT_SIZE * zoom))
                .text_color(rgb(theme().muted))
                .children(item.tag.map(|tag| scaled_tag(tag, zoom)))
                .when_some(item.short_type.clone(), |el, short| {
                    // Only the type truncates; the rate after it stays whole (#173).
                    // The comma goes with the type, so a type shrunk to nothing
                    // leaves no stray ", " before the rate (#174 G3).
                    el.gap(px(4. * zoom)).child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .line_clamp(1)
                            .child(format!("{short},")),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .when(item.short_type.is_some(), |el| el.flex_shrink_0())
                        .overflow_hidden()
                        .text_ellipsis()
                        .line_clamp(1)
                        .child(item.detail.clone()),
                );
            let styled = div()
                .id(id.clone())
                .absolute()
                .left(px(item.x))
                .top(px(item.y))
                .w(px(item.width))
                .h(px(item.height))
                .flex()
                .flex_col()
                .justify_between()
                .py(px(tokens::BOX_PADDING[0] * zoom))
                .px(px(tokens::BOX_PADDING[1] * zoom))
                .bg(rgb(if item.selected { theme().raised } else { fill }))
                .border(px(tokens::HAIRLINE))
                .border_color(rgb(border))
                .when(item.kind == views::BoxKind::ExternalNode, |el| {
                    el.border_dashed()
                })
                .when(item.dimmed, |el| el.opacity(tokens::DIMMED_BOX_OPACITY))
                .text_color(rgb(theme().text))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .line_clamp(1)
                        .font_family(tokens::MONO_FAMILY)
                        .text_size(px(SIZE_SECONDARY * zoom))
                        .child(item.name.clone()),
                )
                .child(second)
                .when(item.selected, |el| {
                    el.child(
                        div()
                            .absolute()
                            .top(px(-outline))
                            .left(px(-outline))
                            .right(px(-outline))
                            .bottom(px(-outline))
                            .border(px(tokens::SELECTED_OUTLINE))
                            .border_color(rgb(theme().amber)),
                    )
                });
            let action = match &item.selection {
                GraphSelection::Node(node) => Action::SelectNode(node.clone()),
                GraphSelection::Topic(name) => {
                    Action::Topic(self.state.topic(name).cloned().unwrap_or(Value::Null))
                }
                GraphSelection::None => continue,
            };
            let label = match &item.short_type {
                Some(short) => format!("{}, {short}, {}", item.name, item.detail),
                None => format!("{}, {}", item.name, item.detail),
            };
            drawing = drawing.child(self.control(id, label, styled, action, enabled, cx));
        }
        drawing.into_any_element()
    }
    fn render_runs(&self, mut content: Div, cx: &mut Context<Self>) -> AnyElement {
        content = content
            .child(self.view_heading("Runs", self.cell(views::RUNS_NOTE, false, theme().muted)));
        if self.state.older_records > 0 {
            content = content.child(self.cell(
                views::older_records(self.state.older_records),
                false,
                theme().muted,
            ));
        }
        let rows = self
            .state
            .run_rows()
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                let output = if row.current {
                    self.cell(views::RUN_OUTPUT_HERE, false, theme().text)
                } else {
                    self.button(
                        ("run", i),
                        "Open",
                        Action::Link(Box::new(Action::History(row.id.clone()))),
                        true,
                        cx,
                    )
                };
                (
                    row.current,
                    vec![
                        div()
                            .when(row.current, |el| el.font_weight(FontWeight::SEMIBOLD))
                            .child(self.cell(row.run, false, theme().text))
                            .into_any_element(),
                        self.cell(
                            row.generation.map(|g| g.to_string()).unwrap_or_default(),
                            false,
                            theme().text,
                        ),
                        self.cell(row.program, true, theme().text),
                        self.cell(row.started, false, theme().text),
                        self.cell(row.result, false, theme().text),
                        output,
                    ],
                )
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            content = content.child(self.text_block("No retained runs in this workspace yet."));
        } else {
            content = content.child(self.table(
                &[
                    "Run",
                    "Generation",
                    "Program",
                    "Started, wall",
                    "Result",
                    "Output",
                ],
                &[0.1, 0.12, 0.2, 0.14, 0.26, 0.18],
                rows,
            ));
        }
        content = content.child(self.paragraph(views::RUNS_PARAGRAPH));
        // `Open` selects an earlier run: its arguments, its original output
        // and the delete action sit under the table (#80, #90).
        if let Some(id) = self.state.historical.clone() {
            content = content.child(self.cell(id.clone(), true, theme().text));
            if let Some(run) = self.state.historical_record() {
                content = content.child(self.text_block(arguments_line(&public_arguments(run))));
            }
            content = content.child(self.button(
                "delete-record",
                DELETE_ACTION,
                Action::DeleteRecord(id.clone()),
                self.state.can_delete_record(&id),
                cx,
            ));
            if let Some((failed, error)) = &self.state.delete_failure
                && failed == &id
            {
                content = content
                    .child(self.diagnostic_block(format!("Delete run record failed: {error}")));
            }
            if let Some((selected, output)) = &self.state.historical_output
                && selected == &id
            {
                content = content.child(div().font_family(tokens::MONO_FAMILY).child(
                    self.text_block(format!(
                        "Original output, a bounded preview. The original files stay in the record.\n{output}"
                    )),
                ));
            }
        }
        content.into_any_element()
    }
    fn render_recordings(&self, content: Div, cx: &mut Context<Self>) -> AnyElement {
        // shortcut: no record, replay or reveal command exists yet, so the
        // three actions are drawn unavailable; wire them when the backend has them.
        let unavailable =
            |id: (&'static str, usize), label: &'static str, cx: &mut Context<Self>| {
                self.button(
                    id,
                    label,
                    Action::Link(Box::new(Action::View(View::Recordings))),
                    false,
                    cx,
                )
            };
        let heading = self.view_heading(
            "Recordings",
            unavailable(("record-topics", 0), "Record selected topics…", cx),
        );
        let rows = self
            .state
            .recording_rows()
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                (
                    false,
                    vec![
                        self.cell(row.name, true, theme().text),
                        self.cell(row.topics, true, theme().text),
                        self.cell(row.duration, false, theme().text),
                        self.cell(row.run, false, theme().text),
                        div()
                            .flex()
                            .gap_3()
                            .child(unavailable(("replay", i), "Replay", cx))
                            .child(unavailable(("reveal", i), "Reveal", cx))
                            .into_any_element(),
                    ],
                )
            })
            .collect::<Vec<_>>();
        let content = content.child(heading);
        let content = if rows.is_empty() {
            content.child(self.text_block("No recordings in this workspace yet."))
        } else {
            content.child(self.table(
                &["Recording", "Topics", "Duration, sim", "Run", "Actions"],
                &[0.22, 0.3, 0.14, 0.18, 0.16],
                rows,
            ))
        };
        content
            .child(self.paragraph(views::RECORDINGS_PARAGRAPH))
            .into_any_element()
    }
    /// The contextual inspector. It is built only while shown, so a collapsed
    /// inspector registers no controls and paints no accessibility nodes.
    fn render_inspector(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let mut inspector = div()
            .w(px(width))
            .flex_shrink_0()
            .p(px(tokens::INSPECTOR_PADDING_X))
            .flex()
            .flex_col()
            .gap(px(tokens::SECTION_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Inspector"))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(SIZE_SECONDARY))
                            .text_color(rgb(theme().muted))
                            .child(self.inspector_kind()),
                    )
                    .child(self.button(
                        "toggle-inspector",
                        self.layout.inspector_button_label(),
                        Action::ToggleInspector,
                        true,
                        cx,
                    )),
            );
        if self.banner_details {
            for node in self.banners() {
                inspector = inspector.child(self.diagnostic_block(node.label));
            }
        }
        inspector = self.render_failures(inspector, cx);
        // The `N not rendered` chip's list (#352).
        if self.focused_view() == View::Scene
            && self.scene_diagnostics_shown
            && let SceneView::Live(hud) = self.state.scene_view(self.selected_entity)
            && !hud.not_rendered.is_empty()
        {
            inspector = inspector
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{} not rendered", hud.not_rendered.len())),
                )
                .children(
                    hud.not_rendered
                        .into_iter()
                        .map(|line| self.diagnostic_block(line)),
                )
                .child(self.button(
                    "scene-not-rendered-hide",
                    "Hide list",
                    Action::ToggleSceneDiagnostics,
                    true,
                    cx,
                ));
        }
        if self.focused_view() == View::Scene {
            let entity_id = self.selected_entity;
            let entity = self
                .state
                .entities
                .as_ref()
                .and_then(|v| v["entities"].as_array())
                .and_then(|items| {
                    items
                        .iter()
                        .find(|e| e["id"].as_u64() == entity_id && entity_id.is_some())
                });
            if let Some(entity) = entity {
                inspector = inspector
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(entity["name"].as_str().unwrap_or("Entity").to_owned()),
                    )
                    .child(self.text_block(format!(
                        "{}, ID {}, parent {}",
                        entity["kind"].as_str().unwrap_or("entity"),
                        entity["id"],
                        entity["parent"]
                    )))
                    .child(self.text_block("World position in metres"));
                inspector = inspector.child(self.text_block(format!(
                    "X {}   Y {}   Z {}",
                    number(&entity["position"][0]),
                    number(&entity["position"][1]),
                    number(&entity["position"][2])
                )));
                inspector = inspector.child(self.text_block("World rotation as quaternion XYZW"));
                inspector = inspector.child(self.text_block(format!(
                    "X {}   Y {}\nZ {}   W {}",
                    number(&entity["rotation_xyzw"][0]),
                    number(&entity["rotation_xyzw"][1]),
                    number(&entity["rotation_xyzw"][2]),
                    number(&entity["rotation_xyzw"][3])
                )));
                inspector = inspector.child(self.button(
                    "entity-details",
                    if self.entity_details {
                        "Hide exact values"
                    } else {
                        "Exact values & pick details"
                    },
                    Action::ToggleEntityDetails,
                    true,
                    cx,
                ));
                if self.entity_details {
                    inspector = inspector.child(self.text_block(pretty(entity)));
                }
            } else {
                inspector =
                    inspector.child(self.text_block("Right-click an object to inspect it."));
            }
            if self.entity_details
                && let Some(picked) = &self.state.picked
            {
                inspector = inspector
                    .child(self.text_block(format!("Presented-frame pick: {}", pretty(picked))));
            }
        }
        // A sidebar row selects a node or topic from any view but Scene
        // (#148); the inspector draws the view model state builds (#149).
        if self.focused_view() != View::Scene {
            let selected = self.state.selected();
            let model = match &selected {
                GraphSelection::Topic(name) => self
                    .state
                    .topic(name)
                    .map(|t| self.state.topic_inspector(t)),
                GraphSelection::Node(node) => Some(self.state.node_inspector(node)),
                GraphSelection::None => None,
            };
            let node_actions = model
                .as_ref()
                .map(|model| model.node_actions.clone())
                .unwrap_or_default();
            match model {
                Some(model) => inspector = self.render_inspector_model(inspector, model, width, cx),
                None => {
                    inspector =
                        inspector.child(self.text_block("Select a node or topic to inspect it."))
                }
            }
            // Why an unattributed node may still be the launch run's (#132).
            if let GraphSelection::Node(node) = &selected
                && self.state.node_ownership(&node.fully_qualified()) == EXTERNAL_OWNERSHIP
            {
                for line in self.state.runtime_named_processes() {
                    inspector = inspector.child(self.text_block(line));
                }
            }
            inspector = self.render_lifecycle(inspector, cx);
            inspector = self.render_parameters(inspector, cx);
            if !node_actions.is_empty() {
                inspector = inspector.child(self.node_actions(&node_actions, cx));
            }
        }
        inspector.into_any_element()
    }
    /// `Set a parameter…` and `Call a service…` after a node's Parameters
    /// (#173). Set a parameter… edits the current (or first) listed
    /// parameter in the value field, or lists them first. The workbench
    /// has no general service call yet, so Call a service… is disabled and
    /// says why, as it does in topic mode (#174).
    fn node_actions(
        &self,
        actions: &[(&'static str, Option<&'static str>)],
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = &self.state.parameters.rows;
        let edit = self
            .current_parameter
            .clone()
            .filter(|name| rows.iter().any(|row| &row.name == name))
            .or_else(|| rows.first().map(|row| row.name.clone()));
        let pending = self.state.parameters.state.pending().is_some();
        actions.iter().fold(
            div().flex().flex_wrap().gap_2(),
            |row, &(label, unavailable)| match unavailable {
                None => row.child(
                    self.button(
                        "node-set-a-parameter",
                        label,
                        edit.clone()
                            .map_or(Action::Send(Command::ListParameters), Action::ParameterRow),
                        !pending,
                        cx,
                    ),
                ),
                Some(reason) => {
                    row.child(self.unavailable("node-call-a-service", label, reason, cx))
                }
            },
        )
    }
    /// Each failure case at the top of the inspector (#158): the owner line,
    /// the title, the evidence lines under their source word, the owner's
    /// own text verbatim and the actions as underlined links.
    fn render_failures(&self, mut inspector: Div, cx: &mut Context<Self>) -> Div {
        for (i, case) in self.state.failures().into_iter().enumerate() {
            let mut block = div()
                .flex()
                .flex_col()
                .gap_1()
                .child(self.sized_text_block(case.owner, SIZE_SECONDARY))
                .child(
                    div()
                        .text_size(px(tokens::SIZE_DIALOG_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme().coral))
                        .child(case.title),
                );
            for (source, text) in case.evidence {
                block = block.child(
                    div()
                        .flex()
                        .gap_3()
                        .text_size(px(SIZE_SECONDARY))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(rgb(theme().muted))
                                .child(source),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .font_family(tokens::MONO_FAMILY)
                                .text_color(rgb(theme().text_secondary))
                                .child(text),
                        ),
                );
            }
            if let Some((heading, lines)) = case.verbatim {
                block = block
                    .child(self.sized_text_block(heading, SIZE_SECONDARY))
                    .child(
                        div()
                            .p_2()
                            .bg(rgb(theme().deep))
                            .font_family(tokens::MONO_FAMILY)
                            .text_size(px(SIZE_SECONDARY))
                            .text_color(rgb(theme().text))
                            .children(lines.into_iter().map(|line| div().child(line))),
                    );
            }
            let mut links = div().flex().flex_wrap().gap_3();
            for (j, action) in case.actions.into_iter().enumerate() {
                let label = action.label();
                let action = match action {
                    FailureAction::OpenInEditor => Action::Send(Command::Editor),
                    FailureAction::InspectNode(node) => Action::SelectNode(node),
                    FailureAction::OpenAt { path, line } => {
                        Action::Send(Command::EditAt { path, line })
                    }
                    FailureAction::RetryOpen(path) => {
                        Action::Send(Command::Simulation(path.into()))
                    }
                    FailureAction::SimulationOutput => Action::OutputTab(OutputTab::Simulation),
                };
                links = links.child(self.button(
                    SharedString::from(format!("failure-{i}-{j}")),
                    label,
                    Action::Link(Box::new(action)),
                    true,
                    cx,
                ));
            }
            inspector = inspector
                .child(block.child(links))
                .child(div().w_full().h(px(tokens::HAIRLINE)).bg(rgb(theme().line)));
        }
        inspector
    }
    /// The subject kind at the right of the inspector heading (#149).
    fn inspector_kind(&self) -> &'static str {
        match self.focused_view() {
            View::Scene if self.selected_entity.is_some() => "entity",
            View::Scene => "",
            _ => match self.state.selected() {
                GraphSelection::Topic(_) => "topic",
                GraphSelection::Node(_) => "node",
                GraphSelection::None => "",
            },
        }
    }
    /// The inspector view model (#149): subject, type, one status phrase,
    /// the command preview, the sections between hairlines and the footer.
    fn render_inspector_model(
        &self,
        mut inspector: Div,
        model: Inspector,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let hairline = || div().w_full().h(px(tokens::HAIRLINE)).bg(rgb(theme().line));
        // A node's name has its ownership tag beside it (#166).
        inspector = inspector.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .font_family(tokens::MONO_FAMILY)
                        .text_size(px(tokens::SIZE_INSPECTOR_SUBJECT))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme().text))
                        .child(model.name.clone()),
                )
                .children(model.tag.map(ownership_tag)),
        );
        if let Some(type_name) = &model.type_name {
            inspector = inspector.child(
                div()
                    .font_family(tokens::MONO_FAMILY)
                    .child(self.sized_text_block(type_name.clone(), SIZE_SECONDARY)),
            );
        }
        inspector = inspector.child(self.sized_status_block(
            StatusNode {
                id: "inspector-status",
                label: model.status.clone(),
                tone: model.tone,
            },
            SIZE_SECONDARY,
        ));
        // The Image preview (#227): the picture fits the Inspector's width
        // with its aspect ratio kept, its size, encoding and rate below it.
        if let Some(caption) = &model.picture {
            let frame = self
                .state
                .preview_image
                .as_ref()
                .filter(|p| p.topic == model.name && p.width > 0);
            if let (Some(picture), Some(frame)) = (self.picture.clone(), frame) {
                // An explicit height: `w_full` alone keeps the frame's own
                // height, which leaves empty bands around the picture.
                let fit = width - 2. * tokens::INSPECTOR_PADDING_X;
                // The picture reads as its description (#230).
                let mut shown = div().relative().child(
                    img(picture)
                        .w(px(fit))
                        .h(px(fit * frame.height as f32 / frame.width as f32)),
                );
                if let Some(description) = &model.picture_description {
                    shown = shown.child(
                        self.static_text_node("inspector-picture".into(), description.clone()),
                    );
                }
                inspector = inspector.child(shown);
            }
            if let Some(line) = &model.not_previewed {
                inspector = inspector.child(self.sized_text_block(line.clone(), SIZE_SECONDARY));
            }
            inspector = inspector.child(self.sized_text_block(caption.clone(), SIZE_SECONDARY));
        }
        if let Some(command) = &model.command {
            inspector = inspector.child(div().font_family(tokens::MONO_FAMILY).child(
                self.sized_text_block(join_arguments(command), tokens::SIZE_COMMAND_PREVIEW),
            ));
        }
        for section in &model.sections {
            // Message keys and parameter names are identifiers.
            let mono_keys = matches!(section.heading, "Latest message" | "Owned node parameters");
            let mut block = div().flex().flex_col().gap_1().child(
                div()
                    .flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(section.heading),
                    )
                    .children(
                        section
                            .aside
                            .clone()
                            .map(|aside| self.sized_text_block(aside, SIZE_SECONDARY)),
                    ),
            );
            for (key, value) in &section.rows {
                block = block.child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .text_size(px(SIZE_SECONDARY))
                        .child(
                            div()
                                // shortcut: the key column, separator and filter widths have no
                                // token in 04-tokens.json; name them when the design package does.
                                .w(px(110.))
                                .flex_shrink_0()
                                // A nowrap line is cut, not ellipsized; a one-line
                                // clamp ends a long name with `…` (#175 G8).
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(1)
                                .text_color(rgb(theme().muted))
                                .when(mono_keys, |el| el.font_family(tokens::MONO_FAMILY))
                                .child(key.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .child(self.sized_text_block(value.clone(), SIZE_SECONDARY)),
                        ),
                );
            }
            if section.heading == "Owned node parameters"
                && let Some(node) = &model.owned_node
            {
                // Set a parameter… opens the owned node's parameter section;
                // the workbench has no service call yet.
                block = block.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(self.button(
                            "set-a-parameter",
                            crate::state::SET_A_PARAMETER,
                            Action::SelectNode(node.clone()),
                            true,
                            cx,
                        ))
                        .child(self.unavailable(
                            "call-a-service",
                            crate::state::CALL_A_SERVICE,
                            crate::state::CALL_A_SERVICE_UNAVAILABLE,
                            cx,
                        )),
                );
            }
            inspector = inspector.child(hairline()).child(block);
        }
        if let Some(note) = model.external_note {
            inspector = inspector.child(hairline()).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("About external nodes"),
                    )
                    .child(self.sized_text_block(note, SIZE_SECONDARY)),
            );
        }
        if model.kind == "topic" {
            let sample = self
                .state
                .sample
                .as_ref()
                .filter(|sample| sample["topic"].as_str() == Some(model.name.as_str()));
            // Pin and Plot a field have no backing operation yet.
            let link = |label: &'static str| {
                div()
                    .underline()
                    .child(self.sized_text_block(label, SIZE_SECONDARY))
            };
            inspector = inspector.child(hairline()).child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(link("Pin"))
                    .child(link("Plot a field"))
                    .child(self.button(
                        "raw-message",
                        "Raw message",
                        Action::Link(Box::new(Action::ToggleRawMessage)),
                        sample.is_some(),
                        cx,
                    )),
            );
            if self.raw_message
                && let Some(sample) = sample
            {
                inspector = inspector
                    .child(self.mono_block(pretty(&sample["value"])))
                    .child(self.text_block(WorkbenchState::preview_delivery(sample)));
            }
        }
        inspector
    }
    /// The lifecycle section of the selected node (#81). The status region,
    /// the three fields, the endpoint, and one action per offered transition
    /// next to the ownership words. State and results are words: no badge,
    /// pill, dot or stripe. Lifecycle state is shown apart from process
    /// status and neither is derived from the other.
    fn render_lifecycle(&self, mut inspector: Div, cx: &mut Context<Self>) -> Div {
        let lifecycle = self.state.lifecycle.clone();
        let [_, _, _, status] = self.state.status_nodes();
        let pending = lifecycle.pending().is_some();
        if lifecycle.node.is_none() {
            return inspector.child(self.status_block(status));
        }
        inspector = inspector
            .child(
                div()
                    .mt_3()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Lifecycle"),
            )
            .child(self.status_block(status));
        if lifecycle.managed == Some(true) {
            let current = lifecycle
                .current
                .as_ref()
                .map_or("unknown", |current| current.label.as_str());
            inspector = inspector.child(self.text_block(format!("Current state: {current}")));
            if let Some(requested) = &lifecycle.requested {
                inspector = inspector.child(self.text_block(format!(
                    "Requested: {}, goal {}",
                    requested.display(),
                    requested.goal.label
                )));
            }
            if let Some(observed) = &lifecycle.observed {
                inspector =
                    inspector.child(self.text_block(format!("Observed: {}", observed.display())));
            }
        }
        if let Some(endpoint) = &lifecycle.endpoint {
            inspector =
                inspector.child(self.text_block(format!("Answered by {}", endpoint.display())));
        }
        // The ownership words stay next to the actions: a transition is an
        // explicit operation and never process authority.
        inspector = inspector.child(self.text_block(
            "External or unknown ownership. A transition is an explicit operation and grants no process authority.",
        ));
        let mut actions = div().flex().flex_wrap().gap_2().child(self.button(
            "refresh-lifecycle",
            "Refresh lifecycle",
            Action::Send(Command::RefreshLifecycle),
            !pending,
            cx,
        ));
        for (i, transition) in lifecycle.transitions.iter().enumerate() {
            actions = actions.child(self.button(
                ("transition", i),
                format!("{}, goal {}", transition.label, transition.goal.label),
                Action::Send(Command::RequestTransition { id: transition.id }),
                lifecycle.managed == Some(true) && !pending,
                cx,
            ));
        }
        inspector.child(actions)
    }
    /// The parameter list of the selected node (#79). The status region, the
    /// endpoint, the actions, the value field and one row per parameter. State
    /// and results are words: no badge, pill, dot or stripe.
    fn render_parameters(&self, mut inspector: Div, cx: &mut Context<Self>) -> Div {
        let parameters = self.state.parameters.clone();
        let [_, _, status, _] = self.state.status_nodes();
        let pending = parameters.state.pending().is_some();
        if parameters.node.is_none() {
            return inspector.child(self.status_block(status));
        }
        inspector = inspector
            .child(
                div()
                    .mt_3()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Parameters"),
            )
            .child(self.status_block(status));
        if let Some(endpoint) = &parameters.endpoint {
            inspector =
                inspector.child(self.text_block(format!("Answered by {}", endpoint.display())));
        }
        let listed = !parameters.rows.is_empty();
        inspector = inspector.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(self.button(
                    "list-parameters",
                    "List parameters",
                    Action::Send(Command::ListParameters),
                    !pending,
                    cx,
                ))
                .child(self.button(
                    "get-all-parameters",
                    "Get all",
                    Action::Send(Command::GetParameters { names: vec![] }),
                    listed && !pending,
                    cx,
                )),
        );
        // The value field edits the parameter whose row was selected last.
        let current = self
            .current_parameter
            .clone()
            .filter(|name| parameters.rows.iter().any(|row| &row.name == name));
        let editing = match &current {
            Some(name) => format!("Value for {name}"),
            None => "Select a parameter row to edit its value".into(),
        };
        inspector = inspector
            .child(self.text_block(editing))
            .child(self.value_field_element(
                Field::ParameterValue,
                current.is_some(),
                format!("Parameter value: {}", self.value_field.content),
                cx,
            ))
            .children(self.field_error_block(Field::ParameterValue));
        let can_act = current.is_some() && !pending;
        let name = current.clone().unwrap_or_default();
        inspector = inspector.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(self.button(
                    "get-parameter",
                    "Get",
                    Action::Send(Command::GetParameters { names: vec![name] }),
                    can_act,
                    cx,
                ))
                .child(self.button("set-parameter", "Set", Action::SetCurrent, can_act, cx))
                .child(self.button(
                    "mark-parameter",
                    "Mark for atomic set",
                    Action::MarkCurrent,
                    current.is_some(),
                    cx,
                ))
                .child(self.button(
                    "set-marked",
                    "Set marked atomically",
                    Action::SetMarked,
                    !self.marked.is_empty() && !pending,
                    cx,
                ))
                .child(self.button(
                    "clear-marks",
                    "Clear marks",
                    Action::ClearMarks,
                    !self.marked.is_empty(),
                    cx,
                )),
        );
        for (i, row) in parameters.rows.iter().enumerate() {
            inspector = inspector.child(self.button(
                ("parameter", i),
                format!("{}, {}", row.name, row.type_name),
                Action::ParameterRow(row.name.clone()),
                true,
                cx,
            ));
            let mut line = match &row.value {
                Some(value) => format!(
                    "{}, {}, read at {}",
                    value.text,
                    row.result.display(),
                    value.read_at
                ),
                None => row.result.display(),
            };
            if current.as_deref() == Some(row.name.as_str()) {
                line.push_str(", selected");
            }
            inspector = inspector.child(self.text_block(line));
            if let Some(text) = self.marked.get(&row.name) {
                inspector = inspector.child(self.text_block(format!("marked: {text}")));
            }
        }
        inspector
    }
    /// Send the value field text as a single set for the selected parameter.
    fn set_current_parameter(&mut self) {
        if let Some(name) = self.current_parameter.clone() {
            self.controller.send(Command::SetParameter {
                name,
                text: self.value_field.content.clone(),
            });
        }
    }
    /// One keystroke in a text field. Returns true when the field took it.
    /// The macOS text conventions are handled here; printable text arrives
    /// through the input handler. Cmd-O, Cmd-B, Cmd-R and Cmd-. are taken and
    /// dropped, so no robot command runs while a field is focused. Return
    /// sets the selected parameter from the value field and does nothing in
    /// the arguments field.
    fn value_field_key(
        &mut self,
        which: Field,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let before = self.field(which).content.clone();
        let field = self.field_mut(which);
        let end = field.content.len();
        match (modifiers.platform, modifiers.shift, keystroke.key.as_str()) {
            (false, false, "backspace") => {
                if field.selected_range.is_empty() {
                    let to = field.previous_boundary(field.cursor_offset());
                    field.select_to(to);
                }
                field.replace(None, "");
            }
            (false, false, "delete") => {
                if field.selected_range.is_empty() {
                    let to = field.next_boundary(field.cursor_offset());
                    field.select_to(to);
                }
                field.replace(None, "");
            }
            (false, false, "left") => {
                let to = if field.selected_range.is_empty() {
                    field.previous_boundary(field.cursor_offset())
                } else {
                    field.selected_range.start
                };
                field.move_to(to);
            }
            (false, true, "left") => {
                let to = field.previous_boundary(field.cursor_offset());
                field.select_to(to);
            }
            (false, false, "right") => {
                let to = if field.selected_range.is_empty() {
                    field.next_boundary(field.cursor_offset())
                } else {
                    field.selected_range.end
                };
                field.move_to(to);
            }
            (false, true, "right") => {
                let to = field.next_boundary(field.cursor_offset());
                field.select_to(to);
            }
            (false, _, "home") | (true, false, "left") => field.move_to(0),
            (false, _, "end") | (true, false, "right") => field.move_to(end),
            (false, false, "enter") => {
                if which == Field::ParameterValue {
                    self.set_current_parameter()
                }
            }
            (true, false, "a") => {
                field.move_to(0);
                field.select_to(end);
            }
            (true, false, "c") => {
                if !field.selected_range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        field.content[field.selected_range.clone()].to_owned(),
                    ));
                }
            }
            (true, false, "x") => {
                if !field.selected_range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        field.content[field.selected_range.clone()].to_owned(),
                    ));
                    field.replace(None, "");
                }
            }
            (true, false, "v") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    field.replace(None, &text.replace('\n', " "));
                }
            }
            (true, _, "o" | "b" | "r" | ".") if !modifiers.alt => {}
            _ => return false,
        }
        if self.field(which).content != before {
            self.field_changed(which);
        }
        true
    }
    /// One single-line text field, built on the GPUI input handler and
    /// nothing else (#79, #89). Its accessibility node is a text field with
    /// the field's id and the given label.
    fn value_field_element(
        &self,
        which: Field,
        enabled: bool,
        label: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.field(which).focus.clone();
        let id = which.id();
        {
            let mut registry = self.ax_registry.borrow_mut();
            registry.insert(
                id.into(),
                (Action::FocusField(which), focus.clone(), enabled),
            );
        }
        let nodes = self.ax_nodes.clone();
        let value = self.field(which).content.clone();
        let outline = if self.shown_field_error(which).is_some() {
            theme().coral
        } else {
            theme().line
        };
        div()
            .id(id)
            .key_context("ValueField")
            .relative()
            .w_full()
            .px_3()
            .py_2()
            // The Filter sits in the 34 px tab strip.
            .when(which == Field::LogFilter, |el| {
                el.py(px(2.)).text_size(px(SIZE_SECONDARY))
            })
            .rounded(px(tokens::RADIUS_CONTROL))
            .border_1()
            .border_color(rgb(outline))
            .bg(rgb(theme().ground))
            .text_size(px(SIZE_BODY))
            .text_color(rgb(if enabled { theme().text } else { theme().muted }))
            .when(enabled, |el| {
                el.track_focus(&focus)
                    .cursor(CursorStyle::IBeam)
                    .focus(|s| s.border_color(rgb(theme().text)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                            let field = view.field_mut(which);
                            field.focus.clone().focus(window);
                            let index = field.index_for_point(event.position);
                            if event.modifiers.shift {
                                field.select_to(index);
                            } else {
                                field.move_to(index);
                            }
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                        if view.value_field_key(which, event, cx) {
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
            })
            .child(ValueFieldElement {
                view: cx.entity(),
                field: which,
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let bounds = bounds.intersect(&window.content_mask().bounds);
                        if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                            nodes.borrow_mut().push(AxNode {
                                id: id.into(),
                                label,
                                value,
                                role: AxRole::TextField,
                                enabled,
                                bounds,
                                focused: false,
                                selected: false,
                            });
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .into_any_element()
    }
}

/// The content and selection of the value field (#79). Offsets are UTF-8
/// byte offsets at character boundaries; the platform speaks UTF-16 and the
/// handler converts.
struct ValueField {
    focus: FocusHandle,
    content: String,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
}
impl ValueField {
    fn new(cx: &mut Context<Workbench>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            content: String::new(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
        }
    }
    fn set_content(&mut self, text: String) {
        let end = text.len();
        self.content = text;
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
    }
    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }
    fn move_to(&mut self, offset: usize) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
    }
    fn select_to(&mut self, offset: usize) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
    }
    fn previous_boundary(&self, offset: usize) -> usize {
        self.content[..offset]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }
    fn next_boundary(&self, offset: usize) -> usize {
        self.content[offset..]
            .chars()
            .next()
            .map_or(self.content.len(), |c| offset + c.len_utf8())
    }
    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }
    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }
    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }
    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }
    /// Replace the given range, the marked range or the selection with text
    /// and put the cursor after it.
    fn replace(&mut self, range: Option<Range<usize>>, text: &str) {
        let range = range
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        self.content.replace_range(range.clone(), text);
        let cursor = range.start + text.len();
        self.selected_range = cursor..cursor;
        self.selection_reversed = false;
        self.marked_range = None;
    }
    fn index_for_point(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if self.content.is_empty() || line.text != self.content.as_str() {
            return 0;
        }
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }
}

impl EntityInputHandler for Workbench {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let field = self.field(self.focused_field(window));
        let range = field.range_from_utf16(&range_utf16);
        actual_range.replace(field.range_to_utf16(&range));
        field.content.get(range).map(str::to_owned)
    }
    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let field = self.field(self.focused_field(window));
        Some(UTF16Selection {
            range: field.range_to_utf16(&field.selected_range),
            reversed: field.selection_reversed,
        })
    }
    fn marked_text_range(
        &self,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let field = self.field(self.focused_field(window));
        field
            .marked_range
            .as_ref()
            .map(|range| field.range_to_utf16(range))
    }
    fn unmark_text(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        let which = self.focused_field(window);
        self.field_mut(which).marked_range = None;
    }
    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let which = self.focused_field(window);
        let field = self.field_mut(which);
        let range = range_utf16
            .as_ref()
            .map(|range| field.range_from_utf16(range));
        // One line only: a newline never enters the value.
        field.replace(range, &new_text.replace(['\n', '\r'], " "));
        self.field_changed(which);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let which = self.focused_field(window);
        let field = self.field_mut(which);
        let range = range_utf16
            .as_ref()
            .map(|range| field.range_from_utf16(range))
            .or_else(|| field.marked_range.clone())
            .unwrap_or_else(|| field.selected_range.clone());
        field.content.replace_range(range.clone(), new_text);
        field.marked_range =
            (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        field.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|selected| field.range_from_utf16(selected))
            .map(|selected| selected.start + range.start..selected.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        field.selection_reversed = false;
        self.field_changed(which);
        cx.notify();
    }
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let field = self.field(self.focused_field(window));
        let line = field.last_layout.as_ref()?;
        let range = field.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(bounds.left() + line.x_for_index(range.start), bounds.top()),
            point(bounds.left() + line.x_for_index(range.end), bounds.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let field = self.field(self.focused_field(window));
        let local = field.last_bounds?.localize(&point)?;
        let line = field.last_layout.as_ref()?;
        if line.text != field.content.as_str() {
            return None;
        }
        let utf8_index = line.index_for_x(point.x - local.x)?;
        Some(field.offset_to_utf16(utf8_index))
    }
}

/// The painted text of one text field. It registers the workbench as the
/// input handler for the field's focus, so platform text input edits the
/// field content.
struct ValueFieldElement {
    view: Entity<Workbench>,
    field: Field,
}
struct ValueFieldPaint {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    /// Where the line starts, left of the field when it follows the cursor.
    text_bounds: Bounds<Pixels>,
}
impl IntoElement for ValueFieldElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}
impl Element for ValueFieldElement {
    type RequestLayoutState = ();
    type PrepaintState = ValueFieldPaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let field = self.view.read(cx).field(self.field);
        let content = field.content.clone();
        let selected_range = field.selected_range.clone();
        let cursor = field.cursor_offset();
        let marked_range = field.marked_range.clone();
        let style = window.text_style();
        let (display_text, text_color): (SharedString, Hsla) = if content.is_empty() {
            (placeholder(self.field).into(), rgb(theme().muted).into())
        } else {
            (content.into(), style.color)
        };
        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match marked_range {
            Some(marked) if marked.end <= display_text.len() => vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            _ => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);
        // A line wider than the field moves left so the cursor stays in view;
        // paint clips it to the field (#313).
        // shortcut: the offset follows the cursor each frame, so the line shifts while the cursor moves inside a long line; keep a scroll offset per field when a steady view is wanted.
        let scroll = (line.x_for_index(cursor) + px(2.) - bounds.size.width).max(px(0.));
        let bounds = Bounds::new(
            point(bounds.left() - scroll, bounds.top()),
            size(bounds.size.width + scroll, bounds.size.height),
        );
        let height = bounds.bottom() - bounds.top();
        let (selection, cursor) = if selected_range.is_empty() {
            let x = bounds.left() + line.x_for_index(cursor);
            (
                None,
                Some(fill(
                    Bounds::new(point(x, bounds.top()), size(px(2.), height)),
                    rgb(theme().text),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    rgb(theme().line),
                )),
                None,
            )
        };
        ValueFieldPaint {
            line: Some(line),
            cursor,
            selection,
            text_bounds: bounds,
        }
    }
    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.view.read(cx).field(self.field).focus.clone();
        let text_bounds = prepaint.text_bounds;
        window.handle_input(
            &focus,
            ElementInputHandler::new(text_bounds, self.view.clone()),
            cx,
        );
        let Some(line) = prepaint.line.take() else {
            return;
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            if let Err(error) = line.paint(text_bounds.origin, window.line_height(), window, cx) {
                eprintln!("value field paint: {error}");
            }
            if focus.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
        let which = self.field;
        // Clicks and the input method map points through the moved line.
        self.view.update(cx, |view, _| {
            let field = view.field_mut(which);
            field.last_layout = Some(line);
            field.last_bounds = Some(text_bounds);
        });
    }
}
impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A control that a view change took away keeps the focus, and no
        // key reaches the window's listeners; the window takes it back (#350).
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window);
        }
        self.launch_dialogs(window, cx);
        // GPUI retains images in its atlas independently of Arc ownership.
        // Release the previous frame explicitly before importing its replacement.
        let frame = if self.scene_shown() {
            self.state.frame.as_ref()
        } else {
            None
        };
        let key = frame.map(|frame| {
            (
                format!("{:?}", self.state.scene_identity),
                frame.descriptor.size_generation,
                frame.descriptor.sequence,
            )
        });
        if key != self.image_key {
            if let Some(old) = self.image.take()
                && let Err(error) = window.drop_image(old)
            {
                self.state.diagnostic = Some(format!("Viewport image cleanup failed: {error}"));
            }
            self.image = frame
                .and_then(|frame| {
                    image::RgbaImage::from_raw(
                        frame.descriptor.width,
                        frame.descriptor.height,
                        frame.pixels.clone(),
                    )
                })
                .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])));
            self.image_key = key;
        }
        // The same for the Inspector's picture, one texture per frame.
        let key = self
            .state
            .preview_image
            .as_ref()
            .map(|p| (p.topic.clone(), p.sequence));
        if key != self.picture_key {
            if let Some(old) = self.picture.take()
                && let Err(error) = window.drop_image(old)
            {
                self.state.diagnostic = Some(format!("Image preview cleanup failed: {error}"));
            }
            self.picture = self
                .state
                .preview_image
                .as_ref()
                .and_then(|p| image::RgbaImage::from_raw(p.width, p.height, p.pixels.clone()))
                .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])));
            self.picture_key = key;
        }
        if self.accessibility.is_none() {
            match Accessibility::new(window) {
                Ok(bridge) => self.accessibility = Some(bridge),
                Err(error) => {
                    self.state.diagnostic =
                        Some(format!("Native accessibility unavailable: {error}"))
                }
            }
        }
        let mut painted = std::mem::take(&mut *self.ax_nodes.borrow_mut());
        {
            let registry = self.ax_registry.borrow();
            for node in &mut painted {
                if let Some((_, focus, _)) = registry.get(&node.id) {
                    node.focused = focus.is_focused(window);
                }
            }
        }
        // While a modal is open only its nodes reach AppKit, so VoiceOver
        // cannot move behind it (#145). The registry keeps every control, so
        // the opener's focus handle survives until the modal closes.
        let reachable: Vec<_> = if self.modal.open_modal().is_some() {
            painted
                .iter()
                .filter(|n| in_modal(&n.id))
                .cloned()
                .collect()
        } else {
            painted.clone()
        };
        let actions = if let Some(bridge) = &mut self.accessibility {
            if let Err(error) = bridge.update(window, reachable) {
                self.state.diagnostic =
                    Some(format!("Native accessibility update failed: {error}"));
            }
            bridge.take_actions()
        } else {
            Vec::new()
        };
        for action in actions {
            let id = match &action {
                AxAction::Press(id) | AxAction::Focus(id) => id,
            };
            let target = self.ax_registry.borrow().get(id).cloned();
            if let Some((target, focus, true)) = target {
                match action {
                    AxAction::Press(_) => {
                        focus.focus(window);
                        self.invoke(target, window, cx)
                    }
                    AxAction::Focus(_) => focus.focus(window),
                }
            }
        }
        self.ax_registry
            .borrow_mut()
            .retain(|id, _| painted.iter().any(|n| &n.id == id));
        self.ax_text_sequence.set(0);
        let sizes = region_sizes(
            f32::from(window.viewport_size().width),
            f32::from(window.viewport_size().height),
            Thresholds::DEFAULT,
            self.layout,
        );
        // The strip and its tabs clip at the pane's edge, so a narrow split
        // pane keeps them and the banner out of the second pane (#349).
        let mut tabs = div()
            .h(px(sizes.view_strip))
            .flex_shrink_0()
            .flex()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(rgb(theme().line));
        let mut view_tabs = div()
            .h_full()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden();
        for view in View::ALL {
            view_tabs = view_tabs.child(self.button(
                ("tab", view as usize),
                view.label(),
                Action::View(view),
                true,
                cx,
            ));
        }
        tabs = tabs.child(view_tabs);
        // A collapsed inspector has no header, so its Show button sits at the
        // end of the last tab row. The inspector header holds the Hide button.
        let mut show_inspector = self.layout.inspector_collapsed.then(|| {
            div().ml_auto().pr(px(PANEL_PADDING_X)).child(self.button(
                "toggle-inspector",
                self.layout.inspector_button_label(),
                Action::ToggleInspector,
                true,
                cx,
            ))
        });
        // The fault banner (#353) takes the free end of the first pane's
        // view strip, one line at a fixed height, so nothing moves when it
        // shows. The first diagnostic shows; Details shows them all. A split
        // pane is too narrow for it, so there it takes a row of its own.
        let banners = self.banners();
        let mut banner_row = None;
        if let Some(node) = banners.first() {
            let line = banner_line(&node.label);
            let banner = div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .px(px(PANEL_PADDING_X))
                .child(
                    // A one-line clamp measures again at the final
                    // width, so a cut line ends with the ellipsis (#162).
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .line_clamp(1)
                        .text_color(rgb(theme().amber))
                        .child(line)
                        .child(self.static_text_node(node.id.to_owned(), node.label.clone())),
                )
                .child(self.button(
                    "banner-details",
                    if self.banner_details {
                        "Hide details"
                    } else {
                        "Details"
                    },
                    Action::BannerDetails,
                    true,
                    cx,
                ))
                .children(journal_path(&node.label).map(|path| {
                    self.button(
                        "banner-journal",
                        "Open journal",
                        Action::Send(Command::EditAt {
                            path: path.to_owned(),
                            line: 1,
                        }),
                        true,
                        cx,
                    )
                }));
            if self.layout.split.is_none() {
                tabs = tabs.child(banner);
            } else {
                banner_row = Some(
                    div()
                        .h(px(sizes.view_strip))
                        .flex_none()
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .border_b_1()
                        .border_color(rgb(theme().line))
                        .child(banner),
                );
            }
        }
        let split = self.layout.split;
        if split.is_none() {
            tabs = tabs.children(show_inspector.take());
        }
        let main = self.render_main(self.state.view, sizes.panes.0, window, cx);
        // The second pane of the split view (#351): its own view strip with a
        // close button, then its view.
        let second = split.map(|split| {
            let mut strip = div()
                .h(px(sizes.view_strip))
                .flex_shrink_0()
                .flex()
                .items_center()
                .border_b_1()
                .border_color(rgb(theme().line));
            // The tabs clip first, so the close button stays whole (#350).
            let mut tabs = div()
                .h_full()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .overflow_hidden();
            for view in View::ALL {
                tabs = tabs.child(self.button(
                    ("split-tab", view as usize),
                    view.label(),
                    Action::SplitView(view),
                    true,
                    cx,
                ));
            }
            strip = strip
                .child(tabs)
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(PANEL_PADDING_X))
                        .child(self.close_split(cx)),
                )
                .children(show_inspector.take());
            // Until a swap reaches the published state, the first pane shows
            // this view; one view is built in one pane only.
            let body = (split != self.state.view)
                .then(|| self.render_main(split, sizes.panes.1, window, cx));
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(rgb(theme().line))
                .capture_any_mouse_down(cx.listener(|view, _, _, _| view.split_focused = true))
                .child(strip)
                .child(
                    div()
                        .id("split-scroll")
                        .relative()
                        .overflow_y_scroll()
                        .flex_1()
                        .children(body),
                )
        });
        let feedback_probe = self.controller.presentation_probe();
        let feedback_request = self.view_feedback_request;
        let painted_view = self.state.view;
        // A non-drawing canvas after the main content marks application paint
        // submission, not GPU completion or the native world's operation result.
        let feedback_paint = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let visible = bounds.intersect(&window.content_mask().bounds);
                if visible.size.width > px(0.)
                    && visible.size.height > px(0.)
                    && let Some(request) = feedback_request
                {
                    feedback_probe.view_painted(request, painted_view);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let sidebar =
            (!self.layout.sidebar_collapsed).then(|| self.render_sidebar(sizes.sidebar, cx));
        // A collapsed inspector is not built, so it paints nothing and leaves
        // the accessibility tree and the Tab order without new bookkeeping.
        let inspector =
            (!self.layout.inspector_collapsed).then(|| self.render_inspector(sizes.inspector, cx));
        let output_collapsed = self.layout.run_output_collapsed;
        // The body of the selected tab. A collapsed region keeps the header
        // with the tab row and drops the body (#100).
        let output_body = match self.output_tab {
            OutputTab::Terminal => self.terminal_body(cx),
            // The bulk bridge status (#215) heads the Simulation tab (#353),
            // one muted line per mapping.
            OutputTab::Simulation => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.state.bridge_bulk_lines().into_iter().enumerate().map(
                    |(index, label)| {
                        div()
                            .relative()
                            .px(px(tokens::LOG_ROW_PADDING[1]))
                            .py_1()
                            .text_size(px(SIZE_SECONDARY))
                            .text_color(rgb(theme().muted))
                            .child(label.clone())
                            .child(self.static_text_node(format!("bridge-bulk-{index}"), label))
                    },
                ))
                .child(self.journal_body(OutputTab::Simulation, cx))
                .into_any_element(),
            tab => self.journal_body(tab, cx),
        };
        let mut output_tabs = div().h_full().flex().items_center().child(
            div()
                .pr(px(PANEL_PADDING_X))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Run output"),
        );
        for tab in OutputTab::ALL {
            output_tabs = output_tabs.child(self.button(
                tab.id(),
                tab.label(),
                Action::OutputTab(tab),
                true,
                cx,
            ));
        }
        // The modal is the last child, so it paints over every region.
        let modal = self.modal.open_modal().map(|modal| match modal {
            Modal::Capabilities => self.render_capabilities_modal(window.viewport_size(), cx),
            Modal::Reset => self.render_reset_modal(window.viewport_size(), cx),
            Modal::LaunchArguments => self.render_launch_modal(window.viewport_size(), cx),
            Modal::Shortcuts => self.render_shortcuts_modal(window.viewport_size(), cx),
        });
        if self.modal_focus_pending && modal.is_some() {
            // The search field of Keyboard shortcuts takes focus (#355).
            let first = match self.modal.open_modal() {
                Some(Modal::Shortcuts) => Field::ShortcutSearch.id(),
                _ => MODAL_CLOSE,
            };
            let close = self
                .ax_registry
                .borrow()
                .get(first)
                .map(|(_, focus, _)| focus.clone());
            if let Some(close) = close {
                close.focus(window);
                self.modal_focus_pending = false;
            }
        }
        div()
            .on_action(cx.listener(|view, _: &CloseWindow, window, cx| {
                if view.request_close(window, cx) {
                    window.remove_window();
                }
            }))
            .track_focus(&self.focus)
            .key_context("Workbench")
            // A splitter drag follows the pointer over every region (#351).
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, window, cx| {
                let Some(splitter) = view.splitter else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    // The button came up outside the window.
                    view.splitter = None;
                    view.save_layout(cx);
                    return;
                }
                let window_size = window.viewport_size();
                view.layout.drag(
                    splitter,
                    (f32::from(event.position.x), f32::from(event.position.y)),
                    (f32::from(window_size.width), f32::from(window_size.height)),
                );
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    if view.splitter.take().is_some() {
                        view.save_layout(cx);
                    }
                }),
            )
            .relative()
            .size_full()
            .bg(rgb(theme().ground))
            .text_color(rgb(theme().text))
            .font(ui_font())
            .text_size(px(SIZE_BODY))
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    let registry = view.ax_registry.borrow();
                    let modal = view.modal.open_modal().is_some();
                    let handles: Vec<_> = view
                        .ax_nodes
                        .borrow()
                        .iter()
                        .filter(|node| !modal || in_modal(&node.id))
                        .filter_map(|node| registry.get(&node.id))
                        .filter(|(_, _, enabled)| *enabled)
                        .map(|(_, focus, _)| focus.clone())
                        .collect();
                    if !handles.is_empty() {
                        let current = handles.iter().position(|focus| focus.is_focused(window));
                        let next = if event.keystroke.modifiers.shift {
                            current.map_or(handles.len() - 1, |index| {
                                (index + handles.len() - 1) % handles.len()
                            })
                        } else {
                            current.map_or(0, |index| (index + 1) % handles.len())
                        };
                        handles[next].focus(window);
                    }
                    cx.stop_propagation();
                }
                if let Some(opener) = view.modal.key(&event.keystroke.key) {
                    view.return_focus(Some(opener), window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" && view.graph_legend {
                    // Escape closes the open legend before it resets anything (#169).
                    view.graph_legend = false;
                    cx.notify();
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape"
                    && (view.journal_menu
                        || view.program_menu
                        || view.overlays_menu
                        || view.camera_menu
                        || view.appearance_menu)
                {
                    // Escape closes an open popover and leaves the selection (#173).
                    view.journal_menu = false;
                    view.overlays_menu = false;
                    view.camera_menu = false;
                    view.appearance_menu = false;
                    if view.program_menu {
                        // Closing removes the arguments field, a write moment (#91).
                        view.flush_arguments();
                    }
                    view.program_menu = false;
                    cx.notify();
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape"
                    && view.modal.open_modal().is_none()
                    && view.state.view != View::Scene
                    // Escape in a text field is the field's (#173).
                    && ![&view.value_field, &view.arguments_field, &view.log_filter]
                        .iter()
                        .any(|field| field.focus.is_focused(window))
                {
                    // Escape returns to the default selection (#166).
                    view.controller.send(Command::ResetSelection);
                }
                // Cmd-Option-I, Cmd-Option-O and Cmd-O are bound actions. A
                // keystroke that carries Option is theirs.
                // Nothing behind an open modal acts, shortcuts included.
                if event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt
                    && view.modal.open_modal().is_none()
                {
                    match event.keystroke.key.as_str() {
                        "b" => view.controller.send(Command::Build),
                        // Gated and dispatched as the Start button is, so an
                        // unbalanced quote shows its one refusal under the
                        // field and Cmd-R does nothing more (#89, #146).
                        "r" => {
                            if let (operation, true) = view.state.start_program() {
                                view.invoke(Action::Send(start_command(operation)), window, cx)
                            }
                        }
                        "." if view.state.shortcut_stops() => view.controller.send(Command::Stop),
                        _ => {}
                    }
                }
            }))
            // The header (#144): identity on the left, then the run status
            // sentence, the graph summary and Open in editor. The run status
            // is shown here only.
            .child({
                let separator = || {
                    div()
                        .w(px(tokens::HAIRLINE))
                        .h(px(18.))
                        .bg(rgb(theme().line))
                };
                let mut identity = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_w_0()
                    .overflow_hidden()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("ROSM-2"))
                    .child(separator());
                if let Some((name, path)) = self.state.workspace_identity() {
                    identity = identity.child(self.mono_block(name)).child(
                        div()
                            .text_size(px(SIZE_SECONDARY))
                            .child(self.mono_block(path)),
                    );
                }
                identity = identity.child(self.text_block(self.state.environment_label()));
                let mut status = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .flex_shrink_0()
                    .child(self.status_block(self.state.header_run_status()));
                if let Some(summary) = self.state.graph_summary() {
                    status = status.child(self.text_block(summary));
                }
                div()
                    .h(px(sizes.header))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .px(px(PANEL_PADDING_X))
                    .bg(rgb(theme().panel))
                    .border_b_1()
                    .border_color(rgb(theme().line))
                    .child(identity)
                    .child(
                        status
                            .child(separator())
                            .child(self.button(
                                "editor",
                                "Open in editor",
                                Action::Send(Command::Editor),
                                self.state.editor_target().is_some(),
                                cx,
                            ))
                            // View → Appearance in the window too (#349).
                            .child(self.appearance_control(cx)),
                    )
            })
            .child(self.launch_bar(sizes.launch_bar, window, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .children(sidebar)
                    .child(
                        div()
                            .map(|el| match split {
                                Some(_) => el.w(px(sizes.panes.0)).flex_shrink_0(),
                                None => el.flex_1(),
                            })
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .capture_any_mouse_down(
                                cx.listener(|view, _, _, _| view.split_focused = false),
                            )
                            .child(tabs)
                            .children(banner_row)
                            .child(
                                div()
                                    .id("main-scroll")
                                    .relative()
                                    .overflow_y_scroll()
                                    .flex_1()
                                    .child(main)
                                    .child(feedback_paint),
                            ),
                    )
                    .children(second)
                    .when_some(inspector, |el, inspector| {
                        el.child(
                            div()
                                .id("inspector-scroll")
                                .flex_shrink_0()
                                .bg(rgb(theme().panel))
                                .border_l_1()
                                .border_color(rgb(theme().line))
                                .overflow_y_scroll()
                                .child(inspector),
                        )
                    })
                    // The splitters are the last children, so they take the
                    // pointer before the regions under them (#351).
                    .when(!self.layout.sidebar_collapsed, |el| {
                        el.child(self.splitter(Splitter::Sidebar, sizes.sidebar, cx))
                    })
                    .when(split.is_some(), |el| {
                        el.child(self.splitter(Splitter::Panes, sizes.sidebar + sizes.panes.0, cx))
                    })
                    .when(!self.layout.inspector_collapsed, |el| {
                        el.child(self.splitter(Splitter::Inspector, sizes.inspector, cx))
                    }),
            )
            .child(
                div()
                    .relative()
                    .h(px(sizes.output))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(rgb(theme().line))
                    .child(
                        div()
                            .h(px(tokens::BOTTOM_TAB_STRIP_HEIGHT - tokens::HAIRLINE))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px(px(PANEL_PADDING_X))
                            .bg(rgb(theme().panel))
                            .child(output_tabs)
                            .child(div().flex_1())
                            .when(self.output_tab != OutputTab::Terminal, |el| {
                                el.child(self.journal_controls(cx))
                            })
                            .child(self.button(
                                "toggle-run-output",
                                self.layout.run_output_button_label(),
                                Action::ToggleRunOutput,
                                true,
                                cx,
                            )),
                    )
                    // A collapsed run output keeps its header and drops the
                    // body, so the body leaves the accessibility tree.
                    .when(!output_collapsed, |el| {
                        el.child(output_body)
                            .child(self.splitter(Splitter::Output, 0., cx))
                    }),
            )
            .children(modal)
    }
}
impl Workbench {
    /// A log tab of the run output (#153): the five-column rows of the
    /// selected run's lines in that tab that match the filter, in a
    /// virtualized list.
    fn journal_body(&mut self, tab: OutputTab, _cx: &mut Context<Self>) -> AnyElement {
        let filter = self.log_filter.content.clone();
        let state = &self.state;
        let key = (
            tab,
            filter.clone(),
            state.journal_run.clone(),
            state.log.len(),
            state.log_dropped,
            state.historical_journal.len(),
        );
        if key != self.log_rows_key {
            let rows: Vec<LogLine> = state.journal(tab, &filter).into_iter().cloned().collect();
            let old = self.log_rows.len();
            let same_view = key.0 == self.log_rows_key.0
                && key.1 == self.log_rows_key.1
                && key.2 == self.log_rows_key.2
                && key.4 == self.log_rows_key.4;
            // Appended lines keep the scroll position; any other change
            // starts again at the newest line.
            // shortcut: a full journal drops a line per new line and resets the scroll; keep row ids if that hurts.
            if same_view && rows.len() >= old {
                self.log_list.splice(old..old, rows.len() - old);
            } else {
                self.log_list.reset(rows.len());
            }
            self.log_rows = Rc::new(rows);
            self.log_rows_key = key;
        }
        if self.log_rows.is_empty() {
            let message = if !filter.trim().is_empty() {
                "No lines match the filter"
            } else {
                match tab {
                    OutputTab::Rosout => "No /rosout messages yet",
                    OutputTab::Simulation => "No simulation output yet",
                    OutputTab::Workbench => "No workbench lines yet",
                    _ => "No program output yet",
                }
            };
            return div()
                .flex_1()
                .px(px(tokens::LOG_ROW_PADDING[1]))
                .py_2()
                .child(self.text_block(message))
                .into_any_element();
        }
        let rows = self.log_rows.clone();
        let nodes = self.ax_nodes.clone();
        // The rows clip a row padding under the tab strip, so a partly
        // scrolled first row never reads as under the strip (#350).
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .pt(px(2. * tokens::LOG_ROW_PADDING[0]))
            .child(
                list(self.log_list.clone(), move |index, _, _| {
                    log_row(&rows[index], index, nodes.clone())
                })
                .flex_1()
                .min_h_0(),
            )
            .into_any_element()
    }
    /// The right side of the tab strip for the log tabs (#153): the run
    /// selector with its choices, the note on earlier runs and the Filter.
    fn journal_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let menu = self.journal_menu.then(|| {
            let mut menu = div()
                .absolute()
                // It takes every click, so nothing under a choice acts (#279).
                .occlude()
                .bottom(px(tokens::BUTTON_HEIGHT + 4.))
                .left_0()
                .min_w(px(tokens::MENU_MIN_WIDTH))
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .bg(rgb(theme().panel))
                .border_1()
                .border_color(rgb(theme().line))
                .rounded(px(tokens::RADIUS_CONTROL));
            for (index, (run, label)) in self.state.journal_runs().into_iter().enumerate() {
                menu = menu.child(self.button(
                    ("journal-run-choice", index),
                    label,
                    Action::JournalRun(run),
                    true,
                    cx,
                ));
            }
            deferred(menu).with_priority(1)
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .relative()
                    .child(self.button(
                        "journal-run",
                        self.state.journal_selector(),
                        Action::JournalMenu,
                        true,
                        cx,
                    ))
                    .children(menu),
            )
            .children(
                self.state
                    .journal_note()
                    .map(|note| self.sized_text_block(note, SIZE_SECONDARY)),
            )
            .when(self.state.log_dropped > 0, |el| {
                el.child(self.sized_text_block(
                    format!(
                        "{} older lines not kept in the window",
                        self.state.log_dropped
                    ),
                    SIZE_SECONDARY,
                ))
            })
            .child(self.sized_text_block("Filter", SIZE_SECONDARY))
            .child(div().w(px(180.)).child(self.value_field_element(
                Field::LogFilter,
                true,
                "Filter".into(),
                cx,
            )))
            .into_any_element()
    }
    /// The Terminal tab (#100): the grid on the terminal surface, then the
    /// status line in the state tone with the Close session or New session
    /// button. The region publishes a group node named Terminal with the
    /// status as a static-text child.
    fn terminal_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let focus = self.terminal_focus.clone();
        self.ax_registry.borrow_mut().insert(
            TERMINAL_GROUP_ID.into(),
            (Action::FocusTerminal, focus.clone(), true),
        );
        let nodes = self.ax_nodes.clone();
        let group = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let bounds = bounds.intersect(&window.content_mask().bounds);
                if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                    nodes.borrow_mut().push(AxNode {
                        id: TERMINAL_GROUP_ID.into(),
                        label: TERMINAL_GROUP_LABEL.into(),
                        value: String::new(),
                        role: AxRole::Group,
                        enabled: true,
                        bounds,
                        focused: false,
                        selected: false,
                    });
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let selected = self
            .terminal
            .as_ref()
            .and_then(|host| host.snapshot.selected_text.as_deref());
        let status = StatusNode {
            id: CONSOLE_STATUS_ID,
            label: selected.map_or_else(|| self.state.console.display(), selection_status),
            tone: selected.map_or_else(|| self.state.console.tone(), |_| Tone::Plain),
        };
        let action = if self.state.console.is_active() {
            self.button(
                "close-console",
                CLOSE_SESSION_ACTION,
                Action::CloseConsole,
                true,
                cx,
            )
        } else {
            self.button(
                "new-console-session",
                NEW_SESSION_ACTION,
                Action::OpenConsole,
                !self.console_requested,
                cx,
            )
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("terminal-grid")
                    .key_context("Terminal")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(rgb(tokens::terminal("terminal-background")))
                    .track_focus(&focus)
                    .cursor(CursorStyle::IBeam)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                            view.terminal_focus.focus(window);
                            view.terminal_mouse_down(event);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                        view.terminal_mouse_move(event);
                        cx.notify();
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|view, _: &MouseUpEvent, _, cx| {
                            view.terminal_mouse_up();
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|view, _: &MouseUpEvent, _, cx| {
                            view.terminal_mouse_up();
                            cx.notify();
                        }),
                    )
                    .on_scroll_wheel(cx.listener(|view, event: &ScrollWheelEvent, _, cx| {
                        let delta = event.delta.pixel_delta(px(TERMINAL_LINE_HEIGHT));
                        view.scroll_terminal(f32::from(delta.y));
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                        if view.terminal_key(event, cx) {
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    // Without a terminal the tab shows the empty state:
                    // the session is recorded and a typed secret may land
                    // in the record (#101).
                    .child(if self.terminal.is_some() {
                        TerminalElement { view: cx.entity() }.into_any_element()
                    } else {
                        div()
                            .p_2()
                            .text_color(rgb(tokens::terminal("terminal-text")))
                            .child(self.text_block(CONSOLE_EMPTY_STATE))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_1()
                    .border_t_1()
                    .border_color(rgb(theme().line))
                    .child(self.status_block(status))
                    .child(action),
            )
            .child(group)
            .into_any_element()
    }
}

/// The painted grid of the console session (#100): one shaped line per
/// row with runs batched by color and weight, background quads for cells
/// the shell colored, and a block cursor, filled while the terminal has
/// keyboard focus and hollow otherwise. The element fits the session to
/// its bounds in prepaint, so the shell is resized with the region.
struct TerminalElement {
    view: Entity<Workbench>,
}
struct TerminalPaint {
    lines: Vec<ShapedLine>,
    quads: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
    cell_height: Pixels,
}
impl IntoElement for TerminalElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}
impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = TerminalPaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let font = Font {
            family: tokens::MONO_FAMILY.into(),
            features: FontFeatures::disable_ligatures(),
            fallbacks: None,
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        };
        let font_size = px(TERMINAL_FONT_SIZE);
        let font_id = window.text_system().resolve_font(&font);
        let cell_width = window
            .text_system()
            .advance(font_id, font_size, 'M')
            .map(|size| size.width)
            .unwrap_or(px(7.2));
        let cell_height = px(TERMINAL_LINE_HEIGHT);
        let inset = px(8.);
        let origin = point(bounds.origin.x + inset, bounds.origin.y + inset);
        let columns = (f32::from(bounds.size.width - inset * 2.) / f32::from(cell_width))
            .floor()
            .max(2.) as usize;
        let rows = (f32::from(bounds.size.height - inset * 2.) / f32::from(cell_height))
            .floor()
            .max(1.) as usize;
        self.view.update(cx, |view, _| {
            view.terminal_metrics = Some((origin, cell_width, cell_height));
            view.fit_terminal(
                columns,
                rows,
                f32::from(cell_width).round() as u16,
                f32::from(cell_height).round() as u16,
            )
        });
        let (snapshot, focused) = {
            let view = self.view.read(cx);
            (
                view.terminal.as_ref().map(|host| host.snapshot.clone()),
                view.terminal_focus.is_focused(window),
            )
        };
        let Some(snapshot) = snapshot else {
            return TerminalPaint {
                lines: Vec::new(),
                quads: Vec::new(),
                cursor: None,
                cell_height,
            };
        };
        let cursor_color: Hsla = rgb(tokens::terminal("terminal-cursor")).into();
        let selection_color = rgb(tokens::terminal("terminal-selection"));
        let mut lines = Vec::with_capacity(snapshot.rows);
        let mut quads = Vec::new();
        let mut cursor = None;
        for (row_index, row) in snapshot.cells.iter().enumerate() {
            let y = origin.y + cell_height * row_index as f32;
            let mut text = String::with_capacity(row.len());
            let mut runs: Vec<TextRun> = Vec::new();
            for (column, cell) in row.iter().enumerate() {
                let at_cursor = snapshot.cursor_visible && snapshot.cursor == (column, row_index);
                let (mut fg, bg) = (cell.fg, cell.bg);
                let cell_bounds = Bounds::new(
                    point(origin.x + cell_width * column as f32, y),
                    size(cell_width, cell_height),
                );
                if bg != CellColor::Background {
                    quads.push(fill(cell_bounds, rgb(cell_rgb(bg))));
                }
                // A selected cell keeps its colors over the selection fill.
                if cell.selected {
                    quads.push(fill(cell_bounds, selection_color));
                }
                if at_cursor {
                    cursor = Some(if focused {
                        fg = CellColor::Background;
                        fill(cell_bounds, cursor_color)
                    } else {
                        quad(
                            cell_bounds,
                            px(0.),
                            transparent_black(),
                            px(1.),
                            cursor_color,
                            BorderStyle::Solid,
                        )
                    });
                }
                let color: Hsla = rgb(cell_rgb(fg)).into();
                // Bold by weight, never a bright color substitution.
                let weight = if cell.bold {
                    FontWeight(TERMINAL_BOLD_WEIGHT as f32)
                } else {
                    FontWeight::NORMAL
                };
                let len = cell.c.len_utf8();
                text.push(cell.c);
                match runs.last_mut() {
                    Some(run) if run.color == color && run.font.weight == weight => run.len += len,
                    _ => runs.push(TextRun {
                        len,
                        font: Font {
                            weight,
                            ..font.clone()
                        },
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }),
                }
            }
            lines.push(window.text_system().shape_line(
                text.into(),
                font_size,
                &runs,
                Some(cell_width),
            ));
        }
        TerminalPaint {
            lines,
            quads,
            cursor,
            cell_height,
        }
    }
    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.paint_quad(fill(bounds, rgb(tokens::terminal("terminal-background"))));
        let focused = self.view.read(cx).terminal_focus.is_focused(window);
        for quad in prepaint.quads.drain(..) {
            window.paint_quad(quad);
        }
        if focused && let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }
        let inset = px(8.);
        let origin = point(bounds.origin.x + inset, bounds.origin.y + inset);
        for (row, line) in prepaint.lines.drain(..).enumerate() {
            let at = point(origin.x, origin.y + prepaint.cell_height * row as f32);
            if let Err(error) = line.paint(at, prepaint.cell_height, window, cx) {
                eprintln!("terminal paint row {row}: {error}");
            }
        }
        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }
    }
}

/// The menu bar for a layout. The View items read Show or Hide for the
/// current state, so the menus are set again after each toggle.
/// Give the NSWindow, and so the title bar, the chosen appearance; System
/// clears it so the window follows macOS (#359). GPUI 0.2.2 has no API for it.
fn set_titlebar_appearance(window: &Window, appearance: Appearance, cx: &App) {
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    let name = match appearance {
        Appearance::System => None,
        Appearance::Light => Some(c"NSAppearanceNameAqua"),
        Appearance::Dark => Some(c"NSAppearanceNameDarkAqua"),
    };
    let view: *mut Object = handle.ns_view.as_ptr().cast();
    let ns_window: *mut Object = unsafe { msg_send![view, window] };
    if ns_window.is_null() {
        return;
    }
    let _: *mut Object = unsafe { msg_send![ns_window, retain] };
    // The change reports back through GPUI's appearance callback, which
    // borrows the app; so it is set on the next main-loop turn, not here.
    cx.foreground_executor()
        .spawn(async move {
            unsafe {
                let named: *mut Object = match name {
                    Some(name) => {
                        let name: *mut Object =
                            msg_send![class!(NSString), stringWithUTF8String: name.as_ptr()];
                        msg_send![class!(NSAppearance), appearanceNamed: name]
                    }
                    None => std::ptr::null_mut(),
                };
                let _: () = msg_send![ns_window, setAppearance: named];
                let _: () = msg_send![ns_window, release];
            }
        })
        .detach();
}
fn menus(layout: Layout, appearance: Appearance) -> Vec<Menu> {
    // shortcut: GPUI 0.2.2 menu items have no check state, so the chosen
    // appearance carries a check mark in its label; use a native one when
    // GPUI has it.
    let item = |choice: Appearance| {
        let label = if choice == appearance {
            format!("\u{2713} {}", choice.label())
        } else {
            choice.label().to_owned()
        };
        match choice {
            Appearance::System => MenuItem::action(label, AppearanceSystem),
            Appearance::Light => MenuItem::action(label, AppearanceLight),
            Appearance::Dark => MenuItem::action(label, AppearanceDark),
        }
    };
    vec![
        Menu {
            name: "ROSM Workbench".into(),
            items: vec![
                MenuItem::action("Close Window", CloseWindow),
                MenuItem::action("Quit ROSM Workbench", Quit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![MenuItem::action("Open workspace…", OpenWorkspace)],
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action(layout.sidebar_menu_label(), ToggleSidebar),
                MenuItem::action(layout.inspector_menu_label(), ToggleInspector),
                MenuItem::action(layout.run_output_menu_label(), ToggleRunOutput),
                MenuItem::separator(),
                MenuItem::action(layout.split_menu_label(), ToggleSplit),
                MenuItem::separator(),
                MenuItem::submenu(Menu {
                    name: "Appearance".into(),
                    items: Appearance::ALL.map(item).into(),
                }),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![
                MenuItem::action(SUPPORTED_CAPABILITIES, ShowCapabilities),
                MenuItem::action("Keyboard shortcuts", ShowShortcuts),
                MenuItem::action("About ROSM-2", ShowAbout),
            ],
        },
    ]
}
/// An invisible overlay that publishes its painted bounds as a static-text
/// accessibility node with the given id and label.
/// The 60% deep scrim under an in-window modal, centring its panel. It takes
/// every click, so nothing behind the modal acts (#145).
fn scrim(panel: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(theme().scrim))
        .child(panel)
        .into_any_element()
}

/// One log row (#153) on the log grid: stamp, source, node (truncated),
/// severity in its tone, and the message, which wraps. The row is one
/// static text node with the five cells as its label.
fn log_row(line: &LogLine, index: usize, nodes: Rc<RefCell<Vec<AxNode>>>) -> AnyElement {
    let [stamp, source, node, severity] = tokens::LOG_COLUMNS;
    let cell = |width: f32| div().w(px(width)).flex_shrink_0();
    let label = [
        line.stamp.as_str(),
        line.source.word(),
        &line.node,
        line.severity.word(),
        &line.text,
    ]
    .iter()
    .filter(|cell| !cell.is_empty())
    .copied()
    .collect::<Vec<_>>()
    .join(" ");
    div()
        .relative()
        .flex()
        .items_start()
        .gap(px(tokens::LOG_GAP))
        .px(px(tokens::LOG_ROW_PADDING[1]))
        .py(px(tokens::LOG_ROW_PADDING[0]))
        .text_size(px(SIZE_SECONDARY))
        .child(
            cell(stamp)
                .text_color(rgb(theme().muted))
                .child(line.stamp.clone()),
        )
        .child(
            cell(source)
                .text_color(rgb(theme().muted))
                .child(line.source.word()),
        )
        .child(
            cell(node)
                .min_w_0()
                .text_ellipsis()
                .line_clamp(1)
                .font_family(tokens::MONO_FAMILY)
                .child(line.node.clone()),
        )
        .child(
            cell(severity)
                .text_color(rgb(tokens::color(line.severity.tone().tokens().text)))
                .child(line.severity.word()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(tokens::MONO_FAMILY)
                .child(line.text.clone()),
        )
        .child(static_text_node(nodes, format!("log-row-{index}"), label))
        .into_any_element()
}
fn static_text_node(nodes: Rc<RefCell<Vec<AxNode>>>, id: String, label: String) -> AnyElement {
    ax_node(nodes, id, AxRole::StaticText, label)
}
/// An invisible overlay that publishes its painted bounds as an
/// accessibility node of `role`.
fn ax_node(nodes: Rc<RefCell<Vec<AxNode>>>, id: String, role: AxRole, label: String) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let bounds = bounds.intersect(&window.content_mask().bounds);
            if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                nodes.borrow_mut().push(AxNode {
                    id,
                    label,
                    value: String::new(),
                    role,
                    enabled: true,
                    bounds,
                    focused: false,
                    selected: false,
                });
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}
pub fn run(startup: Startup) {
    Application::new().run(move |cx: &mut App| {
        // The bundled families (#143); without them the window falls back
        // to the system font and keeps working.
        let fonts = tokens::FONTS
            .iter()
            .map(|(_, _, bytes)| Cow::Borrowed(*bytes));
        if let Err(error) = cx.text_system().add_fonts(fonts.collect()) {
            eprintln!("Cannot load the bundled fonts: {error}");
        }
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-w", CloseWindow, None),
            KeyBinding::new("cmd-shift-c", ShowCapabilities, None),
            KeyBinding::new("cmd-alt-i", ToggleInspector, None),
            KeyBinding::new("cmd-alt-o", ToggleRunOutput, None),
            KeyBinding::new("cmd-0", ToggleSidebar, None),
            KeyBinding::new("cmd-\\", ToggleSplit, None),
            // Bound, so they reach the window from any focus, also a
            // control that a view change took away (#350).
            KeyBinding::new("cmd-1", ViewKey1, None),
            KeyBinding::new("cmd-2", ViewKey2, None),
            KeyBinding::new("cmd-3", ViewKey3, None),
            KeyBinding::new("cmd-4", ViewKey4, None),
            KeyBinding::new("cmd-5", ViewKey5, None),
            // Bound, so the File menu shows it; a focused text field or
            // terminal keeps Cmd-O as before (bindings match before key
            // listeners).
            KeyBinding::new(
                "cmd-o",
                OpenWorkspace,
                Some("Workbench && !ValueField && !Terminal"),
            ),
        ]);
        cx.set_menus(menus(Layout::default(), Appearance::default()));
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let workbench = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(820.), px(620.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ROSM-2 Workbench".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| Workbench::new(startup, cx));
                    view.update(cx, |view, cx| {
                        // The arguments text is written when the field loses
                        // focus (#91), through the window's focus listener.
                        let focus = view.arguments_field.focus.clone();
                        let subscription = cx.on_blur(&focus, window, |view, _, _| {
                            view.flush_arguments();
                        });
                        view._subscriptions.push(subscription);
                        // The palette is set before the first frame and
                        // follows macOS while System is chosen (#356).
                        match view
                            .settings
                            .as_ref()
                            .map_err(String::clone)
                            .and_then(|s| s.read_appearance())
                        {
                            Ok(appearance) => view.appearance = appearance,
                            Err(error) => {
                                view.settings_diagnostic =
                                    Some(format!("Cannot read application settings: {error}"))
                            }
                        }
                        view.apply_appearance(window, cx);
                        let subscription = cx
                            .observe_window_appearance(window, |view, window, cx| {
                                view.apply_appearance(window, cx)
                            });
                        view._subscriptions.push(subscription);
                    });
                    // The close button of the title bar and an application
                    // quit write the pending text and remove the selection
                    // entry too; Cmd-W is the bound action on the window.
                    let closing = view.clone();
                    window.on_window_should_close(cx, move |window, cx| {
                        closing.update(cx, |view, cx| view.request_close(window, cx))
                    });
                    let quitting = view.clone();
                    // The backend thread is joined here, so its leases end
                    // before the process does (audit 5).
                    cx.on_app_quit(move |cx| {
                        quitting.update(cx, |view, _| {
                            view.closing();
                            view.controller.close();
                        });
                        async {}
                    })
                    .detach();
                    window.focus(&view.read(cx).focus);
                    view
                },
            )
            .expect("open native workbench");
        // The menu actions act on the workbench window, the only window.
        let w = workbench;
        cx.on_action(move |_: &ShowCapabilities, cx| {
            on_workbench(w, cx, |view, window, cx| {
                view.open_modal(Modal::Capabilities, window, cx)
            })
        });
        cx.on_action(move |_: &ToggleInspector, cx| {
            on_workbench(w, cx, |view, _, cx| {
                view.toggle_region(Layout::toggle_inspector, cx)
            })
        });
        // Cmd-1 to Cmd-5 select a view in the pane that has focus; the swap
        // rule is the tabs' (#355). Nothing behind an open modal acts.
        let view_key = move |key: &'static str, cx: &mut App| {
            on_workbench(w, cx, move |view, window, cx| {
                if let Some(selected) = View::from_key(key)
                    && view.modal.open_modal().is_none()
                {
                    let action = if view.split_focused && view.layout.split.is_some() {
                        Action::SplitView(selected)
                    } else {
                        Action::View(selected)
                    };
                    view.invoke(action, window, cx);
                    cx.notify();
                }
            })
        };
        cx.on_action(move |_: &ViewKey1, cx| view_key("1", cx));
        cx.on_action(move |_: &ViewKey2, cx| view_key("2", cx));
        cx.on_action(move |_: &ViewKey3, cx| view_key("3", cx));
        cx.on_action(move |_: &ViewKey4, cx| view_key("4", cx));
        cx.on_action(move |_: &ViewKey5, cx| view_key("5", cx));
        cx.on_action(move |_: &ToggleRunOutput, cx| {
            on_workbench(w, cx, |view, _, cx| {
                view.toggle_region(Layout::toggle_run_output, cx)
            })
        });
        // An open modal keeps the layout behind it (#349).
        cx.on_action(move |_: &ToggleSidebar, cx| {
            on_workbench(w, cx, |view, _, cx| {
                if view.modal.open_modal().is_none() {
                    view.toggle_region(Layout::toggle_sidebar, cx)
                }
            })
        });
        cx.on_action(move |_: &ToggleSplit, cx| {
            on_workbench(w, cx, |view, _, cx| {
                if view.modal.open_modal().is_none() {
                    view.toggle_split(cx)
                }
            })
        });
        cx.on_action(move |_: &OpenWorkspace, cx| {
            on_workbench(w, cx, |view, window, cx| {
                if !view.state.is_busy() {
                    view.invoke(Action::Pick(Picker::Workspace), window, cx)
                }
            })
        });
        cx.on_action(move |_: &ShowShortcuts, cx| {
            on_workbench(w, cx, |view, window, cx| {
                view.shortcut_search.set_content(String::new());
                view.open_modal(Modal::Shortcuts, window, cx)
            })
        });
        let choose = move |appearance: Appearance, cx: &mut App| {
            on_workbench(w, cx, move |view, window, cx| {
                view.choose_appearance(appearance, window, cx)
            })
        };
        cx.on_action(move |_: &AppearanceSystem, cx| choose(Appearance::System, cx));
        cx.on_action(move |_: &AppearanceLight, cx| choose(Appearance::Light, cx));
        cx.on_action(move |_: &AppearanceDark, cx| choose(Appearance::Dark, cx));
        // shortcut: About is a native alert, not the in-window modal; move it
        // when a ticket asks.
        cx.on_action(move |_: &ShowAbout, cx| {
            on_workbench(w, cx, |_, window, cx| {
                let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
                drop(window.prompt(PromptLevel::Info, "ROSM-2", Some(&version), &["Close"], cx));
            })
        });
        cx.activate(true);
    });
}

/// Run `f` on the workbench window for a menu or global key action. GPUI
/// calls the global action listeners while it holds the window, so an
/// update made there fails with "window not found": run it after (#349).
fn on_workbench<R>(
    workbench: WindowHandle<Workbench>,
    cx: &mut App,
    f: impl FnOnce(&mut Workbench, &mut Window, &mut Context<Workbench>) -> R + 'static,
) {
    cx.defer(move |cx| {
        if let Err(error) = workbench.update(cx, f) {
            eprintln!("menu action not run: {error}");
        }
    });
}

fn number(value: &Value) -> String {
    value
        .as_f64()
        .map(|n| format!("{:.4}", if n.abs() < 0.00005 { 0. } else { n }))
        .unwrap_or_else(|| "unavailable".into())
}

/// A note just above its control on hover, so it covers no other control
/// the way a tooltip at the pointer does (#175), moved left near the
/// window's right edge.
fn hover_tip(text: impl Into<SharedString>) -> impl IntoElement {
    div().absolute().top_0().left_0().child(
        deferred(
            anchored()
                .anchor(Corner::BottomLeft)
                .offset(point(px(0.), px(-4.)))
                .snap_to_window_with_margin(px(tokens::INSPECTOR_PADDING_X))
                .child(
                    div()
                        .whitespace_nowrap()
                        .px_2()
                        .py_1()
                        .bg(rgb(theme().raised))
                        .border(px(tokens::HAIRLINE))
                        .border_color(rgb(theme().line))
                        .rounded(px(tokens::RADIUS_CONTROL))
                        .font_family(tokens::UI_FAMILY)
                        .text_size(px(SIZE_SECONDARY))
                        .text_color(rgb(theme().text))
                        .child(text.into()),
                ),
        )
        .with_priority(1),
    )
}
