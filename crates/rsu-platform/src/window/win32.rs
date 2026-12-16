//! One UI window per thread. Keep the HWND alive until Vulkan has dropped its surface.
use super::{scancode::key_code, FrameFeedback, NativeSurface, WinEvent, WindowOptions};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Power::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

thread_local! {
    static EVENTS: RefCell<Vec<WinEvent>> = RefCell::new(Vec::with_capacity(256));
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
}
fn emit(e: WinEvent) {
    EVENTS.with_borrow_mut(|q| q.push(e));
}
fn text(unit: u16) {
    if (0xd800..=0xdbff).contains(&unit) {
        HIGH.set(unit);
        return;
    }
    let hi = HIGH.replace(0);
    let scalar = if (0xdc00..=0xdfff).contains(&unit) && hi != 0 {
        0x10000 + ((hi as u32 - 0xd800) << 10) + (unit as u32 - 0xdc00)
    } else {
        unit as u32
    };
    if let Some(c) = char::from_u32(scalar).filter(|c| !c.is_control()) {
        emit(WinEvent::Text(c));
    }
}
// Never hold a queue borrow across Win32 calls: dispatch can re-enter synchronously.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE=>emit(WinEvent::CloseRequested),
        WM_SIZE=>emit(WinEvent::Resized(lp as u16 as u32,(lp>>16) as u16 as u32)),
        WM_SETFOCUS=>emit(WinEvent::Focus(true)),
        WM_KILLFOCUS=>{HIGH.set(0);emit(WinEvent::Focus(false));},
        WM_KEYDOWN|WM_KEYUP|WM_SYSKEYDOWN|WM_SYSKEYUP=>{
            let pressed=matches!(msg,WM_KEYDOWN|WM_SYSKEYDOWN);
            if !pressed || lp & (1<<30)==0 {
                if let Some(code)=key_code(lp){emit(WinEvent::Key{code,pressed});}
            }
            if matches!(msg,WM_SYSKEYDOWN|WM_SYSKEYUP){return DefWindowProcW(hwnd,msg,wp,lp);}
        }
        WM_CHAR=>text(wp as u16),
        WM_MOUSEMOVE=>{
            if !TRACKING.get(){
                let mut t=TRACKMOUSEEVENT{cbSize:size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:hwnd,dwHoverTime:0};
                TRACKING.set(TrackMouseEvent(&mut t)!=0);
            }
            emit(WinEvent::PointerMotion{x:lp as i16 as f32,y:(lp>>16) as i16 as f32,time_ms:GetMessageTime() as u32});
        }
        0x02a3 /* WM_MOUSELEAVE */=>{TRACKING.set(false);emit(WinEvent::PointerLeave);}
        WM_LBUTTONDOWN|WM_LBUTTONUP|WM_RBUTTONDOWN|WM_RBUTTONUP=>{
            let pressed=matches!(msg,WM_LBUTTONDOWN|WM_RBUTTONDOWN);
            if pressed{SetCapture(hwnd);}else if wp & 3==0{ReleaseCapture();}
            let left=matches!(msg,WM_LBUTTONDOWN|WM_LBUTTONUP);
            if left{emit(WinEvent::PointerButton{pressed});}
            emit(WinEvent::Key{code:if left{0x110}else{0x111},pressed});
        }
        WM_MOUSEWHEEL=>emit(WinEvent::Scroll(-((wp>>16) as i16 as f32)/120.0)),
        WM_SETCURSOR if lp as u16==HTCLIENT as u16=>{SetCursor(null_mut());return 1;}
        _=>return DefWindowProcW(hwnd,msg,wp,lp),
    }
    0
}

pub struct Window {
    hwnd: HWND,
    instance: HINSTANCE,
    idle: bool,
}
impl Window {
    pub fn open(opts: &WindowOptions) -> Result<Self, String> {
        let title: Vec<u16> = opts.title.encode_utf16().chain([0]).collect();
        let class = windows_sys::w!("rsu.win32");
        // SAFETY: class data and UTF-16 strings remain live through creation. No Rust pointers escape.
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(null_mut());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: class,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let (style, x, y, w, h) = if opts.fullscreen {
                (WS_POPUP, 0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
            } else {
                let mut rect = RECT { right: opts.size.0 as i32, bottom: opts.size.1 as i32, ..Default::default() };
                AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0);
                (WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, rect.right - rect.left, rect.bottom - rect.top)
            };
            EVENTS.with_borrow_mut(Vec::clear);
            TRACKING.set(false);
            HIGH.set(0);
            let hwnd = CreateWindowExW(
                0,
                class,
                title.as_ptr(),
                style,
                x,
                y,
                w,
                h,
                null_mut(),
                null_mut(),
                instance,
                null_mut(),
            );
            if hwnd.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            ShowWindow(hwnd, SW_SHOW);
            Ok(Self { hwnd, instance, idle: false })
        }
    }
    pub fn native(&self) -> NativeSurface {
        NativeSurface::Win32 { hinstance: self.instance, hwnd: self.hwnd }
    }
    pub fn size(&self) -> (u32, u32) {
        let mut r = RECT::default();
        // SAFETY: self owns the live handle and r is writable.
        unsafe {
            GetClientRect(self.hwnd, &mut r);
        }
        (r.right as u32, r.bottom as u32)
    }
    pub fn pump(&mut self, out: &mut Vec<WinEvent>) {
        let mut msg = MSG::default();
        // SAFETY: dispatch only messages retrieved on the window's owning thread.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    emit(WinEvent::CloseRequested);
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        EVENTS.with_borrow_mut(|q| out.append(q));
    }
    pub fn inhibit_idle(&mut self, on: bool) {
        if on != self.idle {
            // SAFETY: per-thread execution state, reverted on drop.
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | if on { ES_DISPLAY_REQUIRED } else { 0 });
            }
            self.idle = on;
        }
    }
    pub fn has_text(&self) -> bool {
        true
    }
    pub fn backend_name(&self) -> &'static str {
        "WIN32"
    }
    pub fn refresh_hz(&self) -> Option<f32> {
        None
    }
    pub fn request_feedback(&mut self, _tag: u64) -> bool {
        false
    }
    pub fn take_feedback(&mut self, _out: &mut Vec<FrameFeedback>) {}
}
impl Drop for Window {
    fn drop(&mut self) {
        self.inhibit_idle(false);
        // SAFETY: only owner, dropped on the creating thread.
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
