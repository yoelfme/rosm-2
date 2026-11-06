//! The v2 visual tokens (#143): every color, semantic role, terminal slot,
//! type and geometry value the window paints with, by the names of the
//! design package's `04-tokens.json` and the `DESIGN.md` front matter. The
//! UI reads only from here. It is not tied to the macOS-only UI module, so
//! the design record test reads it on every platform.

pub const GROUND: u32 = 0x1f2429;
pub const PANEL: u32 = 0x262c33;
pub const RAISED: u32 = 0x2d343c;
pub const LINE: u32 = 0x3a424c;
pub const TEXT: u32 = 0xe8ecf1;
pub const TEXT_SECONDARY: u32 = 0xc9d1db;
pub const MUTED: u32 = 0x9aa5b3;
pub const DEEP: u32 = 0x171b1f;
pub const AMBER: u32 = 0xf0a53a;
pub const CORAL: u32 = 0xff8a80;
/// The dialog scrim, `0xrrggbbaa`: `deep` at 0.6 opacity.
pub const SCRIM: u32 = 0x171b1f99;

/// The opaque colors by name.
pub const COLORS: [(&str, u32); 21] = [
    ("ground", GROUND),
    ("panel", PANEL),
    ("raised", RAISED),
    ("line", LINE),
    ("text", TEXT),
    ("text-secondary", TEXT_SECONDARY),
    ("muted", MUTED),
    ("deep", DEEP),
    ("amber", AMBER),
    ("coral", CORAL),
    ("scene-grid", 0x2a3139),
    ("scene-box-top", 0x4d5661),
    ("scene-box-side-a", 0x3b434d),
    ("scene-box-side-b", 0x2e353d),
    ("scene-box-edge", 0x6a7582),
    ("scene-ground-fill", 0x1d2227),
    ("scene-ground-edge", 0x2c333b),
    ("graph-external-border", 0x6a7582),
    // The Scene axis gizmo (#352): X red, Y green, Z blue, as ROS, RViz2 and Gazebo draw them.
    ("axis-x", 0xf26d6d),
    ("axis-y", 0x7fd17a),
    ("axis-z", 0x6fa8f5),
];

/// The semantic roles, each the name of a color.
pub const SEMANTIC: [(&str, &str); 12] = [
    ("state-settled", "text"),
    ("state-idle", "muted"),
    ("state-waiting", "amber"),
    ("state-fault", "coral"),
    ("severity-info", "muted"),
    ("severity-warn", "amber"),
    ("severity-error", "coral"),
    ("overlay-scan", "amber"),
    ("overlay-path", "text"),
    ("selection-fill", "raised"),
    ("tab-underline", "text"),
    ("focus-ring", "text"),
];

/// The terminal group as corrected in the ticket 96 review: the slot, its
/// value and the color it is, when it is one. A color index from the shell
/// resolves to one of these and to nothing else.
pub const TERMINAL: [(&str, u32, Option<&str>); 20] = [
    ("terminal-background", DEEP, Some("deep")),
    ("terminal-text", TEXT, Some("text")),
    ("terminal-cursor", TEXT, Some("text")),
    ("terminal-selection", LINE, Some("line")),
    ("ansi-0", 0x66737f, None),
    ("ansi-1", CORAL, Some("coral")),
    ("ansi-2", 0x8fd68a, None),
    ("ansi-3", AMBER, Some("amber")),
    ("ansi-4", 0x8ab8f5, None),
    ("ansi-5", 0xd8a3e8, None),
    ("ansi-6", 0x7fd4de, None),
    ("ansi-7", TEXT_SECONDARY, Some("text-secondary")),
    ("ansi-8", MUTED, Some("muted")),
    ("ansi-9", 0xffaba3, None),
    ("ansi-10", 0xb3ebae, None),
    ("ansi-11", 0xffc46b, None),
    ("ansi-12", 0xb0d0ff, None),
    ("ansi-13", 0xebc4f5, None),
    ("ansi-14", 0xa6e8ef, None),
    ("ansi-15", 0xf4f7fa, None),
];

pub const UI_FAMILY: &str = "Instrument Sans";
pub const UI_WEIGHTS: [u16; 3] = [400, 500, 600];
pub const MONO_FAMILY: &str = "Source Code Pro";
pub const MONO_WEIGHTS: [u16; 2] = [400, 500];
pub const SIZE_BODY: f32 = 13.;
pub const SIZE_SECONDARY: f32 = 12.;
pub const SIZE_COMMAND_PREVIEW: f32 = 11.;
pub const SIZE_DIALOG_TITLE: f32 = 15.;
pub const SIZE_INSPECTOR_SUBJECT: f32 = 16.;
pub const LINE_HEIGHT: f32 = 1.4;
pub const NUMERALS: &str = "tabular";
/// The OpenType feature that sets every number in tabular figures.
pub const TABULAR_FEATURE: &str = "tnum";
const MONO_IS_FOR: &str = "ROS identifiers, paths, commands, terminal";
const CASE: &str = "sentence";
const PUNCTUATION: &str =
    "full stops between thoughts; no em dashes or middle dots in interface text";

pub const RADIUS_CONTROL: f32 = 3.;
pub const RADIUS_ELSEWHERE: f32 = 0.;
pub const HAIRLINE: f32 = 1.;
pub const BUTTON_HEIGHT: f32 = 28.;
pub const BUTTON_PADDING_X: f32 = 10.;
pub const HEADER_HEIGHT: f32 = 40.;
pub const LAUNCH_BAR_HEIGHT: f32 = 44.;
pub const SIDEBAR_WIDTH: f32 = 248.;
pub const INSPECTOR_WIDTH: f32 = 312.;
pub const BOTTOM_PANE_HEIGHT: f32 = 200.;
pub const BOTTOM_PANE_MIN_HEIGHT: f32 = 120.;
pub const VIEW_TAB_STRIP_HEIGHT: f32 = 36.;
pub const BOTTOM_TAB_STRIP_HEIGHT: f32 = 34.;
pub const PANEL_PADDING_X: f32 = 14.;
pub const INSPECTOR_PADDING_X: f32 = 16.;
pub const SECTION_GAP: f32 = 12.;
pub const HEADING_GAP: f32 = 6.;
pub const MENU_MIN_WIDTH: f32 = 240.;
pub const MODAL_MAX_WIDTH: f32 = 860.;
/// The reset confirmation's width (#147).
pub const DIALOG_WIDTH: f32 = 420.;
/// The launch bar keeps one line at and above this window width (#146).
pub const WRAP_BELOW_WIDTH: f32 = 900.;

/// The numeric geometry tokens, in logical pixels.
pub const GEOMETRY: [(&str, f32); 21] = [
    ("radius-control", RADIUS_CONTROL),
    ("radius-elsewhere", RADIUS_ELSEWHERE),
    ("hairline", HAIRLINE),
    ("button-height", BUTTON_HEIGHT),
    ("button-padding-x", BUTTON_PADDING_X),
    ("header-height", HEADER_HEIGHT),
    ("launch-bar-height", LAUNCH_BAR_HEIGHT),
    ("sidebar-width", SIDEBAR_WIDTH),
    ("inspector-width", INSPECTOR_WIDTH),
    ("bottom-pane-height", BOTTOM_PANE_HEIGHT),
    ("bottom-pane-min-height", BOTTOM_PANE_MIN_HEIGHT),
    ("view-tab-strip-height", VIEW_TAB_STRIP_HEIGHT),
    ("bottom-tab-strip-height", BOTTOM_TAB_STRIP_HEIGHT),
    ("panel-padding-x", PANEL_PADDING_X),
    ("inspector-padding-x", INSPECTOR_PADDING_X),
    ("section-gap", SECTION_GAP),
    ("heading-gap", HEADING_GAP),
    ("menu-min-width", MENU_MIN_WIDTH),
    ("dialog-width", DIALOG_WIDTH),
    ("modal-max-width", MODAL_MAX_WIDTH),
    ("wrap-below-width", WRAP_BELOW_WIDTH),
];
/// Vertical then horizontal padding.
pub const ROW_PADDING: [f32; 2] = [4., 14.];
pub const VIEW_PADDING: [f32; 2] = [16., 18.];
pub const SWATCH: f32 = 10.;
pub const SCAN_POLAR_SKETCH: f32 = 72.;
/// The log row grid (#153): stamp, source, node and severity widths, then
/// the fluid message column.
pub const LOG_COLUMNS: [f32; 4] = [80., 80., 170., 50.];
pub const LOG_GAP: f32 = 12.;
/// Vertical then horizontal padding of a log row.
pub const LOG_ROW_PADDING: [f32; 2] = [3., 14.];

/// The ownership tag (#166): the one badge-like element. Both kinds share
/// this geometry and differ only in border, text color and weight.
pub const TAG_HEIGHT: f32 = 18.;
pub const TAG_FONT_SIZE: f32 = 11.;
pub const TAG_PADDING_X: f32 = 6.;
pub const TAG_RADIUS: f32 = 3.;
pub const TAG_BORDER: f32 = 1.;
/// Border color, text color and weight of the `owned` and `external` tags.
const TAG_OWNED: (&str, &str, u16) = ("text", "text", 500);
const TAG_EXTERNAL: (&str, &str, u16) = ("line", "muted", 500);

/// The colors and weight of one ownership tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagStyle {
    pub border: u32,
    pub text: u32,
    pub weight: u16,
}

/// The style of the `owned` tag, or of the `external` tag.
pub fn tag(owned: bool) -> TagStyle {
    let (border, text, weight) = if owned { TAG_OWNED } else { TAG_EXTERNAL };
    TagStyle {
        border: color(border),
        text: color(text),
        weight,
    }
}

/// The Graph diagram (#164): frame, boxes, edges, highlight, dimming, zoom
/// and the legend popover.
pub const GRAPH_FRAME_BACKGROUND: u32 = DEEP;
pub const GRAPH_FRAME_BORDER: u32 = 0x2c333b;
pub const GRAPH_FRAME_MIN_HEIGHT: f32 = 260.;
pub const NODE_BOX_WIDTH: f32 = 160.;
pub const NODE_BOX_WIDTH_LONG: f32 = 200.;
pub const TOPIC_BOX_WIDTH: f32 = 170.;
/// A topic box whose second line is long (`on event, quiet, no subscriber`),
/// so the line fits whole at every zoom (#175).
pub const TOPIC_BOX_WIDTH_LONG: f32 = 220.;
pub const BOX_HEIGHT: f32 = 60.;
/// Vertical then horizontal padding of a node or topic box.
pub const BOX_PADDING: [f32; 2] = [8., 10.];
pub const NODE_BOX_FILL: u32 = PANEL;
pub const TOPIC_BOX_FILL: u32 = GROUND;
/// The dashed border of an external node box.
pub const NODE_BORDER_EXTERNAL: u32 = 0x6a7582;
pub const EDGE_STROKE: u32 = 0x6a7582;
pub const EDGE_OPACITY: f32 = 0.9;
pub const EDGE_WIDTH: f32 = 1.2;
pub const EDGE_ARROWHEAD: f32 = 9.;
pub const EDGE_HIGHLIGHT_STROKE: u32 = AMBER;
pub const EDGE_HIGHLIGHT_OPACITY: f32 = 1.;
pub const EDGE_HIGHLIGHT_WIDTH: f32 = 1.8;
pub const SELECTED_OUTLINE: f32 = 2.;
pub const SELECTED_OUTLINE_OFFSET: f32 = 2.;
pub const SELECTED_FILL: u32 = RAISED;
pub const DIMMED_BOX_OPACITY: f32 = 0.35;
pub const DIMMED_EDGE_OPACITY: f32 = 0.3;
pub const ZOOM_MIN: f32 = 0.5;
pub const ZOOM_MAX: f32 = 2.;
pub const ZOOM_STEP: f32 = 0.25;
pub const ZOOM_DEFAULT: f32 = 1.;
/// The diagram's margin, gap between layers and gap between rows, as the
/// artboard places its boxes (16 px in, 54 px between columns, rows 100 px
/// apart). Not in the addendum: they are the artboard's geometry (#167).
pub const GRAPH_MARGIN: f32 = 16.;
pub const GRAPH_COLUMN_GAP: f32 = 54.;
pub const GRAPH_ROW_GAP: f32 = 40.;
/// *All topics* stops at this many boxes (spec #164).
pub const GRAPH_BOX_LIMIT: usize = 60;
pub const LEGEND_WIDTH: f32 = 240.;
pub const LEGEND_FILL: u32 = PANEL;
pub const LEGEND_BORDER: u32 = LINE;
/// The `i` button's side and the zoom percentage's width, from the delta's
/// header row (#169). Not in the addendum.
pub const LEGEND_BUTTON_SIZE: f32 = 26.;
pub const ZOOM_READOUT_WIDTH: f32 = 38.;

/// The bundled font files, registered at startup: family, weight, bytes.
/// Both families are under the SIL Open Font License; the licence texts
/// are beside the files.
pub const FONTS: [(&str, u16, &[u8]); 5] = [
    (
        UI_FAMILY,
        400,
        include_bytes!("../fonts/InstrumentSans-Regular.ttf"),
    ),
    (
        UI_FAMILY,
        500,
        include_bytes!("../fonts/InstrumentSans-Medium.ttf"),
    ),
    (
        UI_FAMILY,
        600,
        include_bytes!("../fonts/InstrumentSans-SemiBold.ttf"),
    ),
    (
        MONO_FAMILY,
        400,
        include_bytes!("../fonts/SourceCodePro-Regular.ttf"),
    ),
    (
        MONO_FAMILY,
        500,
        include_bytes!("../fonts/SourceCodePro-Medium.ttf"),
    ),
];

/// The value of a color or of a semantic role, by name.
pub fn color(name: &str) -> u32 {
    let name = SEMANTIC
        .iter()
        .find(|(role, _)| *role == name)
        .map_or(name, |(_, color)| color);
    COLORS
        .iter()
        .find(|(token, _)| *token == name)
        .map(|(_, value)| *value)
        .unwrap_or_else(|| panic!("unknown color token {name:?}"))
}

/// The value of a terminal slot, by name.
pub fn terminal(name: &str) -> u32 {
    TERMINAL
        .iter()
        .find(|(slot, _, _)| *slot == name)
        .map(|(_, value, _)| *value)
        .unwrap_or_else(|| panic!("unknown terminal token {name:?}"))
}

/// Every token as the DESIGN.md front matter writes it: group, name, value.
/// A color reference is `{colors.name}` and a list is joined by ", ".
pub fn record() -> Vec<(&'static str, &'static str, String)> {
    let hex = |value: u32| format!("#{value:06x}");
    let reference = |color: &str| format!("{{colors.{color}}}");
    let list = |items: &[String]| items.join(", ");
    let weights = |w: &[u16]| list(&w.iter().map(u16::to_string).collect::<Vec<_>>());
    let pair = |p: [f32; 2]| format!("{}px {}px", p[0], p[1]);
    let mut record: Vec<_> = COLORS
        .iter()
        .map(|(name, value)| ("color", *name, hex(*value)))
        .collect();
    let [r, g, b, a] = SCRIM.to_be_bytes();
    record.push((
        "color",
        "scrim",
        format!("rgba({r}, {g}, {b}, {})", f32::from(a) / 255.),
    ));
    record.extend(
        SEMANTIC
            .iter()
            .map(|(role, color)| ("semantic", *role, reference(color))),
    );
    record.extend(TERMINAL.iter().map(|(slot, value, color)| {
        (
            "terminal",
            *slot,
            color.map_or_else(|| hex(*value), reference),
        )
    }));
    record.extend([
        ("type", "ui-family", UI_FAMILY.to_owned()),
        ("type", "ui-weights", weights(&UI_WEIGHTS)),
        ("type", "mono-family", MONO_FAMILY.to_owned()),
        ("type", "mono-weights", weights(&MONO_WEIGHTS)),
        ("type", "size-body", SIZE_BODY.to_string()),
        ("type", "size-secondary", SIZE_SECONDARY.to_string()),
        (
            "type",
            "size-command-preview",
            SIZE_COMMAND_PREVIEW.to_string(),
        ),
        ("type", "size-dialog-title", SIZE_DIALOG_TITLE.to_string()),
        (
            "type",
            "size-inspector-subject",
            SIZE_INSPECTOR_SUBJECT.to_string(),
        ),
        ("type", "line-height", LINE_HEIGHT.to_string()),
        ("type", "numerals", NUMERALS.to_owned()),
        ("type", "mono-is-for", MONO_IS_FOR.to_owned()),
        ("type", "case", CASE.to_owned()),
        ("type", "punctuation", PUNCTUATION.to_owned()),
    ]);
    record.extend(
        GEOMETRY
            .iter()
            .map(|(name, value)| ("geometry", *name, value.to_string())),
    );
    record.extend([
        ("geometry", "row-padding", pair(ROW_PADDING)),
        ("geometry", "view-padding", pair(VIEW_PADDING)),
        ("geometry", "swatch", SWATCH.to_string()),
        (
            "geometry",
            "scan-polar-sketch",
            SCAN_POLAR_SKETCH.to_string(),
        ),
        (
            "log-grid",
            "columns",
            LOG_COLUMNS
                .iter()
                .map(|width| format!("{width}px, "))
                .collect::<String>()
                + "minmax(0, 1fr)",
        ),
        ("log-grid", "gap", LOG_GAP.to_string()),
        ("log-grid", "row-padding", pair(LOG_ROW_PADDING)),
    ]);
    let name = |value: u32| {
        COLORS
            .iter()
            .find(|(_, v)| *v == value)
            .map_or_else(|| hex(value), |(name, _)| reference(name))
    };
    let number = |value: f32| value.to_string();
    let (owned, external) = (TAG_OWNED, TAG_EXTERNAL);
    record.extend([
        ("tag", "owned-border", reference(owned.0)),
        ("tag", "owned-color", reference(owned.1)),
        ("tag", "owned-weight", owned.2.to_string()),
        ("tag", "external-border", reference(external.0)),
        ("tag", "external-color", reference(external.1)),
        ("tag", "external-weight", external.2.to_string()),
    ]);
    record.extend([
        ("tag", "height", number(TAG_HEIGHT)),
        ("tag", "font-size", number(TAG_FONT_SIZE)),
        ("tag", "padding-x", number(TAG_PADDING_X)),
        ("tag", "radius", number(TAG_RADIUS)),
        ("tag", "border", number(TAG_BORDER)),
        ("graph", "frame-background", name(GRAPH_FRAME_BACKGROUND)),
        ("graph", "frame-border", hex(GRAPH_FRAME_BORDER)),
        (
            "graph",
            "frame-height",
            format!("fill, minimum {GRAPH_FRAME_MIN_HEIGHT}"),
        ),
        ("graph", "node-box-width", number(NODE_BOX_WIDTH)),
        ("graph", "node-box-width-long", number(NODE_BOX_WIDTH_LONG)),
        ("graph", "node-box-height", number(BOX_HEIGHT)),
        ("graph", "node-box-padding", pair(BOX_PADDING)),
        ("graph", "node-box-fill", name(NODE_BOX_FILL)),
        (
            "graph",
            "node-box-border-owned",
            format!("{HAIRLINE}px solid text"),
        ),
        (
            "graph",
            "node-box-border-external",
            format!("{HAIRLINE}px dashed {}", hex(NODE_BORDER_EXTERNAL)),
        ),
        ("graph", "topic-box-width", number(TOPIC_BOX_WIDTH)),
        (
            "graph",
            "topic-box-width-long",
            number(TOPIC_BOX_WIDTH_LONG),
        ),
        ("graph", "topic-box-height", number(BOX_HEIGHT)),
        ("graph", "topic-box-padding", pair(BOX_PADDING)),
        ("graph", "topic-box-fill", name(TOPIC_BOX_FILL)),
        (
            "graph",
            "topic-box-border",
            format!("{HAIRLINE}px solid line"),
        ),
        ("graph", "edge-stroke", hex(EDGE_STROKE)),
        ("graph", "edge-opacity", number(EDGE_OPACITY)),
        ("graph", "edge-width", number(EDGE_WIDTH)),
        ("graph", "edge-arrowhead", number(EDGE_ARROWHEAD)),
        (
            "graph",
            "edge-highlight-stroke",
            name(EDGE_HIGHLIGHT_STROKE),
        ),
        (
            "graph",
            "edge-highlight-opacity",
            number(EDGE_HIGHLIGHT_OPACITY),
        ),
        (
            "graph",
            "edge-highlight-width",
            number(EDGE_HIGHLIGHT_WIDTH),
        ),
        (
            "graph",
            "selected-box-outline",
            format!("{SELECTED_OUTLINE}px solid amber"),
        ),
        (
            "graph",
            "selected-box-outline-offset",
            number(SELECTED_OUTLINE_OFFSET),
        ),
        ("graph", "selected-box-fill", name(SELECTED_FILL)),
        ("graph", "dimmed-box-opacity", number(DIMMED_BOX_OPACITY)),
        ("graph", "dimmed-edge-opacity", number(DIMMED_EDGE_OPACITY)),
        ("graph", "zoom-min", number(ZOOM_MIN)),
        ("graph", "zoom-max", number(ZOOM_MAX)),
        ("graph", "zoom-step", number(ZOOM_STEP)),
        ("graph", "zoom-default", number(ZOOM_DEFAULT)),
        ("graph", "legend-popover-width", number(LEGEND_WIDTH)),
        ("graph", "legend-popover-fill", name(LEGEND_FILL)),
        ("graph", "legend-popover-border", name(LEGEND_BORDER)),
    ]);
    record
}
