use std::{
    env, fs,
    io::{self, Write},
    panic,
    path::Path,
    process,
    time::SystemTime,
};

pub fn install() {
    let Some(cache) = crate::library::cache_file().filter(|p| p.is_absolute()) else { return };
    let dir = cache.with_file_name("crashes");
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // A caught panic also invokes this hook. Don't infer a process exit.
        let _ = report(&dir, info);
        previous(info);
    }));
}

fn report(dir: &Path, info: &panic::PanicHookInfo<'_>) -> io::Result<()> {
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let (file, line, column) = info.location().map_or(("unknown", 0, 0), |loc| {
        // Never serialize the payload or the build machine's directory names.
        let file = loc
            .file()
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| s.ends_with(".rs") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
            .unwrap_or("unknown");
        (file, loc.line(), loc.column())
    });
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("panic-{}-{}.json", time.as_nanos(), process::id()));
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.write(true).create_new(true).open(path)?;
    writeln!(
        out,
        concat!(
            r#"{{"kind":"rust_panic","version":"{}","system":"{}","machine":"{}","unix_ms":{},"#,
            r#""file":"{}","line":{},"column":{}}}"#
        ),
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH,
        time.as_millis(),
        file,
        line,
        column
    )
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process, time::SystemTime};

    #[test]
    fn panic_report() {
        if env::var_os("RSU_TEST_PANIC_CHILD").is_some() {
            super::install();
            panic!("PRIVATE_MARKER");
        }
        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
        let root = env::temp_dir().join(format!("rsu panic {}-{nonce}", process::id()));
        fs::create_dir(&root).unwrap();
        let run = || {
            let output = process::Command::new(env::current_exe().unwrap())
                .args(["--exact", "crash::tests::panic_report", "--nocapture"])
                .env("RSU_TEST_PANIC_CHILD", "1")
                .env("XDG_CACHE_HOME", &root)
                .output()
                .unwrap();
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains("PRIVATE_MARKER"));
        };
        run();
        let dir = root.join("takt/crashes");
        assert!(dir.is_dir(), "missing panic report directory");
        run();
        let files = fs::read_dir(&dir).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(files.len(), 2);
        for file in files {
            let text = fs::read_to_string(file.path()).unwrap();
            assert!(text.contains("\"file\":\"crash.rs\""));
            assert!(text.contains(env!("CARGO_PKG_VERSION")));
            assert!(text.contains(env::consts::OS));
            assert!(!text.contains("PRIVATE_MARKER") && !text.contains(['/', '\\']));
        }
        fs::remove_dir_all(&dir).unwrap();
        fs::write(&dir, "keep").unwrap();
        run();
        assert_eq!(fs::read_to_string(dir).unwrap(), "keep");
        fs::remove_dir_all(root).unwrap();
    }
}
