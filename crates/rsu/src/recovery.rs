use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    time::SystemTime,
};

// Keep the lock inode stable. A second instance must not clear a live marker.
pub struct Session {
    _lock: fs::File,
    marker: PathBuf,
    pub interrupted: bool,
}

impl Session {
    fn start(dir: &Path) -> Option<Self> {
        fs::create_dir_all(dir).ok()?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("session.lock"))
            .ok()?;
        lock.try_lock().ok()?;
        let marker = dir.join("running");
        let interrupted = match fs::create_dir(&marker) {
            Ok(()) => false,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && marker.is_dir() => true,
            Err(_) => return None,
        };
        Some(Self { _lock: lock, marker, interrupted })
    }

    // Called only on a controlled return, not on panic/unwind.
    pub fn finish(self) {
        let _ = fs::remove_dir(&self.marker);
    }
}

pub fn begin() -> Option<Session> {
    let cache = crate::library::cache_file().filter(|p| p.is_absolute())?;
    let session = Session::start(cache.parent()?)?;
    if session.interrupted {
        let _ = io::Write::write_all(
            &mut io::stderr(),
            b"rsu: Previous session ended unexpectedly. To try Safe Mode, restart with: rsu --safe-mode\n",
        );
    }
    Some(session)
}

#[cfg(windows)]
pub fn ask() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    let text: Vec<_> =
        "The previous session ended unexpectedly.\nStart in Safe Mode with temporary settings and no audio?\0"
            .encode_utf16()
            .collect();
    let title: Vec<_> = "rsu! recovery\0".encode_utf16().collect();
    // Both strings are NUL-terminated and live through this synchronous call.
    // MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2; only IDYES opts in.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x134) == 6 }
}

#[cfg(not(windows))]
pub fn ask() -> bool {
    if !["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|k| env::var_os(k).is_some_and(|v| !v.is_empty())) {
        return false;
    }
    process::Command::new("/usr/bin/zenity")
        .args([
            "--question",
            "--default-cancel",
            "--title=rsu! recovery",
            "--text=The previous session ended unexpectedly.\nStart in Safe Mode with temporary settings and no audio?",
            "--ok-label=Safe Mode",
            "--cancel-label=Start normally",
        ])
        .status()
        .is_ok_and(|s| s.success())
}

// Only at startup, before spawning any workers. Fail closed if isolation fails.
pub fn isolate() -> io::Result<()> {
    let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let root = env::temp_dir().join(format!("rsu-safe-{}-{nonce}", process::id()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&root)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&root)?;
    let root = std::path::absolute(root)?;
    env::set_var("XDG_CONFIG_HOME", root.join("config"));
    env::set_var("XDG_CACHE_HOME", root.join("cache"));
    for key in [
        "REFLEX",
        "PRESENT_WAIT",
        "EARLY_WAIT",
        "WASAPI",
        "MMCSS",
        "HIRES",
        "ADAPTIVE_PACING",
        "RAW_INPUT",
        "RAW_MOUSE",
        "REQUIRE_HIRES",
        "REQUIRE_MMCSS",
    ] {
        env::remove_var(format!("RSU_{key}"));
    }
    eprintln!("rsu: Safe Mode: {}", root.display());
    Ok(())
}

#[test]
fn interrupted_session() {
    let dir = env::temp_dir().join(format!("rsu-session-{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let first = Session::start(&dir).unwrap();
    assert!(!first.interrupted);
    assert!(Session::start(&dir).is_none());
    drop(first);
    let next = Session::start(&dir).unwrap();
    assert!(next.interrupted);
    next.finish();
    let clean = Session::start(&dir).unwrap();
    assert!(!clean.interrupted);
    clean.finish();
    fs::remove_dir_all(dir).unwrap();
}
