//! Shared local control and evidence boundaries. No ROS or simulator libraries are loaded here.
pub mod assets;
#[cfg(unix)]
pub mod context;
#[cfg(unix)]
pub mod diagnostics;
pub mod evidence;
pub mod launch;
#[cfg(unix)]
mod owned_processes;
pub mod protocol;
#[cfg(unix)]
pub mod supervision;

#[cfg(unix)]
pub mod reset;
pub mod supervision_evidence;
#[cfg(unix)]
pub mod warmup;
#[cfg(unix)]
pub mod worker;

pub mod world;
