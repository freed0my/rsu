//! Foreground only. No hooks, input sink, or suppression of normal UI messages.
use super::*;
use rsu_rt::{clock::now_ns, seqlock, spsc};
use std::{
    ptr::null_mut,
    sync::{atomic::Ordering, mpsc, Arc},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::*, WindowsAndMessaging::*},
};

pub(super) struct Worker(usize, Option<thread::JoinHandle<()>>);
impl Drop for Worker {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.0 as HWND, WM_APP, 0, 0);
        }
        if let Some(t) = self.1.take() {
            let _ = t.join();
        }
    }
}
impl Input {
    pub fn set_relative_bounds(&self, w: u32, h: u32) {
        unsafe {
            PostMessageW(self._worker.0 as HWND, WM_APP + 2, w as usize, h as isize);
        }
    }
    pub fn set_focus(&self, f: bool) {
        self.focused.store(f, Ordering::Release);
        if !f {
            unsafe {
                PostMessageW(self._worker.0 as HWND, WM_APP + 1, 0, 0);
            }
        }
    }
}
#[derive(Default)]
struct Relative {
    size: (i32, i32),
    pos: Option<(i32, i32)>,
}
impl Relative {
    fn advance(&mut self, dx: i32, dy: i32) -> Option<(i32, i32)> {
        let (w, h) = self.size;
        if w <= 0 || h <= 0 || (dx == 0 && dy == 0) {
            return None;
        }
        let (x, y) = self.pos.unwrap_or((w / 2, h / 2));
        self.pos = Some((x.saturating_add(dx).clamp(0, w - 1), y.saturating_add(dy).clamp(0, h - 1)));
        self.pos
    }
}
struct Sink {
    relative: Relative,
    tx: spsc::Producer<InputEvent>,
    latest: seqlock::Writer<CursorSample>,
    stats: Arc<Stats>,
    down: [bool; 512],
}
impl Sink {
    fn send(&mut self, e: InputEvent) -> bool {
        if self.tx.push(e).is_err() {
            self.stats.queue_overflows.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        true
    }
    fn key(&mut self, code: u16, pressed: bool, t_ns: u64) {
        let k = code as usize;
        if k >= self.down.len() || self.down[k] == pressed {
            return;
        }
        if self.send(InputEvent { t_ns, kind: InputKind::Key, dev: u8::from(k >= 256), pressed, code, x: 0, y: 0 }) {
            self.down[k] = pressed;
        }
    }
    fn packet(&mut self, p: &RAWINPUT, t: u64) {
        unsafe {
            match p.header.dwType {
                RIM_TYPEKEYBOARD => {
                    let k = p.data.keyboard;
                    if k.VKey == 255 || k.MakeCode > 127 || k.Flags as u32 & RI_KEY_E1 != 0 {
                        return;
                    }
                    let ext = (k.Flags as u32 & RI_KEY_E0 != 0) as isize;
                    if let Some(code) = crate::window::scancode::key_code(((k.MakeCode as isize) | (ext << 8)) << 16) {
                        self.key(code as u16, k.Flags as u32 & RI_KEY_BREAK == 0, t);
                    }
                }
                RIM_TYPEMOUSE => {
                    let m = p.data.mouse;
                    if m.usFlags & MOUSE_MOVE_ABSOLUTE != 0 {
                        let (x, y) = (m.lLastX, m.lLastY);
                        self.latest.write(CursorSample { t_ns: t, x, y, dev: 1 });
                        self.send(InputEvent {
                            t_ns: t,
                            kind: InputKind::Motion,
                            dev: 1,
                            pressed: false,
                            code: 0,
                            x,
                            y,
                        });
                        self.relative.pos = None;
                    } else if let Some((x, y)) = self.relative.advance(m.lLastX, m.lLastY) {
                        self.latest.write(CursorSample { t_ns: t, x, y, dev: 2 });
                        self.send(InputEvent {
                            t_ns: t,
                            kind: InputKind::Motion,
                            dev: 2,
                            pressed: false,
                            code: 0,
                            x,
                            y,
                        });
                    }
                    let flags = m.Anonymous.Anonymous.usButtonFlags;
                    for j in 0..5 {
                        if flags & (1 << (2 * j)) != 0 {
                            self.key(0x110 + j, true, t);
                        }
                        if flags & (2 << (2 * j)) != 0 {
                            self.key(0x110 + j, false, t);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
#[test]
fn relative_motion() {
    let (tx, mut rx) = spsc::channel(16384);
    let (latest, reader) = seqlock::channel(CursorSample::default());
    let mut s = Sink {
        relative: Relative { size: (1280, 720), pos: None },
        tx,
        latest,
        stats: Arc::default(),
        down: [false; 512],
    };
    let mut p = RAWINPUT::default();
    p.header.dwType = RIM_TYPEMOUSE;
    p.data.mouse = RAWMOUSE { lLastX: -7, lLastY: 12, ..Default::default() };
    s.packet(&p, 10);
    let e = rx.pop().expect("missing relative movement");
    assert_eq!((e.dev, e.x, e.y), (2, 633, 372));
    p.data.mouse.lLastX = i32::MAX;
    p.data.mouse.lLastY = i32::MIN;
    s.packet(&p, 11);
    assert_eq!((reader.read().x, reader.read().y), (1279, 0));
}
#[test]
fn packets() {
    let (tx, mut rx) = spsc::channel(16384);
    let (latest, reader) = seqlock::channel(CursorSample::default());
    let mut s = Sink { relative: Relative::default(), tx, latest, stats: Arc::default(), down: [false; 512] };
    let mut p = RAWINPUT::default();
    p.header.dwType = RIM_TYPEKEYBOARD;
    p.data.keyboard.MakeCode = 0x2c;
    s.packet(&p, 1);
    s.packet(&p, 2);
    p.data.keyboard.Flags = 1;
    s.packet(&p, 3);
    let press = rx.pop().unwrap();
    assert!(press.pressed && press.code == 44);
    assert!(!rx.pop().unwrap().pressed);
    assert!(rx.is_empty());
    p.header.dwType = RIM_TYPEMOUSE;
    p.data.mouse = RAWMOUSE { usFlags: MOUSE_MOVE_ABSOLUTE, ..Default::default() };
    for x in 1..=8000 {
        p.data.mouse.lLastX = x;
        s.packet(&p, x as u64);
    }
    assert_eq!(reader.read().x, 8000);
    for x in 1..=8000 {
        assert_eq!(rx.pop().unwrap().x, x);
    }
    p.data.mouse = RAWMOUSE::default();
    p.data.mouse.Anonymous.Anonymous.usButtonFlags = 3;
    s.packet(&p, 9000);
    assert!(rx.pop().unwrap().pressed);
    assert!(!rx.pop().unwrap().pressed);
    assert!(rx.is_empty());
}
/// Owner is compared by value only. Relative movement requires explicit client bounds.
pub fn start(owner: usize) -> Result<Input, String> {
    let (tx, events) = spsc::channel(16384);
    let (writer, latest) = seqlock::channel(CursorSample::default());
    let stats = Arc::new(Stats::default());
    let focused = Arc::new(AtomicBool::new(false));
    let active = focused.clone();
    let mut sink = Sink { relative: Relative::default(), tx, latest: writer, stats: stats.clone(), down: [false; 512] };
    let (ready, rx) = mpsc::sync_channel(1);
    let thread = thread::Builder::new()
        .name("raw-input".into())
        .spawn(move || unsafe {
            let h = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                null_mut(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if h.is_null() {
                let _ = ready.send(Err(std::io::Error::last_os_error().to_string()));
                return;
            }
            let mut regs =
                [2, 6].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: 0, hwndTarget: h });
            let size = size_of::<RAWINPUTDEVICE>() as u32;
            if RegisterRawInputDevices(regs.as_ptr(), 2, size) == 0 {
                let _ = ready.send(Err(std::io::Error::last_os_error().to_string()));
                DestroyWindow(h);
                return;
            }
            let mmcss = rsu_rt::thread::Mmcss::enter(rsu_rt::thread::Task::Input);
            sink.stats.realtime.store(mmcss.is_some(), Ordering::Release);
            if ready.send(Ok(h as usize)).is_ok() {
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    if msg.message == WM_APP {
                        break;
                    }
                    if msg.message == WM_APP + 1 {
                        sink.down.fill(false);
                        sink.relative.pos = None;
                        sink.latest.write(CursorSample::default());
                        continue;
                    }
                    if msg.message == WM_APP + 2 {
                        sink.relative.size = (msg.wParam as i32, msg.lParam as i32);
                        sink.relative.pos = None;
                        sink.latest.write(CursorSample::default());
                        continue;
                    }
                    if msg.message == WM_INPUT
                        && msg.wParam == 0
                        && active.load(Ordering::Acquire)
                        && owner != 0
                        && GetForegroundWindow() as usize == owner
                    {
                        let t = now_ns();
                        let mut raw = RAWINPUT::default();
                        let mut n = size_of::<RAWINPUT>() as u32;
                        let got = GetRawInputData(
                            msg.lParam as _,
                            RID_INPUT,
                            (&mut raw as *mut RAWINPUT).cast(),
                            &mut n,
                            size_of::<RAWINPUTHEADER>() as u32,
                        );
                        if got != u32::MAX && got >= size_of::<RAWINPUTHEADER>() as u32 {
                            sink.packet(&raw, t);
                        } else {
                            sink.stats.kernel_drops.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    DispatchMessageW(&msg);
                }
            }
            for d in &mut regs {
                d.dwFlags = RIDEV_REMOVE;
                d.hwndTarget = null_mut();
            }
            RegisterRawInputDevices(regs.as_ptr(), 2, size);
            DestroyWindow(h);
        })
        .map_err(|e| e.to_string())?;
    let hwnd = rx.recv().map_err(|_| "raw input worker exited")??;
    let devices = vec![
        DeviceInfo { name: "Raw Input keyboard".into(), kind: DeviceKind::Keyboard, x_range: (0, 0), y_range: (0, 0) },
        DeviceInfo {
            name: "Raw Input absolute pointer".into(),
            kind: DeviceKind::AbsPointer,
            x_range: (0, 65535),
            y_range: (0, 65535),
        },
        DeviceInfo {
            name: "Raw Input relative (client pixels)".into(),
            kind: DeviceKind::AbsPointer,
            x_range: (0, 0),
            y_range: (0, 0),
        },
    ];
    Ok(Input { _worker: Worker(hwnd, Some(thread)), events, latest, devices, stats, focused })
}
