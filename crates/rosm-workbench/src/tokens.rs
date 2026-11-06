//! The v2 visual tokens (#143): every color, semantic role, terminal slot,
//! type and geometry value the window paints with, by the names of the
//! design package's `04-tokens.json` and the `DESIGN.md` front matter. The
//! UI reads only from here. It is not tied to the macOS-only UI module, so
//! the design record test reads it on every platform.

use std::sync::atomic::{AtomicBool, Ordering};

/// One colour set: the opaque colours by name, the dialog scrim, the graph
/// frame border and the terminal group (#356). The window paints from the
/// active one, [`palette`], and every token has a value in both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub ground: u32,
    pub panel: u32,
    pub raised: u32,
    pub line: u32,
    pub text: u32,
    pub text_secondary: u32,
    pub muted: u32,
    pub deep: u32,
    pub amber: u32,
    pub coral: u32,
    /// The dashed external node border and the edge stroke of the Graph.
    pub graph_external_border: u32,
    pub graph_frame_border: u32,
    /// The dialog scrim, `0xrrggbbaa`.
    pub scrim: u32,
    pub colors: [(&'static str, u32); 22],
    /// The terminal group as corrected in the ticket 96 review: the slot,
    /// its value and the color it is, when it is one. A color index from the
    /// shell resolves to one of these and to nothing else.
    pub terminal: [(&'static str, u32, Option<&'static str>); 20],
}

/// A palette from its ten base colours, the Scene and Graph colours in
/// `COLORS` order after the base, the graph frame border, the scrim and the
/// twelve `ansi-N` slots that are not a UI colour (0, 2, 4, 5, 6, 9 to 15).
const fn palette_of(
    base: [u32; 10],
    scene: [u32; 12],
    graph_frame_border: u32,
    scrim: u32,
    ansi: [u32; 12],
) -> Palette {
    let [
        ground,
        panel,
        raised,
        line,
        text,
        text_secondary,
        muted,
        deep,
        amber,
        coral,
    ] = base;
    Palette {
        ground,
        panel,
        raised,
        line,
        text,
        text_secondary,
        muted,
        deep,
        amber,
        coral,
        graph_external_border: scene[7],
        graph_frame_border,
        scrim,
        colors: [
            ("ground", ground),
            ("panel", panel),
            ("raised", raised),
            ("line", line),
            ("text", text),
            ("text-secondary", text_secondary),
            ("muted", muted),
            ("deep", deep),
            ("amber", amber),
            ("coral", coral),
            ("scene-grid", scene[0]),
            ("scene-box-top", scene[1]),
            ("scene-box-side-a", scene[2]),
            ("scene-box-side-b", scene[3]),
            ("scene-box-edge", scene[4]),
            ("scene-ground-fill", scene[5]),
            ("scene-ground-edge", scene[6]),
            ("graph-external-border", scene[7]),
            // The Scene axis gizmo (#352): X red, Y green, Z blue, as ROS, RViz2 and Gazebo draw them.
            ("axis-x", scene[8]),
            ("axis-y", scene[9]),
            ("axis-z", scene[10]),
            // The Scene background, sent to the worker over the world's own (#356).
            ("scene-sky", scene[11]),
        ],
        terminal: [
            ("terminal-background", deep, Some("deep")),
            ("terminal-text", text, Some("text")),
            ("terminal-cursor", text, Some("text")),
            ("terminal-selection", line, Some("line")),
            ("ansi-0", ansi[0], None),
            ("ansi-1", coral, Some("coral")),
            ("ansi-2", ansi[1], None),
            ("ansi-3", amber, Some("amber")),
            ("ansi-4", ansi[2], None),
            ("ansi-5", ansi[3], None),
            ("ansi-6", ansi[4], None),
            ("ansi-7", text_secondary, Some("text-secondary")),
            ("ansi-8", muted, Some("muted")),
            ("ansi-9", ansi[5], None),
            ("ansi-10", ansi[6], None),
            ("ansi-11", ansi[7], None),
            ("ansi-12", ansi[8], None),
            ("ansi-13", ansi[9], None),
            ("ansi-14", ansi[10], None),
            ("ansi-15", ansi[11], None),
        ],
    }
}

/// The dark palette of the v2 design package.
pub const DARK: Palette = palette_of(
    [
        0x1f2429, 0x262c33, 0x2d343c, 0x3a424c, 0xe8ecf1, 0xc9d1db, 0x9aa5b3, 0x171b1f, 0xf0a53a,
        0xff8a80,
    ],
    [
        0x2a3139, 0x4d5661, 0x3b434d, 0x2e353d, 0x6a7582, 0x1d2227, 0x2c333b, 0x6a7582, 0xf26d6d,
        0x7fd17a, 0x6fa8f5, 0x0a0f17,
    ],
    0x2c333b,
    // `deep` at 0.6 opacity.
    0x171b1f99,
    [
        0x66737f, 0x8fd68a, 0x8ab8f5, 0xd8a3e8, 0x7fd4de, 0xffaba3, 0xb3ebae, 0xffc46b, 0xb0d0ff,
        0xebc4f5, 0xa6e8ef, 0xf4f7fa,
    ],
);

/// The light palette (#356): the same cool blue-grey graphite, never pure
/// white, with amber and coral darkened to WCAG AA on every light surface.
pub const LIGHT: Palette = palette_of(
    [
        0xeef1f5, 0xf6f8fa, 0xfbfcfd, 0xcdd4dc, 0x1f2429, 0x3a424c, 0x56616e, 0xe3e8ee, 0x8a5300,
        0xb3261e,
    ],
    [
        0xc3cbd4, 0xc9d0d8, 0xb5bec8, 0xa3adb8, 0x7d8894, 0xe6eaef, 0xcdd4dc, 0x7d8894, 0xc62828,
        0x2e7d32, 0x1565c0, 0xdfe6ee,
    ],
    0xcdd4dc,
    // `text` at 0.35 opacity: a light `deep` scrim would not dim the window.
    0x1f242959,
    [
        0x4b5562, 0x2d7a2a, 0x1f5fbf, 0x8e3fa8, 0x16747f, 0xc4362c, 0x3b8a37, 0x8f6400, 0x2b6fd6,
        0x9b4fb8, 0x1d8390, 0x12161a,
    ],
);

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

static LIGHT_ACTIVE: AtomicBool = AtomicBool::new(false);

/// The palette the window paints with now. Dark until [`set_light`].
pub fn palette() -> &'static Palette {
    if LIGHT_ACTIVE.load(Ordering::Relaxed) {
        &LIGHT
    } else {
        &DARK
    }
}

/// Make the light palette, or the dark one, the active palette.
pub fn set_light(light: bool) {
    LIGHT_ACTIVE.store(light, Ordering::Relaxed);
}

impl Palette {
    /// The value of a color or of a semantic role, by name.
    pub fn color(&self, name: &str) -> u32 {
        let name = SEMANTIC
            .iter()
            .find(|(role, _)| *role == name)
            .map_or(name, |(_, color)| color);
        self.colors
            .iter()
            .find(|(token, _)| *token == name)
            .map(|(_, value)| *value)
            .unwrap_or_else(|| panic!("unknown color token {name:?}"))
    }

    /// The value of a terminal slot, by name.
    pub fn terminal(&self, name: &str) -> u32 {
        self.terminal
            .iter()
            .find(|(slot, _, _)| *slot == name)
            .map(|(_, value, _)| *value)
            .unwrap_or_else(|| panic!("unknown terminal token {name:?}"))
    }

    /// The colour tokens as the DESIGN.md front matter writes them: the
    /// `color` and `terminal` groups, then the three hex colours of the
    /// `graph` group.
    pub fn record(&self) -> Vec<(&'static str, &'static str, String)> {
        let hex = |value: u32| format!("#{value:06x}");
        let mut record: Vec<_> = self
            .colors
            .iter()
            .map(|(name, value)| ("color", *name, hex(*value)))
            .collect();
        let [r, g, b, a] = self.scrim.to_be_bytes();
        record.push((
            "color",
            "scrim",
            format!("rgba({r}, {g}, {b}, {})", f32::from(a) / 255.),
        ));
        record.extend(self.terminal.iter().map(|(slot, value, color)| {
            (
                "terminal",
                *slot,
                color.map_or_else(|| hex(*value), |c| format!("{{colors.{c}}}")),
            )
        }));
        record.extend([
            ("graph", "frame-border", hex(self.graph_frame_border)),
            ("graph", "edge-stroke", hex(self.graph_external_border)),
            (
                "graph",
                "node-box-border-external",
                hex(self.graph_external_border),
            ),
        ]);
        record
    }
}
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
const GRAPH_FRAME_BACKGROUND: u32 = DARK.deep;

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
const NODE_BOX_FILL: u32 = DARK.panel;
const TOPIC_BOX_FILL: u32 = DARK.ground;
pub const EDGE_OPACITY: f32 = 0.9;
pub const EDGE_WIDTH: f32 = 1.2;
pub const EDGE_ARROWHEAD: f32 = 9.;
const EDGE_HIGHLIGHT_STROKE: u32 = DARK.amber;
pub const EDGE_HIGHLIGHT_OPACITY: f32 = 1.;
pub const EDGE_HIGHLIGHT_WIDTH: f32 = 1.8;
pub const SELECTED_OUTLINE: f32 = 2.;
pub const SELECTED_OUTLINE_OFFSET: f32 = 2.;
const SELECTED_FILL: u32 = DARK.raised;
pub const DIMMED_BOX_OPACITY: f32 = 0.35;
pub const DIMMED_EDGE_OPACITY: f32 = 0.3;
/// 25%: `−` and Cmd-wheel may zoom out this far for an overview (#350).
pub const ZOOM_MIN: f32 = 0.25;
/// `Fit` stops at 75%, so a node name (12 px) is drawn at 9 px or more;
/// a larger drawing scrolls (#358).
pub const ZOOM_FIT_MIN: f32 = 0.75;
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
const LEGEND_FILL: u32 = DARK.panel;
const LEGEND_BORDER: u32 = DARK.line;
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

/// The value of a color or of a semantic role, by name, in the active palette.
pub fn color(name: &str) -> u32 {
    palette().color(name)
}

/// The value of a terminal slot, by name, in the active palette.
pub fn terminal(name: &str) -> u32 {
    palette().terminal(name)
}

/// Every token as the DESIGN.md front matter writes it: group, name, value.
/// A color reference is `{colors.name}` and a list is joined by ", ".
pub fn record() -> Vec<(&'static str, &'static str, String)> {
    let hex = |value: u32| format!("#{value:06x}");
    let reference = |color: &str| format!("{{colors.{color}}}");
    let list = |items: &[String]| items.join(", ");
    let weights = |w: &[u16]| list(&w.iter().map(u16::to_string).collect::<Vec<_>>());
    let pair = |p: [f32; 2]| format!("{}px {}px", p[0], p[1]);
    // The dark palette; the light one is `LIGHT.record()`.
    let mut record: Vec<_> = DARK
        .record()
        .into_iter()
        .filter(|(group, _, _)| *group != "graph")
        .collect();
    record.extend(
        SEMANTIC
            .iter()
            .map(|(role, color)| ("semantic", *role, reference(color))),
    );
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
        DARK.colors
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
        ("graph", "frame-border", hex(DARK.graph_frame_border)),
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
            format!("{HAIRLINE}px dashed {}", hex(DARK.graph_external_border)),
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
        ("graph", "edge-stroke", hex(DARK.graph_external_border)),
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
        ("graph", "zoom-fit-min", number(ZOOM_FIT_MIN)),
        ("graph", "zoom-max", number(ZOOM_MAX)),
        ("graph", "zoom-step", number(ZOOM_STEP)),
        ("graph", "zoom-default", number(ZOOM_DEFAULT)),
        ("graph", "legend-popover-width", number(LEGEND_WIDTH)),
        ("graph", "legend-popover-fill", name(LEGEND_FILL)),
        ("graph", "legend-popover-border", name(LEGEND_BORDER)),
    ]);
    record
}
