//! Device-independent payloads. Keep existing evdev numbers as the binding namespace.
use std::sync::atomic::{AtomicBool, AtomicU64};

#[cfg(target_os = "linux")]
pub use crate::evdev::{start, EvdevInput as Input};

#[cfg(all(test, windows))]
#[test]
fn raw_registration_lifetime() {
    use windows_sys::Win32::UI::Input::*;
    fn count() -> u32 {
        unsafe {
            let mut n = 0;
            assert_eq!(
                GetRegisteredRawInputDevices(std::ptr::null_mut(), &mut n, size_of::<RAWINPUTDEVICE>() as u32),
                0
            );
            n
        }
    }
    let before = count();
    let input = start(0).unwrap();
    assert_eq!(count(), before + 2);
    if std::env::var_os("RSU_REQUIRE_MMCSS").is_some() {
        assert!(input.stats.realtime.load(std::sync::atomic::Ordering::Acquire));
    }
    drop(input);
    assert_eq!(count(), before);
}
#[cfg(windows)]
#[path = "raw.rs"]
mod raw;
#[cfg(windows)]
pub use raw::start;
#[cfg(windows)]
pub struct Input {
    _worker: raw::Worker,
    pub events: rsu_rt::spsc::Consumer<InputEvent>,
    pub latest: rsu_rt::seqlock::Reader<CursorSample>,
    pub devices: Vec<DeviceInfo>,
    pub stats: std::sync::Arc<Stats>,
    pub focused: std::sync::Arc<AtomicBool>,
}

#[cfg(windows)]
impl Input {
    pub fn has_keyboard(&self) -> bool {
        self.devices.iter().any(|d| d.kind == DeviceKind::Keyboard)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// Absolute pointer moved; `x`/`y` are raw device units.
    Motion,
    /// Keyboard key; `code` is the evdev key code.
    Key,
    /// Pointer button or pen tip; `code` is the evdev button code.
    Button,
}

#[derive(Clone, Copy, Debug)]
pub struct InputEvent {
    /// Timestamp in rsu_rt clock nanoseconds (kernel CLOCK_MONOTONIC on Linux).
    pub t_ns: u64,
    pub kind: InputKind,
    /// Index into the input device list.
    pub dev: u8,
    pub pressed: bool,
    pub code: u16,
    pub x: i32,
    pub y: i32,
}

/// Newest absolute pointer sample. `t_ns == 0` means "none yet".
#[derive(Clone, Copy, Debug, Default)]
pub struct CursorSample {
    pub t_ns: u64,
    pub x: i32,
    pub y: i32,
    pub dev: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    AbsPointer,
    Keyboard,
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub kind: DeviceKind,
    /// Axis ranges for absolute pointers: (min, max) for X and Y.
    pub x_range: (i32, i32),
    pub y_range: (i32, i32),
}

#[derive(Default)]
pub struct Stats {
    /// Events lost because the game thread stopped draining the queue.
    pub queue_overflows: AtomicU64,
    /// Device events lost by the OS (SYN_DROPPED on Linux).
    pub kernel_drops: AtomicU64,
    /// Whether the reader thread obtained real-time scheduling.
    pub realtime: AtomicBool,
}
