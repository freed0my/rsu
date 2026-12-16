#![cfg(windows)]
use rsu_platform::audio::{start, OutputOptions};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

#[test]
#[ignore = "requires a Windows playback endpoint"]
fn silent_stream_advances_and_stops() {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let precise = Arc::new(AtomicUsize::new(0));
    let fine = precise.clone();
    let mut previous = None;
    let output = start(OutputOptions { sample_rate: 48000, channels: 2, quantum: 64 }, move |samples, time| {
        samples.fill(0.0);
        assert!(!samples.is_empty() && samples.len() % 2 == 0);
        assert!(time.delay_frames >= 0.0);
        if let Some(t) = previous {
            assert!(time.now_ns > t);
        }
        if time.delay_frames.fract() != 0.0 {
            fine.fetch_add(1, Ordering::Relaxed);
        }
        previous = Some(time.now_ns);
        seen.fetch_add(1, Ordering::Relaxed);
    })
    .expect("open WASAPI");
    std::thread::sleep(Duration::from_millis(500));
    drop(output);
    let n = count.load(Ordering::Relaxed);
    eprintln!("{n} audio callbacks");
    assert!(n > 3);
    let subframe = precise.load(Ordering::Relaxed);
    eprintln!("{subframe} sub-frame delay estimates");
    if std::env::var_os("RSU_TEST_CLOCK").is_some() {
        assert!(subframe > 0, "only integral padding reported");
    }
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(count.load(Ordering::Relaxed), n);
}
