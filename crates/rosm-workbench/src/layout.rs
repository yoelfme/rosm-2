//! Which workbench regions are collapsed, and the region sizes that follow.
//! Every region is always available with one keystroke. It is not always
//! mounted (#85). The window holds one `Layout` and renders from it.
use crate::state::{StatusNode, Tone, View};
use crate::tokens::{
    BOTTOM_PANE_HEIGHT, BOTTOM_PANE_MIN_HEIGHT, BOTTOM_TAB_STRIP_HEIGHT, HEADER_HEIGHT,
    INSPECTOR_WIDTH, LAUNCH_BAR_HEIGHT, SIDEBAR_WIDTH, VIEW_TAB_STRIP_HEIGHT,
};
use serde::{Deserialize, Serialize};

/// The regions a user can collapse, the sizes a user drags, and the optional
/// split view (#351). Every region defaults to shown at its drawn size, with
/// one pane. A missing field reads as its default, so an older file still
/// reads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub inspector_collapsed: bool,
    pub run_output_collapsed: bool,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub inspector_width: f32,
    /// The open bottom pane's height. `None` is the drawn height, which a
    /// short window lowers to its minimum.
    pub output_height: Option<f32>,
    /// The second pane's view. `None` is one pane. The first pane shows the
    /// published `WorkbenchState::view`, which the backend also sets (a new
    /// workspace shows Graph, a new simulation shows Scene).
    pub split: Option<View>,
    /// The first pane's share of the center width.
    pub split_ratio: f32,
    /// The Scene gesture hint was shown until a camera move (#352).
    pub camera_hint_seen: bool,
    /// The Scene overlays turned on (#354), in `SceneOverlay` order.
    pub scene_overlays: [bool; 3],
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            inspector_collapsed: false,
            run_output_collapsed: false,
            sidebar_collapsed: false,
            sidebar_width: SIDEBAR_WIDTH,
            inspector_width: INSPECTOR_WIDTH,
            output_height: None,
            split: None,
            split_ratio: 0.5,
            camera_hint_seen: false,
            scene_overlays: [false; 3],
        }
    }
}

/// The drag limits of spec #349, in logical pixels.
pub const SIDEBAR_LIMITS: (f32, f32) = (180., 480.);
pub const INSPECTOR_LIMITS: (f32, f32) = (240., 560.);
/// The bottom pane is at most this share of the window height.
pub const OUTPUT_MAX_SHARE: f32 = 0.6;
/// Below this window width the launch bar's clock chip drops the wall time
/// first, so a 1280 px window cuts nothing (#353).
pub const CLOCK_WALL_BELOW_WIDTH: f32 = 1360.;
/// The minimum width of each pane of a split view.
pub const PANE_MIN_WIDTH: f32 = 320.;

/// A region edge the user drags (#351).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Splitter {
    /// The right edge of the left sidebar.
    Sidebar,
    /// The left edge of the inspector.
    Inspector,
    /// The top edge of the bottom pane.
    Output,
    /// The edge between the two panes of a split view.
    Panes,
}

/// The tabs of the run-output region (#100, #153): one per output source,
/// then the Terminal tab that holds the console session. The tab row sits
/// in the region header beside the collapse toggle, and the selected tab is
/// held by the window for the session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputTab {
    #[default]
    Program,
    Rosout,
    Simulation,
    Workbench,
    Terminal,
}

impl OutputTab {
    pub const ALL: [Self; 5] = [
        Self::Program,
        Self::Rosout,
        Self::Simulation,
        Self::Workbench,
        Self::Terminal,
    ];
    /// The tab's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Program => "Program",
            Self::Rosout => "/rosout",
            Self::Simulation => "Simulation",
            Self::Workbench => "Workbench",
            Self::Terminal => "Terminal",
        }
    }
    /// The stable id of the tab's control and accessibility node.
    pub fn id(self) -> &'static str {
        match self {
            Self::Program => "output-tab-program",
            Self::Rosout => "output-tab-rosout",
            Self::Simulation => "output-tab-simulation",
            Self::Workbench => "output-tab-workbench",
            Self::Terminal => "output-tab-terminal",
        }
    }
}

/// The inline diagnostics to show, in order: the published diagnostic of the
/// workbench state, the bridge fault (#258), then the settings diagnostic the
/// window holds (#85). The bridge fault comes from the bridge status, not from
/// the published diagnostic that each later operation replaces, so it stays
/// until the user stops, resets or opens the simulation again. The
/// settings diagnostic lives in the window because every published revision
/// replaces the state whole, so a fault stored there would vanish at the next
/// revision. Each line is an amber static text node with a stable id, so the
/// banner is in the accessibility tree (#107).
pub fn inline_diagnostics(
    published: Option<&str>,
    bridge: Option<&str>,
    settings: Option<&str>,
) -> Vec<StatusNode> {
    [
        ("banner", published),
        ("bridge-banner", bridge),
        ("settings-banner", settings),
    ]
    .into_iter()
    .filter_map(|(id, label)| {
        label.map(|label| StatusNode {
            id,
            label: label.to_owned(),
            tone: Tone::Amber,
        })
    })
    .collect()
}

/// The one line a banner shows (#353): the text up to and with its first
/// full stop that ends a sentence, or all of it when it has none.
pub fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |end| &text[..=end])
}

/// The banner's line for `text` (#349): a raw JSON error after a prefix,
/// as `scene camera failed: {"error":"…"}`, shows as the prefix and the
/// error string; then its first sentence.
pub fn banner_line(text: &str) -> String {
    let error = text.split_once(": {").and_then(|(prefix, _)| {
        let json = &text[prefix.len() + 2..];
        let value = serde_json::Deserializer::from_str(json)
            .into_iter::<serde_json::Value>()
            .next()?
            .ok()?;
        Some(format!("{prefix}: {}", value["error"].as_str()?))
    });
    first_sentence(error.as_deref().unwrap_or(text)).to_owned()
}

/// The journal a supervised request names at the end of its fault, as
/// `RequestFailed` writes it: `(request 13016, journal /path/supervisor.jsonl)`.
pub fn journal_path(text: &str) -> Option<&str> {
    let (_, rest) = text.rsplit_once(", journal ")?;
    let path = rest.strip_suffix(')')?;
    (path != "?").then_some(path)
}

impl Layout {
    pub fn toggle_inspector(&mut self) {
        self.inspector_collapsed = !self.inspector_collapsed;
    }
    pub fn toggle_run_output(&mut self) {
        self.run_output_collapsed = !self.run_output_collapsed;
    }
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }
    /// Open the second pane, or close it. It opens on Graph when the first
    /// pane shows Scene, and on Scene in all other cases.
    pub fn toggle_split(&mut self, first: View) {
        self.split = match self.split {
            Some(_) => None,
            None if first == View::Scene => Some(View::Graph),
            None => Some(View::Scene),
        };
    }
    /// Select `view` in the second pane while the first shows `first`. One
    /// view shows in one pane only, so selecting the first pane's view swaps
    /// the two: the return value is the view the first pane must take.
    pub fn select_in_split(&mut self, first: View, view: View) -> Option<View> {
        let old = self.split?;
        self.split = Some(view);
        (view == first && old != view).then_some(old)
    }
    /// The first pane changed from `old` to `new` (a tab, a menu or the
    /// backend). When the second pane shows `new`, it takes `old`, so the
    /// panes swap. Returns whether the layout changed.
    pub fn follow_first(&mut self, old: View, new: View) -> bool {
        let swap = old != new && self.split == Some(new);
        if swap {
            self.split = Some(old);
        }
        swap
    }
    /// Move `splitter` to the pointer at `(x, y)` in a window of
    /// `(width, height)`, within the limits of spec #349.
    pub fn drag(&mut self, splitter: Splitter, (x, y): (f32, f32), (width, height): (f32, f32)) {
        // The dragged edge stops where the centre would get narrower than
        // its panes' minimum, beside the other column as drawn.
        let sizes = region_sizes(width, height, Thresholds::DEFAULT, *self);
        let room = |other: f32, (min, max): (f32, f32)| {
            max.min(width - other - self.center_need()).max(min)
        };
        match splitter {
            // The inspector shrinks first (region_sizes), so the sidebar may
            // push it down to its minimum.
            Splitter::Sidebar => {
                let inspector = sizes.inspector.min(INSPECTOR_LIMITS.0);
                self.sidebar_width = x.clamp(SIDEBAR_LIMITS.0, room(inspector, SIDEBAR_LIMITS))
            }
            Splitter::Inspector => {
                self.inspector_width =
                    (width - x).clamp(INSPECTOR_LIMITS.0, room(sizes.sidebar, INSPECTOR_LIMITS))
            }
            Splitter::Output => self.output_height = Some(output_within(height - y, height)),
            Splitter::Panes => {
                if sizes.center_width > 0. {
                    self.split_ratio = ((x - sizes.sidebar) / sizes.center_width).clamp(0., 1.);
                }
            }
        }
    }
    /// The narrowest centre: one pane minimum, two with a split.
    fn center_need(&self) -> f32 {
        PANE_MIN_WIDTH * if self.split.is_some() { 2. } else { 1. }
    }
    /// Set `splitter` back to its drawn size: a double-click (#351).
    pub fn reset(&mut self, splitter: Splitter) {
        let drawn = Self::default();
        match splitter {
            Splitter::Sidebar => self.sidebar_width = drawn.sidebar_width,
            Splitter::Inspector => self.inspector_width = drawn.inspector_width,
            Splitter::Output => self.output_height = drawn.output_height,
            Splitter::Panes => self.split_ratio = drawn.split_ratio,
        }
    }
    /// The View menu item for the left sidebar. Menu items use title case.
    pub fn sidebar_menu_label(&self) -> &'static str {
        if self.sidebar_collapsed {
            "Show Sidebar"
        } else {
            "Hide Sidebar"
        }
    }
    /// The View menu item for the split view.
    pub fn split_menu_label(&self) -> &'static str {
        if self.split.is_some() {
            "Close Split"
        } else {
            "Split Right"
        }
    }
    /// The accessible label of the inspector toggle button. The label carries
    /// the state, so a screen reader announces it with the control.
    pub fn inspector_button_label(&self) -> &'static str {
        if self.inspector_collapsed {
            "Show Inspector"
        } else {
            "Hide Inspector"
        }
    }
    /// The accessible label of the run output toggle button.
    pub fn run_output_button_label(&self) -> &'static str {
        if self.run_output_collapsed {
            "Show run output"
        } else {
            "Hide run output"
        }
    }
    /// The View menu item for the inspector. Menu items use title case.
    pub fn inspector_menu_label(&self) -> &'static str {
        if self.inspector_collapsed {
            "Show Inspector"
        } else {
            "Hide Inspector"
        }
    }
    /// The View menu item for the run output.
    pub fn run_output_menu_label(&self) -> &'static str {
        if self.run_output_collapsed {
            "Show Run Output"
        } else {
            "Hide Run Output"
        }
    }
}

/// The window height below which an open bottom pane takes its minimum
/// height instead of its drawn one (#144). The v2 regions have one width
/// each, so there is no narrow threshold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    pub short_height: f32,
}

impl Thresholds {
    pub const DEFAULT: Self = Self { short_height: 800. };
}

/// The height of a collapsed bottom pane: its tab strip, which keeps the
/// tabs and the toggle and drops the body.
pub const OUTPUT_HEADER_HEIGHT: f32 = BOTTOM_TAB_STRIP_HEIGHT;

/// The painted sizes of the regions in logical units (#144). A collapsed
/// inspector paints nothing, so its width is zero. A collapsed bottom pane
/// paints only its tab strip. The center takes the rest: the columns fill
/// the window width and the rows fill its height, so the center view ends
/// at the bottom pane's top edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionSizes {
    pub header: f32,
    pub launch_bar: f32,
    pub sidebar: f32,
    pub inspector: f32,
    /// The center's view tab strip.
    pub view_strip: f32,
    /// The bottom pane.
    pub output: f32,
    pub center_width: f32,
    /// The widths of the first and the second pane. They add up to
    /// `center_width`; the second is zero with one pane.
    pub panes: (f32, f32),
    /// The active center view under its tab strip.
    pub center_view: f32,
}

/// An open bottom pane's height in a window `window_height` tall: 120 px to
/// 60 % of the window. The minimum wins in a window too short for both.
fn output_within(height: f32, window_height: f32) -> f32 {
    height
        .min(window_height * OUTPUT_MAX_SHARE)
        .max(BOTTOM_PANE_MIN_HEIGHT)
}

/// The two pane widths of a center `width` wide at `ratio`: each pane at
/// least 320 px. A center too narrow for two minimums splits in half.
pub fn pane_widths(width: f32, ratio: f32) -> (f32, f32) {
    let first = if width < 2. * PANE_MIN_WIDTH {
        width / 2.
    } else {
        (width * ratio).clamp(PANE_MIN_WIDTH, width - PANE_MIN_WIDTH)
    };
    (first, width - first)
}

/// The region sizes for a window size, the thresholds and the layout.
pub fn region_sizes(
    window_width: f32,
    window_height: f32,
    thresholds: Thresholds,
    layout: Layout,
) -> RegionSizes {
    let sidebar = if layout.sidebar_collapsed {
        0.
    } else {
        layout
            .sidebar_width
            .clamp(SIDEBAR_LIMITS.0, SIDEBAR_LIMITS.1)
    };
    let inspector = if layout.inspector_collapsed {
        0.
    } else {
        layout
            .inspector_width
            .clamp(INSPECTOR_LIMITS.0, INSPECTOR_LIMITS.1)
    };
    // A narrow window shrinks the inspector, then the sidebar, to their
    // minimums before the centre gets narrower than its panes' minimum.
    let over = (sidebar + inspector + layout.center_need() - window_width).max(0.);
    let inspector_cut = over.min((inspector - INSPECTOR_LIMITS.0).max(0.));
    let inspector = inspector - inspector_cut;
    let sidebar = sidebar - (over - inspector_cut).min((sidebar - SIDEBAR_LIMITS.0).max(0.));
    let output = match layout.output_height {
        _ if layout.run_output_collapsed => OUTPUT_HEADER_HEIGHT,
        Some(height) => output_within(height, window_height),
        None if window_height < thresholds.short_height => BOTTOM_PANE_MIN_HEIGHT,
        None => BOTTOM_PANE_HEIGHT,
    };
    let center_width = (window_width - sidebar - inspector).max(0.);
    RegionSizes {
        header: HEADER_HEIGHT,
        launch_bar: LAUNCH_BAR_HEIGHT,
        sidebar,
        inspector,
        view_strip: VIEW_TAB_STRIP_HEIGHT,
        output,
        center_width,
        panes: match layout.split {
            Some(_) => pane_widths(center_width, layout.split_ratio),
            None => (center_width, 0.),
        },
        center_view: (window_height
            - HEADER_HEIGHT
            - LAUNCH_BAR_HEIGHT
            - VIEW_TAB_STRIP_HEIGHT
            - output)
            .max(0.),
    }
}

/// The Scene viewport size as `(width, height)`: the whole center view under
/// its tab strip (#152).
pub fn scene_viewport_size(
    window_width: f32,
    window_height: f32,
    thresholds: Thresholds,
    layout: Layout,
) -> (f32, f32) {
    let sizes = region_sizes(window_width, window_height, thresholds, layout);
    (sizes.center_width, sizes.center_view)
}

/// Where a frame is painted in the viewport as `(x, y, width, height)`:
/// scaled to fit and centred, so the rest of the viewport is the ground.
pub fn letterbox(viewport: (f32, f32), frame: (f32, f32)) -> (f32, f32, f32, f32) {
    let scale = (viewport.0 / frame.0).min(viewport.1 / frame.1);
    let (width, height) = (frame.0 * scale, frame.1 * scale);
    (
        (viewport.0 - width) / 2.,
        (viewport.1 - height) / 2.,
        width,
        height,
    )
}
