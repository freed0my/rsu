//! Process-local time. Convert device timestamps to this epoch before use.
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[inline]
pub fn now_ns() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

#[cfg(all(test, windows))]
static TIMER_WAITS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(all(test, windows))]
#[test]
fn timer_path() {
    for _ in 0..3 {
        let d = now_ns() + 3_000_000;
        sleep_until_precise(d, 60_000);
        assert!(now_ns() >= d);
    }
    let n = TIMER_WAITS.load(std::sync::atomic::Ordering::Relaxed);
    eprintln!("high resolution waits={n}");
    if std::env::var_os("RSU_REQUIRE_HIRES").is_some() {
        assert!(n > 0);
    } else if std::env::var("RSU_HIRES").as_deref() == Ok("0") {
        assert_eq!(n, 0);
    }
}
#[cfg(windows)]
mod hires {
    use std::ptr::null;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        System::Threading::*,
    };
    struct Timer(HANDLE);
    impl Drop for Timer {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    thread_local! { static TIMER:std::cell::RefCell<Option<Timer>>=std::cell::RefCell::new(open()); }
    fn open() -> Option<Timer> {
        if std::env::var("RSU_HIRES").as_deref() == Ok("0") {
            return None;
        }
        let h = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
            )
        };
        if h.is_null() {
            eprintln!("high resolution timer unavailable: {}", std::io::Error::last_os_error());
            None
        } else {
            Some(Timer(h))
        }
    }
    pub fn wait(deadline: u64) -> bool {
        TIMER.with_borrow_mut(|slot| {
            let Some(timer) = slot.as_ref() else { return false };
            let ns = deadline.saturating_sub(super::now_ns()).min(1_000_000_000);
            if ns == 0 {
                return true;
            }
            // Negative relative intervals use 100 ns units. Recheck the monotonic deadline after each wait.
            let due = -(ns.div_ceil(100) as i64);
            let ok = unsafe {
                SetWaitableTimer(timer.0, &due, 0, None, null(), 0) != 0
                    && WaitForSingleObject(timer.0, ns.div_ceil(1_000_000) as u32 + 20) == WAIT_OBJECT_0
            };
            if !ok {
                *slot = None;
                return false;
            }
            #[cfg(test)]
            super::TIMER_WAITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            true
        })
    }
}

pub fn sleep_until_ns(deadline: u64) {
    while let Some(remaining) = deadline.checked_sub(now_ns()) {
        if remaining == 0 {
            break;
        }
        #[cfg(windows)]
        let remaining = if hires::wait(deadline) { continue } else { deadline.saturating_sub(now_ns()) };
        if remaining != 0 {
            std::thread::sleep(Duration::from_nanos(remaining));
        }
    }
}

#[cfg(test)]
#[test]
fn adaptive_deadline() {
    let mut pacer = Pacer::default();
    let mut start = 0;
    let mut wake = 0;
    for _ in 0..4 {
        let deadline = start + 4_000_000;
        pacer.wait_with(start, deadline, 60_000, |target| {
            wake = target;
            target + 150_000
        });
        start = deadline;
    }
    assert!(start - wake > 60_000, "wake margin stayed fixed at {}", start - wake);
}
#[derive(Default)]
struct Pacer {
    margin: Option<u64>,
    last: u64,
}
impl Pacer {
    fn wait_with(&mut self, now: u64, deadline: u64, initial: u64, wait: impl FnOnce(u64) -> u64) {
        if deadline <= now {
            return;
        }
        if deadline.saturating_sub(self.last) > 100_000_000 {
            self.margin = None;
        }
        self.last = deadline;
        // Limit busy waiting even when a loaded system wakes very late.
        let margin = self.margin.unwrap_or(initial).min(250_000).min((deadline - now) / 5);
        let target = deadline - margin;
        let late = wait(target).saturating_sub(target);
        if late > 2_000_000 {
            return;
        }
        let goal = late.saturating_add(10_000).clamp(15_000, 250_000);
        let old = self.margin.unwrap_or(initial).min(250_000);
        self.margin = Some(if goal > old { old + (goal - old).div_ceil(2) } else { old - (old - goal).div_ceil(32) });
    }
}
#[test]
fn bounded_and_recovers() {
    let mut p = Pacer::default();
    p.wait_with(0, 1_000_000, 60_000, |t| t + 8_000_000);
    assert_eq!(p.margin, None);
    for n in 1..16 {
        p.wait_with(n * 1_000_000, (n + 1) * 1_000_000, 60_000, |t| {
            assert!(t >= n * 1_000_000 + 800_000);
            t + 900_000
        });
    }
    assert!(p.margin.unwrap() <= 250_000);
    for n in 16..216 {
        p.wait_with(n * 1_000_000, (n + 1) * 1_000_000, 60_000, |t| t);
    }
    assert!(p.margin.unwrap() < 20_000);
    p.wait_with(500_000_000, 501_000_000, 60_000, |t| {
        assert_eq!(t, 500_940_000);
        t
    });
    p.wait_with(100, 99, 60_000, |_| panic!("expired deadline"));
}
thread_local! {
    static PACER: std::cell::RefCell<Option<Pacer>> = std::cell::RefCell::new({
        let enabled = match std::env::var("RSU_ADAPTIVE_PACING").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => cfg!(windows),
        };
        enabled.then(Pacer::default)
    });
}
pub fn sleep_until_precise(deadline: u64, spin_ns: u64) {
    PACER.with_borrow_mut(|state| match state {
        Some(pacer) if spin_ns != 0 => pacer.wait_with(now_ns(), deadline, spin_ns, |target| {
            sleep_until_ns(target);
            now_ns()
        }),
        _ => sleep_until_ns(deadline.saturating_sub(spin_ns)),
    });
    while now_ns() < deadline {
        std::hint::spin_loop();
    }
}
