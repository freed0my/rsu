//! Check the shared API without opening a device or connecting to a compositor.
use rsu_platform::{audio, input, window};

#[test]
fn shared_types_keep_clock_and_device_sentinels() {
    assert_eq!(input::CursorSample::default().t_ns, 0);
    assert_eq!(window::FrameFeedback::default().shown_ns, 0);
    let t = audio::CycleTime { now_ns: u64::from(u32::MAX) + 1, delay_frames: -1.0 };
    let event =
        input::InputEvent { t_ns: t.now_ns, kind: input::InputKind::Key, dev: 0, pressed: true, code: 44, x: 0, y: 0 };
    assert!(t.delay_frames < 0.0);
    assert_eq!(event.t_ns, 1 << 32);
}

#[cfg(target_os = "linux")]
#[test]
fn linux_legacy_paths_still_use_the_same_types() {
    use rsu_platform::{audio_pw, evdev};
    let _: fn() -> std::io::Result<evdev::EvdevInput> = input::start;
    let _: fn() -> std::io::Result<input::Input> = evdev::start;
    let _: evdev::CursorSample = input::CursorSample::default();
    let _: audio_pw::PwOptions = audio::OutputOptions { sample_rate: 48000, channels: 2, quantum: 64 };
    type Fill = fn(&mut [f32], audio_pw::CycleTime);
    let _: fn(audio_pw::PwOptions, Fill) -> Result<audio_pw::PwOutput, String> = audio::start::<Fill>;
}
