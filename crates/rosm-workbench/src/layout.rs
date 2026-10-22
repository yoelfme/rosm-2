//! Which workbench regions are collapsed, and the region sizes that follow.
//! Every region is always available with one keystroke. It is not always
//! mounted (#85). The window holds one `Layout` and renders from it.
use crate::state::{StatusNode, Tone};
use crate::tokens::{
    BOTTOM_PANE_HEIGHT, BOTTOM_PANE_MIN_HEIGHT, BOTTOM_TAB_STRIP_HEIGHT, HEADER_HEIGHT,
    INSPECTOR_WIDTH, LAUNCH_BAR_HEIGHT, SIDEBAR_WIDTH, VIEW_TAB_STRIP_HEIGHT,
};
use serde::{Deserialize, Serialize};

/// The regions a user can collapse. Both default to shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub inspector_collapsed: bool,
    #[serde(default)]
    pub run_output_collapsed: bool,
}

/// The tabs of the run-output region (#100): the log list of owned runs,
/// and the Terminal tab that holds the console session. The tab row sits in
/// the region header beside the collapse toggle, and the selected tab is
/// held by the window for the session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputTab {
    #[default]
    RunOutput,
    Terminal,
}

impl OutputTab {
    pub const ALL: [Self; 2] = [Self::RunOutput, Self::Terminal];
    /// The tab's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::RunOutput => "Run output",
            Self::Terminal => "Terminal",
        }
    }
    /// The stable id of the tab's control and accessibility node.
    pub fn id(self) -> &'static str {
        match self {
            Self::RunOutput => "output-tab-run-output",
            Self::Terminal => "output-tab-terminal",
        }
    }
}

/// The inline diagnostics to show, in order: the published diagnostic of the
/// workbench state, then the settings diagnostic the window holds (#85). The
/// settings diagnostic lives in the window because every published revision
/// replaces the state whole, so a fault stored there would vanish at the next
/// revision. Each line is an amber static text node with a stable id, so the
/// banner is in the accessibility tree (#107).
pub fn inline_diagnostics(published: Option<&str>, settings: Option<&str>) -> Vec<StatusNode> {
    [("banner", published), ("settings-banner", settings)]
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

impl Layout {
    pub fn toggle_inspector(&mut self) {
        self.inspector_collapsed = !self.inspector_collapsed;
    }
    pub fn toggle_run_output(&mut self) {
        self.run_output_collapsed = !self.run_output_collapsed;
    }
    /// The accessible label of the inspector toggle button. The label carries
    /// the state, so a screen reader announces it with the control.
    pub fn inspector_button_label(&self) -> &'static str {
        if self.inspector_collapsed {
            "Show inspector"
        } else {
            "Hide inspector"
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

/// The horizontal space between the Scene viewport and the center view's
/// edges: the view insets and borders.
const VIEWPORT_HORIZONTAL_MARGIN: f32 = 42.;
/// The vertical space above the Scene viewport and below it to the run output:
/// the header, the command row, the tab row, the title and the insets.
const VIEWPORT_VERTICAL_OFFSET: f32 = 365.;
const VIEWPORT_MIN_WIDTH: f32 = 1.;
const VIEWPORT_MIN_HEIGHT: f32 = 160.;
const VIEWPORT_MAX_HEIGHT: f32 = 340.;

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
    /// The active center view under its tab strip.
    pub center_view: f32,
}

/// The region sizes for a window size, the thresholds and the layout.
pub fn region_sizes(
    window_width: f32,
    window_height: f32,
    thresholds: Thresholds,
    layout: Layout,
) -> RegionSizes {
    let inspector = if layout.inspector_collapsed {
        0.
    } else {
        INSPECTOR_WIDTH
    };
    let output = if layout.run_output_collapsed {
        OUTPUT_HEADER_HEIGHT
    } else if window_height < thresholds.short_height {
        BOTTOM_PANE_MIN_HEIGHT
    } else {
        BOTTOM_PANE_HEIGHT
    };
    RegionSizes {
        header: HEADER_HEIGHT,
        launch_bar: LAUNCH_BAR_HEIGHT,
        sidebar: SIDEBAR_WIDTH,
        inspector,
        view_strip: VIEW_TAB_STRIP_HEIGHT,
        output,
        center_width: (window_width - SIDEBAR_WIDTH - inspector).max(0.),
        center_view: (window_height
            - HEADER_HEIGHT
            - LAUNCH_BAR_HEIGHT
            - VIEW_TAB_STRIP_HEIGHT
            - output)
            .max(0.),
    }
}

/// The Scene viewport size as `(width, height)`. The width is the center
/// width minus the fixed margins, with
/// a minimum of one unit. The height is the window height minus the painted
/// output height and the fixed offset, clamped between 160 and 340 units.
pub fn scene_viewport_size(
    window_width: f32,
    window_height: f32,
    thresholds: Thresholds,
    layout: Layout,
) -> (f32, f32) {
    let sizes = region_sizes(window_width, window_height, thresholds, layout);
    let width = (sizes.center_width - VIEWPORT_HORIZONTAL_MARGIN).max(VIEWPORT_MIN_WIDTH);
    let height = (window_height - sizes.output - VIEWPORT_VERTICAL_OFFSET)
        .clamp(VIEWPORT_MIN_HEIGHT, VIEWPORT_MAX_HEIGHT);
    (width, height)
}
