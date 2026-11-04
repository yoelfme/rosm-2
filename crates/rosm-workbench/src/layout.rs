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
