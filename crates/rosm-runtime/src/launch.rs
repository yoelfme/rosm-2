//! The launch description (#127): the flat form of a launch file that the
//! workspace readers produce and the supervisor executes (#130). It lives here
//! so that the supervisor's launch specification can carry it.
use serde::{Deserialize, Serialize};

/// One launch argument a launch file declares. An argument with no default is
/// required.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchArgument {
    pub name: String,
    pub default: Option<String>,
    pub description: Option<String>,
    /// The values `choices` allows; empty allows any value (#326).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}
impl LaunchArgument {
    pub fn is_required(&self) -> bool {
        self.default.is_none()
    }
}

/// The flat form of a launch file that the supervisor executes. It is one
/// JSON value, the contract both the native readers and the Python worker
/// meet, and it travels inside the supervisor's private launch specification,
/// one frame of at most 64 KiB. So it stays compact: parameter files stay as
/// paths in `argv` and are never inlined, and empty fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchDescription {
    /// The arguments the top-level file declares; a default is the text as written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<LaunchArgument>,
    /// The file's `set_env` additions, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environment: Vec<(String, String)>,
    /// The processes, in start order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<LaunchProcess>,
    /// Handlers for the exit of any process. A handler for one process is that
    /// process's `on_exit`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_handlers: Vec<EventHandler>,
}

/// One process of a launch description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchProcess {
    /// The name launch prints as the output prefix, such as `talker-2`.
    pub name: String,
    /// The full command line, with the `--ros-args` a node gets.
    pub argv: Vec<String>,
    /// The working directory; `None` is the run's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The additions to the context environment: the `set_env` actions before
    /// the process, then its own `env` entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environment: Vec<(String, String)>,
    /// The full node name a node is expected to take, such as `/sim/talker`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_exit: Option<OnExit>,
}

/// What happens when a process exits. Shutdown stops the whole run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnExit {
    Shutdown,
}

/// An event handler. The first increment has only on-exit shutdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventHandler {
    pub on_exit: OnExit,
}
