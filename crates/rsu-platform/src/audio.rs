//! Playback callback timing and device requests. Actual buffer size comes from the device.
#[cfg(target_os = "linux")]
pub use crate::audio_pw::{start, PwOutput as Output};

#[derive(Clone, Copy, Debug)]
pub struct CycleTime {
    /// Cycle start in rsu_rt clock nanoseconds.
    pub now_ns: u64,
    /// Frames until a sample written in this cycle is audible, or negative
    /// if the device could not tell.
    pub delay_frames: f64,
}

#[cfg(windows)]
#[path = "wasapi.rs"]
mod wasapi;
#[cfg(windows)]
pub use wasapi::{start, Output};

pub struct OutputOptions {
    pub sample_rate: u32,
    pub channels: u32,
    /// Requested number of frames per cycle, not a guarantee.
    pub quantum: u32,
}
