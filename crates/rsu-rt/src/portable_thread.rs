//! Best-effort thread setup. A Windows priority boost is not Linux SCHED_FIFO.
#[cfg(windows)]
#[derive(Debug, Copy, Clone)]
pub enum Task {
    Audio,
    Input,
}

/// The raw handle makes this guard !Send: revert on the registering thread.
#[cfg(windows)]
#[must_use]
pub struct Mmcss(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Mmcss {
    pub fn enter(task: Task) -> Option<Self> {
        if std::env::var("RSU_MMCSS").as_deref() != Ok("1") {
            return None;
        }
        let profile = match task {
            Task::Audio => windows_sys::w!("Audio"),
            Task::Input => windows_sys::w!("Games"),
        };
        let mut index = 0;
        let h = unsafe { windows_sys::Win32::System::Threading::AvSetMmThreadCharacteristicsW(profile, &mut index) };
        if h.is_null() {
            eprintln!("MMCSS {task:?} unavailable: {}", std::io::Error::last_os_error());
            None
        } else {
            eprintln!("MMCSS {task:?} registered");
            Some(Self(h))
        }
    }
}
#[cfg(windows)]
impl Drop for Mmcss {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Threading::AvRevertMmThreadCharacteristics(self.0);
        }
    }
}

pub fn set_realtime(_priority: i32) -> Result<(), i32> {
    #[cfg(windows)]
    return Err(windows_sys::Win32::Foundation::ERROR_NOT_SUPPORTED as i32);
    #[cfg(not(windows))]
    Err(-1)
}

#[cfg(windows)]
pub fn set_name(name: &str) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadDescription};
    if !name.contains('\0') {
        let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the current thread handle is valid and wide is NUL terminated.
        unsafe { SetThreadDescription(GetCurrentThread(), wide.as_ptr()) };
    }
}

#[cfg(not(windows))]
pub fn set_name(_name: &str) {}
