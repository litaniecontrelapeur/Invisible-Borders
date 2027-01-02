#![cfg_attr(windows, windows_subsystem = "windows")]

mod activity;
mod chrome;
mod dashboard;
mod icons;
mod placement;
mod theme;
mod tray;

// Independent implementation of a Windows 11 DWM border utility.
// Inspired by Bo0ii's Invisible Window Borders (Windhawk). No injected code.
// Win32 declarations are intentionally limited to the APIs used here.

const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_CHILD: u32 = 0x4000_0000;

const WS_POPUP: u32 = 0x8000_0000;

fn eligible_style(style: u32, dialog: bool, popups: bool) -> bool {
    if style & WS_CHILD != 0 { return false; }
    if dialog || style & WS_POPUP != 0 { return popups; }
    style & WS_THICKFRAME != 0 || style & WS_CAPTION == WS_CAPTION
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
fn main() {
    eprintln!("InvisibleBorders requires 64-bit Windows 11 (x64 or ARM64).");
}

#[cfg(all(windows, target_pointer_width = "64"))]
fn main() {
    if std::env::args_os().any(|a| a=="--panel") {
        if let Err(e)=dashboard::open(){activity::log(&format!("ERROR: {e}")); }
        return;
    }
    std::process::exit(win::run());
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod win {
    mod border;
    mod menu;
    mod startup;
    use super::eligible_style;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::null;
    use std::sync::atomic::{AtomicIsize, Ordering};

    type Hwnd = isize;
    type Handle = isize;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;
    type Bool = i32;
    type WindowProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;
    type EnumProc = unsafe extern "system" fn(Hwnd, Lparam) -> Bool;
    type EventProc = unsafe extern "system" fn(Handle, u32, Hwnd, i32, i32, u32, u32);

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point { x: i32, y: i32 }
    #[repr(C)]
    struct Msg { hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam, time: u32, pt: Point, lprivate: u32 }
    #[repr(C)]
    struct WndClass {
        style: u32, proc: Option<WindowProc>, cls_extra: i32, wnd_extra: i32,
        instance: Handle, icon: Handle, cursor: Handle, background: Handle,
        menu_name: *const u16, class_name: *const u16,
    }
    #[repr(C)]
    struct Guid { data1: u32, data2: u16, data3: u16, data4: [u8; 8] }
    #[repr(C)]
    struct NotifyIconData {
        size: u32, hwnd: Hwnd, id: u32, flags: u32, callback: u32, icon: Handle,
        tip: [u16; 128], state: u32, state_mask: u32, info: [u16; 256],
        timeout_or_version: u32, info_title: [u16; 64], info_flags: u32,
        guid: Guid, balloon_icon: Handle,
    }
    #[repr(C)]
    struct OsVersion { size: u32, major: u32, minor: u32, build: u32, platform: u32, csd: [u16; 128] }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClass) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32,
            x: i32, y: i32, width: i32, height: i32, parent: Hwnd, menu: Handle,
            instance: Handle, param: *const c_void) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Lresult;
        fn DestroyWindow(hwnd: Hwnd) -> Bool;
        fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> Bool;
        fn TranslateMessage(msg: *const Msg) -> Bool;
        fn DispatchMessageW(msg: *const Msg) -> Lresult;
        fn PostQuitMessage(code: i32);
        fn PostMessageW(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Bool;
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn FindWindowW(class: *const u16, name: *const u16) -> Hwnd;
        fn SendMessageTimeoutW(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam,
            flags: u32, timeout: u32, result: *mut usize) -> Lresult;
        fn EnumWindows(proc: Option<EnumProc>, data: Lparam) -> Bool;
        fn GetClassNameW(hwnd: Hwnd, name: *mut u16, capacity: i32) -> i32;
        fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn GetAncestor(hwnd: Hwnd, flag: u32) -> Hwnd;
        fn GetForegroundWindow() -> Hwnd;
        fn SetWinEventHook(min: u32, max: u32, module: Handle, proc: Option<EventProc>,
            pid: u32, tid: u32, flags: u32) -> Handle;
        fn UnhookWinEvent(hook: Handle) -> Bool;
        fn SetTimer(hwnd: Hwnd, id: usize, delay: u32, proc: *const c_void) -> usize;
        fn KillTimer(hwnd: Hwnd, id: usize) -> Bool;
        fn SetProcessDpiAwarenessContext(context: Handle) -> Bool;
        fn GetSystemMetrics(index: i32) -> i32;
        fn SystemParametersInfoW(action: u32, size: u32, data: *mut c_void, flags: u32) -> Bool;
        fn CreateIconFromResourceEx(bits: *const u8, size: u32, icon: Bool, version: u32,
            width: i32, height: i32, flags: u32) -> Handle;
        fn DestroyIcon(icon: Handle) -> Bool;
        fn CreatePopupMenu() -> Handle;
        fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> Bool;
        fn TrackPopupMenu(menu: Handle, flags: u32, x: i32, y: i32, reserved: i32,
            hwnd: Hwnd, rect: *const c_void) -> Bool;
        fn DestroyMenu(menu: Handle) -> Bool;
        fn GetCursorPos(pt: *mut Point) -> Bool;
        fn SetForegroundWindow(hwnd: Hwnd) -> Bool;
        fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: Handle, path: *const u16, name: *const u16, flags: u32,
            kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetCurrentProcessId() -> u32;
        fn CreateMutexW(attributes: *const c_void, owner: Bool, name: *const u16) -> Handle;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: Handle) -> Bool;
        fn OpenProcess(access: u32, inherit: Bool, pid: u32) -> Handle;
        fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
    }
    #[link(name = "dwmapi", kind = "raw-dylib")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: Hwnd, attribute: u32, value: *const c_void, bytes: u32) -> i32;
        fn DwmGetWindowAttribute(hwnd: Hwnd, attribute: u32, value: *mut c_void, bytes: u32) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" { fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconData) -> Bool; }
    #[link(name = "ntdll")]
    extern "system" { fn RtlGetVersion(info: *mut OsVersion) -> i32; }

    const CLASS: &str = "InvisibleBorders_Rust_Host_v1";
    const MUTEX: &str = "Local\\InvisibleBorders_Rust_v1";
    use border::{get_border, set_border, DEFAULT, NONE};
    const WM_NULL: u32 = 0;
    const WM_CLOSE: u32 = 0x0010;
    const WM_DESTROY: u32 = 0x0002;
    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_ENDSESSION: u32 = 0x0016;
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const WM_TIMER: u32 = 0x0113;
    const WM_THEMECHANGED: u32 = 0x031A;
    const WM_DWMCOLORIZATIONCOLORCHANGED: u32 = 0x0320;
    const WM_APP_EVENT: u32 = 0x8001;
    const WM_APP_TRAY: u32 = 0x8002;
    const WM_APP_RETRY_TRAY: u32 = 0x8003;
    const FOREGROUND: u32 = 0x0003;
    const MINIMIZE_START: u32 = 0x0016;
    const MINIMIZE_END: u32 = 0x0017;
    const OBJECT_CREATE: u32 = 0x8000;
    const OBJECT_DESTROY: u32 = 0x8001;
    const OBJECT_SHOW: u32 = 0x8002;
    const OBJECT_STATECHANGE: u32 = 0x800A;
    const OBJECT_LOCATIONCHANGE: u32 = 0x800B;
    const OBJECT_UNCLOAKED: u32 = 0x8018;
    const MOVESIZE_START: u32 = 0x000A;
    const MOVESIZE_END: u32 = 0x000B;
    const TIMER: usize = 1;
    const TRAY_TIMER: usize = 2;
    const RECONCILE_TIMER: usize = 3;
    const RECONCILE_MS: u32 = 1500;
    const RETRY_MS: [u64; 5] = [16, 48, 112, 224, 400];
    struct Retry { hwnd: Hwnd, start: Instant, step: usize }
    impl Retry {
        fn deadline(&self) -> Instant {
            self.start + Duration::from_millis(RETRY_MS[self.step])
        }
        fn advance(&mut self, now: Instant) -> bool {
            // Skip missed frames when the message loop was busy.
            while self.step < RETRY_MS.len() && self.deadline() <= now {
                self.step += 1;
            }
            self.step < RETRY_MS.len()
        }
    }
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const NIM_ADD: u32 = 0;
    const NIM_MODIFY: u32 = 1;
    const NIM_DELETE: u32 = 2;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_LBUTTONUP: u32 = 0x0202;
    const CMD_POPUPS: i32 = 6;
    const CMD_OPEN:i32=5;
    const WM_CONTROL:u32=0x8004;
    // Zero means unavailable. Bit zero marks a valid reply.
    pub fn control(command:usize)->Option<(bool,bool,bool,usize)> {
        unsafe {
            let host=FindWindowW(wide(CLASS).as_ptr(),null());
            let mut value=0;
            if host==0 || SendMessageTimeoutW(host,WM_CONTROL,command,0,2,1200,&mut value)==0 || value&1==0 {return None;}
            Some((value&2!=0,value&4!=0,value&8!=0,value>>4))
        }
    }
    const CMD_TOGGLE: i32 = 1;
    const CMD_REFRESH: i32 = 2;
    const CMD_EXIT: i32 = 3;
    const CMD_STARTUP: i32 = 4;
    const HKCU: Handle = 0x8000_0001u32 as i32 as Handle;

    static HOST: AtomicIsize = AtomicIsize::new(0);
    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::new());
        static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
        static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    }

    #[test]
    fn retry_skips_missed_frames_and_expires() {
        let start = Instant::now();
        let mut retry = Retry { hwnd: 1, start, step: 0 };
        assert_eq!(retry.deadline(), start + Duration::from_millis(16));
        assert!(retry.advance(start + Duration::from_millis(100)));
        assert_eq!(retry.deadline(), start + Duration::from_millis(112));
        assert!(!retry.advance(start + Duration::from_millis(400)));
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Identity { pid: u32, tid: u32 }
    #[derive(Clone, Copy)]
    struct Saved { identity: Identity, color: u32, sampled: bool, applied: u32 }

    #[derive(Default)]
    struct Motion {
        last: Option<(Hwnd, Instant)>,
        probe: Option<(Hwnd, Instant)>,
    }
    impl Motion {
        fn active(&self, hwnd: Hwnd, now: Instant) -> bool {
            self.last.is_some_and(|(h, t)| h == hwnd && now.duration_since(t) < Duration::from_millis(250))
        }
        fn update(&mut self, hwnd: Hwnd, now: Instant) -> bool {
            if self.last.is_some_and(|(h, t)| h == hwnd && now.duration_since(t) < Duration::from_millis(15)) {
                return false;
            }
            self.last = Some((hwnd, now));
            true
        }
        fn needs_probe(&mut self, hwnd: Hwnd, now: Instant) -> bool {
            if self.probe.is_some_and(|(h, t)| h == hwnd && now.duration_since(t) < Duration::from_millis(80)) {
                return false;
            }
            self.probe = Some((hwnd, now));
            true
        }
    }

    #[test]
    fn motion_coalesces_events_and_expires_without_an_end_event() {
        let mut motion = Motion::default();
        let start = Instant::now();
        assert!(motion.update(1, start));
        assert!(motion.needs_probe(1, start));
        assert!(!motion.needs_probe(1, start + Duration::from_millis(79)));
        assert!(motion.needs_probe(1, start + Duration::from_millis(80)));
        assert!(!motion.update(1, start + Duration::from_millis(5)));
        assert!(motion.update(1, start + Duration::from_millis(16)));
        assert!(motion.active(1, start + Duration::from_millis(255)));
        assert!(!motion.active(2, start + Duration::from_millis(255)));
        assert!(!motion.active(1, start + Duration::from_millis(266)));
    }

    struct State {
        enabled: bool,
        popups: bool,
        saved: HashMap<Hwnd, Saved>,
        pending: Vec<Retry>,
        motion: Motion,
        hooks: Vec<Handle>,
        timer: Option<Instant>,
        previous: Hwnd,
        tray_retries: u8,
    }
    impl State {
        fn new() -> Self {
            Self { enabled: true, popups: unsafe { startup::popups() }, saved: HashMap::new(), pending: Vec::new(),
                motion: Motion::default(), hooks: Vec::new(), timer: None, previous: 0, tray_retries: 0 }
        }
        // Return whether a later frame may still need correction.
        unsafe fn apply(&mut self, hwnd: Hwnd, transient: bool) -> bool {
            let Some(id) = eligible(hwnd, self.popups) else { return false; };
            if self.saved.get(&hwnd).map(|x| x.identity != id).unwrap_or(false) {
                self.saved.remove(&hwnd);
            }
            let current = get_border(hwnd);
            // Open With exposes a white strip when DWM hides the frame.
            // Match the surface directly, including on the first visible frame.
            if self.popups && class_is(hwnd, "Open With") {
                let Some(target) = border::dialog_surface(hwnd) else { return true; };
                if set_border(hwnd, target) {
                    let saved = self.saved.entry(hwnd).or_insert(Saved {
                        identity: id, color: current.unwrap_or(DEFAULT), sampled: false, applied: target,
                    });
                    saved.applied = target;
                }
                return true;
            }
            if let Some(saved) = self.saved.get_mut(&hwnd) {
                // Screen coordinates can lag the compositor during a drag.
                if saved.applied != NONE && self.motion.active(hwnd, Instant::now()) {
                    return false;
                }
                if current.is_none() || current == Some(saved.applied) {
                    let Some(target) = border::top_match(hwnd, saved.applied) else { return true; };
                    if transient {
                        // Do not discard a good match based on an animation frame.
                        if target == NONE { return true; }
                        if target == saved.applied { return false; }
                    } else if current.is_none() {
                        if let Some(color) = border::visible_color(hwnd) {
                            if color != DEFAULT && color != saved.applied {
                                saved.color = color;
                            }
                        }
                    }
                    if current != Some(target) && set_border(hwnd, target) {
                        saved.applied = target;
                    }
                    return saved.applied == NONE;
                }
                self.saved.remove(&hwnd);
            }
            let (color, sampled) = match current {
                Some(NONE) => {
                    // A hidden DWM frame can still leave a contrasting top pixel.
                    let target = border::top_match(hwnd, NONE).unwrap_or(NONE);
                    if target != NONE && set_border(hwnd, target) {
                        self.saved.insert(hwnd, Saved { identity: id, color: NONE, sampled: false, applied: target });
                    }
                    return true;
                }
                Some(color) => (color, false),
                None => {
                    let Some(color) = border::visible_color(hwnd) else { return true; };
                    (color, true)
                }
            };
            // A contrasting edge may already be visible on the first show.
            let applied = if color == DEFAULT {
                border::top_match(hwnd, NONE).unwrap_or(NONE)
            } else { NONE };
            if set_border(hwnd, applied) {
                self.saved.insert(hwnd, Saved { identity: id, color, sampled, applied });
            }
            true
        }
        unsafe fn queue_retry(&mut self, host: Hwnd, hwnd: Hwnd) {
            if self.pending.iter().any(|r| r.hwnd == hwnd) { return; }
            self.pending.push(Retry { hwnd, start: Instant::now(), step: 0 });
            self.arm(host);
        }
        unsafe fn arm(&mut self, host: Hwnd) {
            let Some(next) = self.pending.iter().map(Retry::deadline).min() else { return; };
            if self.timer.is_some_and(|due| due <= next) { return; }
            let delay = next.saturating_duration_since(Instant::now()).as_millis() + 1;
            if SetTimer(host, TIMER, delay as u32, null()) != 0 {
                self.timer = Some(next);
            } else {
                self.pending.clear();
                self.timer = None;
            }
        }
        unsafe fn on_change(&mut self, host: Hwnd, hwnd: Hwnd) {
            // Coalesce repeated notifications before the first scheduled check.
            if self.pending.iter().any(|r| r.hwnd == hwnd && r.step == 0)
                && self.saved.contains_key(&hwnd) { return; }
            let Some(id) = eligible(hwnd, self.popups) else { return; };
            if self.saved.get(&hwnd).is_some_and(|s| id != s.identity) {
                self.saved.remove(&hwnd);
            }
            if let Some(saved) = self.saved.get_mut(&hwnd) {
                // Reuse the last good color even while the frame is unobservable.
                let current = get_border(hwnd);
                if current != Some(saved.applied) {
                    if let Some(color) = current {
                        saved.color = color;
                        saved.sampled = false;
                    }
                    set_border(hwnd, saved.applied);
                }
            } else if !self.apply(hwnd, true) {
                return;
            }
            self.queue_retry(host, hwnd);
        }
        unsafe fn handle_event(&mut self, host: Hwnd, event: u32, hwnd: Hwnd) {
            if event == OBJECT_DESTROY {
                if self.motion.last.map(|m| m.0) == Some(hwnd) { self.motion = Motion::default(); }
                self.saved.remove(&hwnd);
                self.pending.retain(|r| r.hwnd != hwnd);
                if self.previous == hwnd { self.previous = 0; }
                return;
            }
            if !self.enabled { return; }
            if matches!(event, OBJECT_LOCATIONCHANGE | MOVESIZE_START | MOVESIZE_END) {
                let now = Instant::now();
                let first = !self.motion.active(hwnd, now);
                if !self.motion.update(hwnd, now) && event == OBJECT_LOCATIONCHANGE { return; }
                if let Some(saved) = self.saved.get_mut(&hwnd) {
                    if identity(hwnd) != Some(saved.identity) { return; }
                    // Some windows reset the frame on every position change.
                    // Reassert the cached color without sampling the desktop.
                    if saved.applied != NONE {
                        if let Some(color) = get_border(hwnd) {
                            if color != saved.applied && color != NONE {
                                saved.color = color;
                                saved.sampled = false;
                            }
                        }
                        set_border(hwnd, saved.applied);
                        if event == MOVESIZE_END { self.queue_retry(host, hwnd); }
                        return;
                    }
                }
                if event == OBJECT_LOCATIONCHANGE && !first {
                    if self.motion.needs_probe(hwnd, now) && !self.pending.iter().any(|r| r.hwnd == hwnd) {
                        self.apply(hwnd, true);
                    }
                    return;
                }
            }
            if event == FOREGROUND {
                let old = self.previous;
                self.previous = hwnd;
                if old != 0 && old != hwnd { self.on_change(host, old); }
            }
            self.on_change(host, hwnd);
        }
        unsafe fn reconcile(&mut self) {
            if !self.enabled { return; }
            self.saved.retain(|&h, s| identity(h) == Some(s.identity));
            // EnumWindows invokes the callback synchronously on this thread.
            EnumWindows(Some(apply_window), self as *mut State as Lparam);
        }
        unsafe fn refresh(&mut self, host: Hwnd) {
            if !self.enabled { return; }
            self.reconcile();
            let fg = GetForegroundWindow();
            self.previous = fg;
            if eligible(fg, self.popups).is_some() { self.queue_retry(host, fg); }
        }
        unsafe fn flush(&mut self, host: Hwnd) {
            KillTimer(host, TIMER);
            self.timer = None;
            if !self.enabled { return; }
            let now = Instant::now();
            for index in (0..self.pending.len()).rev() {
                let retry = &mut self.pending[index];
                if retry.deadline() > now { continue; }
                let hwnd = retry.hwnd;
                let more = retry.advance(now);
                if !self.apply(hwnd, more) || !more {
                    self.pending.swap_remove(index);
                }
            }
            self.arm(host);
        }
        unsafe fn restore(&mut self, host: Hwnd) {
            self.enabled = false;
            KillTimer(host, TIMER);
            KillTimer(host, RECONCILE_TIMER);
            self.timer = None;
            self.pending.clear();
            self.motion = Motion::default();
            self.previous = 0;
            self.restore_matching(|_| true);
        }
        unsafe fn restore_matching(&mut self, mut matches: impl FnMut(Hwnd) -> bool) {
            for (hwnd, saved) in self.saved.extract_if(|&h, _| matches(h)) {
                if identity(hwnd) != Some(saved.identity) { continue; }
                // Do not overwrite an explicit color another app has since set.
                if get_border(hwnd).is_some_and(|c| c != saved.applied) { continue; }
                if saved.sampled && border::visible_color(hwnd).is_some_and(|c| c != DEFAULT && c != saved.applied) {
                    continue;
                }
                set_border(hwnd, saved.color);
            }
        }
        unsafe fn shutdown(&mut self, host: Hwnd) {
            for hook in self.hooks.drain(..) { UnhookWinEvent(hook); }
            self.restore(host);
            KillTimer(host, TRAY_TIMER);
        }
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
    unsafe fn identity(hwnd: Hwnd) -> Option<Identity> {
        if hwnd == 0 { return None; }
        let mut pid = 0;
        let tid = GetWindowThreadProcessId(hwnd, &mut pid);
        if tid == 0 || pid == 0 { None } else { Some(Identity { pid, tid }) }
    }
    unsafe fn is_dialog(hwnd: Hwnd) -> bool {
        class_is(hwnd, "#32770") || class_is(hwnd, "Open With")
    }
    unsafe fn class_is(hwnd: Hwnd, expected: &str) -> bool {
        let mut name = [0u16; 32];
        let len = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32);
        len > 0 && name[..len as usize].iter().copied().eq(expected.encode_utf16())
    }
    unsafe fn eligible(hwnd: Hwnd, popups: bool) -> Option<Identity> {
        if hwnd == 0 || GetAncestor(hwnd, 2) != hwnd ||
            !eligible_style(GetWindowLongPtrW(hwnd, -16) as u32, is_dialog(hwnd), popups) { return None; }
        identity(hwnd).filter(|id| id.pid != GetCurrentProcessId() && !crate::tray::owns_panel(id.pid))
    }
    unsafe extern "system" fn apply_window(hwnd: Hwnd, data: Lparam) -> Bool {
        (*(data as *mut State)).apply(hwnd, false);
        1
    }
    unsafe extern "system" fn event_proc(_: Handle, event: u32, hwnd: Hwnd, object: i32, child: i32, _: u32, _: u32) {
        if hwnd == 0 || object != 0 || child != 0 { return; }
        // Pausing drains all tracked windows. Ignore the event stream until refresh on resume.
        if STATE.with(|s| s.try_borrow().is_ok_and(|state| !state.enabled)) { return; }
        if event == OBJECT_LOCATIONCHANGE && hwnd != GetForegroundWindow() { return; }
        let host = HOST.load(Ordering::Relaxed);
        if host != 0 && (event == OBJECT_DESTROY || eligible(hwnd, true).is_some()) {
            PostMessageW(host, WM_APP_EVENT, event as usize, hwnd);
        }
    }
    unsafe fn read_dword(path: &str, name: &str) -> Result<u32, i32> {
        let mut value = 0u32;
        let mut size = 4;
        let result = RegGetValueW(HKCU, wide(path).as_ptr(),
            wide(name).as_ptr(), 0x10, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut size);
        if result == 0 { Ok(value) } else { Err(result) }
    }
    unsafe fn light_theme(name: &str) -> bool {
        read_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", name).unwrap_or(1) != 0
    }
    unsafe fn high_contrast() -> bool {
        #[repr(C)]
        struct HighContrast { size: u32, flags: u32, scheme: *const u16 }
        let mut settings = HighContrast { size: size_of::<HighContrast>() as u32, flags: 0, scheme: null() };
        SystemParametersInfoW(0x42, settings.size, (&mut settings as *mut HighContrast).cast(), 0);
        settings.flags & 1 != 0
    }
    unsafe fn tray_icon() -> Handle {
        let bytes: &[u8] = if light_theme("SystemUsesLightTheme") {
            include_bytes!("tray-light.ico")
        } else {
            include_bytes!("tray-dark.ico")
        };
        // The ICO directory contains one entry per supported tray size.
        let size = GetSystemMetrics(49); // SM_CXSMICON
        let entry = bytes[6..].chunks_exact(16).take(bytes[4] as usize)
            .min_by_key(|entry| (entry[0] as i32 - size).abs()).unwrap();
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap());
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        CreateIconFromResourceEx(bytes[offset..].as_ptr(), length, 1, 0x30000, size, size, 0)
    }
    unsafe fn tray(host: Hwnd, action: u32, enabled: bool) -> bool {
        let mut data: NotifyIconData = zeroed();
        data.size = size_of::<NotifyIconData>() as u32;
        data.hwnd = host;
        data.id = 1;
        data.flags = 1 | 2 | 4; // NIF_MESSAGE, NIF_ICON, NIF_TIP
        data.callback = WM_APP_TRAY;
        if action == NIM_DELETE { return Shell_NotifyIconW(action, &mut data) != 0; }
        data.icon = tray_icon();
        if data.icon == 0 { return false; }
        let tip = if enabled { "Invisible Borders - active" } else { "Invisible Borders - paused" };
        for (slot, ch) in data.tip.iter_mut().zip(tip.encode_utf16()) { *slot = ch; }
        let success = Shell_NotifyIconW(action, &mut data) != 0;
        DestroyIcon(data.icon);
        success
    }
    unsafe fn try_tray(host: Hwnd) {
        let enabled = STATE.with(|s| s.borrow().enabled);
        if tray(host, NIM_ADD, enabled) || tray(host, NIM_MODIFY, enabled) {
            KillTimer(host, TRAY_TIMER);
            STATE.with(|s| s.borrow_mut().tray_retries = 0);
        } else {
            let retry = STATE.with(|s| {
                let mut s = s.borrow_mut();
                if s.tray_retries >= 15 { false } else { s.tray_retries += 1; true }
            });
            if retry { SetTimer(host, TRAY_TIMER, 2000, null()); }
            else { KillTimer(host, TRAY_TIMER); }
        }
    }
    unsafe fn popup(host: Hwnd) {
        let enabled = STATE.with(|s| s.borrow().enabled);
        let choice = menu::track(host, enabled);
        command(host,choice);
    }
    unsafe fn command(host:Hwnd,choice:i32) {
        use crate::activity::log;
        match choice {
            CMD_OPEN=>crate::tray::panel(false),
            CMD_TOGGLE => {
                STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    if s.enabled { s.restore(host); } else {
                        if SetTimer(host, RECONCILE_TIMER, RECONCILE_MS, null()) == 0 {
                            drop(s);
                            error("Could not resume border monitoring.");
                            return;
                        }
                        s.enabled = true;
                        s.refresh(host);
                    }
                });
                let enabled = STATE.with(|s| s.borrow().enabled);
                tray(host, NIM_MODIFY, enabled);
            }
            CMD_REFRESH => {STATE.with(|s| s.borrow_mut().refresh(host));}
            CMD_POPUPS => {
                STATE.with(|state| {
                    let mut s = state.borrow_mut();
                    if !startup::set_popups(!s.popups) {
                        drop(s);
                        error("Could not save the dialogs and popups setting.");
                        return;
                    }
                    s.popups = !s.popups;
                    if !s.popups {
                        s.restore_matching(|h| is_dialog(h) || GetWindowLongPtrW(h, -16) as u32 & super::WS_POPUP != 0);
                    }
                    s.refresh(host);
                });
            }
            CMD_STARTUP => {
                if !startup::toggle() { log("ERROR: Startup change failed");error("Could not change the sign-in startup setting."); }
            }
            CMD_EXIT => { PostMessageW(host, WM_CLOSE, 0, 0); }
            _ => {}
        }
    }
    unsafe extern "system" fn wnd_proc(host: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Lresult {
        match msg {
            WM_CONTROL if w<=6 => {
                if !STATE.with(|s|s.try_borrow_mut().is_ok()){return 0;}
                if w!=0 {command(host,w as i32);}
                STATE.with(|s|{
                    let state=s.borrow();
                    1 | ((state.enabled as isize)<<1) | ((startup::enabled() as isize)<<2) | ((state.popups as isize)<<3) | ((state.saved.len() as isize)<<4)
                })
            }
            menu::WM_MEASUREITEM => menu::measure(l),
            menu::WM_DRAWITEM => menu::draw(l),
            WM_APP_EVENT => { STATE.with(|s| { if let Ok(mut s) = s.try_borrow_mut() { s.handle_event(host, w as u32, l); } }); 0 }
            WM_TIMER if w == TIMER => { STATE.with(|s| { if let Ok(mut s) = s.try_borrow_mut() { s.flush(host); } }); 0 }
            WM_TIMER if w == RECONCILE_TIMER => {
                // DWM does not expose a universal event for border-color writes.
                // Repair changes that arrive without a foreground/show event.
                STATE.with(|s| { if let Ok(mut s) = s.try_borrow_mut() {
                    s.reconcile();
                }});
                0
            }
            WM_TIMER if w == TRAY_TIMER => { KillTimer(host, TRAY_TIMER); try_tray(host); 0 }
            WM_APP_RETRY_TRAY => { try_tray(host); 0 }
            WM_APP_TRAY if l as u32 == WM_LBUTTONUP => {crate::tray::panel(false);0}
            WM_APP_TRAY if l as u32 == WM_RBUTTONUP => {
                if !MENU_OPEN.with(|flag| flag.replace(true)) {
                    popup(host);
                    MENU_OPEN.with(|flag| flag.set(false));
                }
                0
            }
            WM_DWMCOLORIZATIONCOLORCHANGED | WM_THEMECHANGED | WM_SETTINGCHANGE => {
                if let Some(enabled) = STATE.with(|s| {
                    let mut state = s.try_borrow_mut().ok()?;
                    state.refresh(host);
                    Some(state.enabled)
                }) {
                    tray(host, NIM_MODIFY, enabled);
                }
                0
            }
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION if w != 0 => { DestroyWindow(host); 0 }
            WM_CLOSE => {
                // Synchronous Win32 calls can dispatch a close while DWM state is borrowed.
                if STATE.with(|s| s.try_borrow_mut().is_ok()) {
                    DestroyWindow(host);
                } else {
                    PostMessageW(host, WM_CLOSE, 0, 0);
                }
                0
            }
            WM_DESTROY => {
                crate::tray::panel(true);
                HOST.store(0, Ordering::Relaxed);
                STATE.with(|s| s.borrow_mut().shutdown(host));
                tray(host, NIM_DELETE, false);
                PostQuitMessage(0);
                0
            }
            _ => {
                let taskbar = TASKBAR_CREATED.with(Cell::get);
                if taskbar != 0 && msg == taskbar {
                    // Explorer restarted: restore the tray icon and refresh windows.
                    STATE.with(|s| { if let Ok(mut s) = s.try_borrow_mut() { s.tray_retries = 0; s.refresh(host); } });
                    PostMessageW(host, WM_APP_RETRY_TRAY, 0, 0);
                    0
                } else { DefWindowProcW(host, msg, w, l) }
            }
        }
    }
    unsafe fn error(message: &str) {
        MessageBoxW(0, wide(message).as_ptr(), wide("Invisible Borders").as_ptr(), 0x10);
    }
    unsafe fn stop() -> i32 {
        let host = FindWindowW(wide(CLASS).as_ptr(), null());
        if host == 0 { return 0; }
        let Some(id) = identity(host) else { return 1; };
        let proc = OpenProcess(0x0010_0000, 0, id.pid); // SYNCHRONIZE
        if proc == 0 { return 1; }
        let mut result = 0usize;
        let sent = SendMessageTimeoutW(host, WM_CLOSE, 0, 0, 2, 5000, &mut result);
        let waited = WaitForSingleObject(proc, 5000);
        CloseHandle(proc);
        if waited == 0 { 0 } else if sent == 0 { 2 } else { 1 }
    }
    unsafe fn run_inner() -> i32 {
        if std::env::args().any(|arg| arg == "--stop") { return stop(); }
        let mut version: OsVersion = zeroed();
        version.size = size_of::<OsVersion>() as u32;
        if RtlGetVersion(&mut version) < 0 || version.major < 10 || version.build < 22000 {
            error("Windows 11 (build 22000 or later) is required.");
            return 1;
        }
        let mutex = CreateMutexW(null(), 0, wide(MUTEX).as_ptr());
        let last = GetLastError();
        if mutex == 0 { error("Could not initialize single-instance protection."); return 1; }
        let background=std::env::args_os().any(|a|a=="--background");
        if last == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            if !background {control(CMD_OPEN as usize);}
            return 0;
        }
        SetProcessDpiAwarenessContext(-4); // Per-monitor v2
        let class_name = wide(CLASS);
        let instance = GetModuleHandleW(null());
        let wc = WndClass { style: 0, proc: Some(wnd_proc), cls_extra: 0, wnd_extra: 0,
            instance, icon: 0, cursor: 0, background: 0, menu_name: null(), class_name: class_name.as_ptr() };
        TASKBAR_CREATED.with(|m| m.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
        if RegisterClassW(&wc) == 0 { CloseHandle(mutex); error("Could not register the control window."); return 1; }
        // Invisible top-level window, not a message-only window: it receives
        // Explorer restart and theme broadcasts, but never appears on screen.
        let host = CreateWindowExW(0x80, class_name.as_ptr(), wide("Invisible Borders").as_ptr(),
            0x8000_0000, 0, 0, 0, 0, 0, 0, instance, null());
        if host == 0 { CloseHandle(mutex); error("Could not create the control window."); return 1; }
        HOST.store(host, Ordering::Relaxed);
        let mut ok = true;
        for event in [FOREGROUND, MINIMIZE_START, MINIMIZE_END, MOVESIZE_START, MOVESIZE_END,
                      OBJECT_CREATE, OBJECT_DESTROY, OBJECT_SHOW, OBJECT_STATECHANGE,
                      OBJECT_LOCATIONCHANGE, OBJECT_UNCLOAKED] {
            // WINEVENT_OUTOFCONTEXT (0) | WINEVENT_SKIPOWNPROCESS (2).
            let hook = SetWinEventHook(event, event, 0, Some(event_proc), 0, 0, 2);
            if hook == 0 { ok = false; break; }
            STATE.with(|s| s.borrow_mut().hooks.push(hook));
        }
        if !ok {
            DestroyWindow(host);
            CloseHandle(mutex);
            error("Could not register the required Windows events. No changes were applied.");
            return 1;
        }
        if SetTimer(host, RECONCILE_TIMER, RECONCILE_MS, null()) == 0 {
            DestroyWindow(host); CloseHandle(mutex);
            error("Could not start the fallback reconciliation timer."); return 1;
        }
        STATE.with(|s| s.borrow_mut().refresh(host));
        if !startup::initialize() {
            error("Could not enable startup at sign-in. Check the executable path and Windows startup settings.");
        }
        try_tray(host);
        let _=std::fs::create_dir_all(crate::activity::logs());
        if !background {crate::tray::panel(false);}
        let mut msg: Msg = zeroed();
        let exit = loop {
            let result = GetMessageW(&mut msg, 0, 0, 0);
            if result == 0 { break 0; }
            if result < 0 { DestroyWindow(host); break 1; }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        };
        CloseHandle(mutex);
        exit
    }
    pub fn run() -> i32 { unsafe { run_inner() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn resizable_window() { assert!(eligible_style(WS_THICKFRAME, false, false)); }
    #[test]
    fn dialogs_and_popups_are_opt_in() {
        for (style, dialog) in [(WS_POPUP, false), (WS_POPUP | WS_CAPTION, false), (WS_CAPTION, true)] {
            assert!(!eligible_style(style, dialog, false));
            assert!(eligible_style(style, dialog, true));
            assert!(!eligible_style(style | WS_CHILD, dialog, true));
        }
    }
    #[test] fn captioned_window() { assert!(eligible_style(WS_CAPTION, false, false)); }
    #[test] fn menu_without_frame() { assert!(!eligible_style(0x8000_0000, false, false)); }
    #[test] fn child_excluded() { assert!(!eligible_style(WS_CHILD | WS_CAPTION, false, false)); }
    #[test] fn partial_caption_excluded() { assert!(!eligible_style(0x0040_0000, false, false)); }
}
