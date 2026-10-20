//! The `rosm2` command line (#97, #98). It runs ROS 2 commands under the
//! runtime context the window selected and opens the window binary with
//! `rosm2 open`. Every verb it does not know passes through to `ros2`
//! unchanged (ADR 0004, glossary "Command line" and "Passthrough verb").
//! Pure decisions live here with pure tests; the binary in `main.rs` only
//! reads the process environment and executes.
pub mod command;
pub mod lookup;
pub mod open;
pub mod passthrough;
