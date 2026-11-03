//! Bounded native scene transport. Simulator libraries remain outside Rust/GPUI.
use serde::{Deserialize, Serialize};
use std::ops::Range;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub const MAX_WIDTH: u32 = 1920;
pub const MAX_HEIGHT: u32 = 1080;
pub const MAX_SLOT_BYTES: usize = MAX_WIDTH as usize * MAX_HEIGHT as usize * 4;
pub const SLOT_COUNT: usize = 3;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrameDescriptor {
    pub version: u32,
    pub slot: usize,
    pub lease: u64,
    pub sequence: u64,
    pub run_generation: u64,
    pub size_generation: u64,
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub length: usize,
    pub format: String,
    pub color_space: String,
    pub alpha: String,
    pub capture_ns: u64,
    pub dropped: u64,
}
impl FrameDescriptor {
    /// Validate all bounds and generations before touching shared memory.
    pub fn validate(&self, run: u64, size: u64) -> Result<Range<usize>> {
        if self.version != 1
            || self.slot >= SLOT_COUNT
            || self.lease == 0
            || self.sequence == 0
            || self.run_generation != run
            || self.size_generation != size
            || !(1..=MAX_WIDTH).contains(&self.width)
            || !(1..=MAX_HEIGHT).contains(&self.height)
            || self.stride != self.width as usize * 4
            || self.length != self.stride * self.height as usize
            || self.length > MAX_SLOT_BYTES
            || self.format != "BGRA8"
            || self.color_space != "sRGB"
            || self.alpha != "opaque"
        {
            return Err("invalid or stale scene frame descriptor".into());
        }
        let start = self.slot * MAX_SLOT_BYTES;
        Ok(start..start + self.length)
    }
}
#[derive(Debug)]
pub struct OwnedFrame {
    pub descriptor: FrameDescriptor,
    pub pixels: Vec<u8>,
}
mod session;
pub use session::{CameraCommand, SceneConfig, SceneSession, SharedRing};
