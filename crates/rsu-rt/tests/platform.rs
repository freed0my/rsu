use rsu_rt::{clock, thread};

#[cfg(target_os = "linux")]
#[path = "../src/portable_clock.rs"]
mod portable;

#[cfg(target_os = "linux")]
#[test]
fn portable_clock_contract_on_linux() {
    deadlines(portable::now_ns, portable::sleep_until_ns, portable::sleep_until_precise);
}

fn deadlines(now: fn() -> u64, sleep: fn(u64), precise: fn(u64, u64)) {
    let before = now();
    let other = std::thread::spawn(now).join().unwrap();
    assert!(before <= other && other <= now());
    let deadline = now() + 1_000_000;
    sleep(deadline);
    assert!(now() >= deadline);
    precise(before, 0);
    let deadline = now() + 500_000;
    precise(deadline, 50_000);
    assert!(now() >= deadline);
}

#[test]
fn shared_clock_and_absolute_deadlines() {
    deadlines(clock::now_ns, clock::sleep_until_ns, clock::sleep_until_precise);
}

#[cfg(target_os = "linux")]
#[test]
fn linux_keeps_device_time_domain() {
    let before = clock::now_ns();
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: ts is writable for the duration of the call.
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) }, 0);
    let device_time = ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64;
    assert!(before <= device_time && device_time <= clock::now_ns());
}

#[test]
fn invalid_priority_never_reports_success() {
    assert!(thread::set_realtime(0).is_err());
}
