//! Shared local control and evidence boundaries. No ROS or simulator libraries are loaded here.
pub mod evidence;
pub mod protocol;
#[cfg(unix)]
pub mod supervision;
