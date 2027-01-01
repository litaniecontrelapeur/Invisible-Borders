use crate::activity;
use std::{
    cell::RefCell,
    env, fs, io,
    process::{Child, Command},
    ptr::null_mut,
};
use windows_sys::core::BOOL;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
thread_local! {
    static PANEL:RefCell<Option<Child>>=const{RefCell::new(None)};
}
pub fn taskbar_enabled() -> bool {
    activity::logs().join("show-taskbar").is_file()
}
pub fn set_taskbar(frame: &eframe::Frame, show: bool) -> io::Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winapi::shared::wtypesbase::CLSCTX_INPROC_SERVER;
    use winapi::{
        um::{
            combaseapi::CoCreateInstance,
            shobjidl_core::{CLSID_TaskbarList, ITaskbarList},
        },
        Interface,
    };
    let path = activity::logs().join("show-taskbar");
    if show {
        fs::write(path, "enabled")?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    let RawWindowHandle::Win32(window) = frame
        .window_handle()
        .map_err(|_| io::Error::other("No window handle"))?
        .as_raw()
    else {
        return Ok(());
    };
    // winit initializes COM on this window thread. Release our interface on the same thread.
    let mut list: *mut ITaskbarList = null_mut();
    unsafe {
        let hr = CoCreateInstance(
            &CLSID_TaskbarList,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &ITaskbarList::uuidof(),
            (&mut list as *mut *mut ITaskbarList).cast(),
        );
        if hr >= 0 && !list.is_null() {
            let hwnd = window.hwnd.get() as _;
            let mut result = (*list).HrInit();
            if result >= 0 {
                result = if show {
                    (*list).AddTab(hwnd)
                } else {
                    (*list).DeleteTab(hwnd)
                };
            }
            (*list).Release();
            if result >= 0 {
                return Ok(());
            }
        }
    }
    Err(io::Error::other(
        "Preference saved. Reopen the dashboard to apply it.",
    ))
}

unsafe extern "system" fn panel_window(hwnd: HWND, data: LPARAM) -> BOOL {
    unsafe {
        let (pid, close) = *(data as *const (u32, bool));
        let mut actual = 0;
        GetWindowThreadProcessId(hwnd, &mut actual);
        if actual == pid && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
            if close {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else {
                if IsIconic(hwnd) != 0 {
                    ShowWindowAsync(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
            return 0;
        }
    }
    1
}
// The dashboard is a separate process, so WINEVENT_SKIPOWNPROCESS does not cover it.
pub fn owns_panel(pid: u32) -> bool {
    PANEL.with(|cell| {
        cell.try_borrow()
            .is_ok_and(|child| child.as_ref().is_some_and(|p| p.id() == pid))
    })
}
pub fn panel(close: bool) {
    let mut existing = None;
    PANEL.with(|cell| {
        let mut state = cell.borrow_mut();
        if let Some(child) = state
            .as_mut()
            .and_then(|c| matches!(c.try_wait(), Ok(None)).then_some(c))
        {
            existing = Some(child.id());
        } else if !close {
            match env::current_exe().and_then(|exe| Command::new(exe).arg("--panel").spawn()) {
                Ok(child) => *state = Some(child),
                Err(e) => activity::log(&format!("ERROR: Dashboard launch failed: {e}")),
            }
        }
    });
    if let Some(pid) = existing {
        let request = (pid, close);
        // EnumWindows calls synchronously and the request lives through the call.
        unsafe {
            EnumWindows(
                Some(panel_window),
                (&request as *const (u32, bool)) as LPARAM,
            );
        }
    }
}
