use crate::{
    activity,
    chrome::{BUTTON, EDGE, TITLE_HEIGHT},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{fs, io, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONULL,
        MONITOR_DEFAULTTOPRIMARY,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

fn path() -> std::path::PathBuf {
    activity::logs().join("panel-position.txt")
}
fn parse(s: &str) -> Option<(i32, i32)> {
    let (x, y) = s.trim().split_once(' ')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}
fn fit(work: RECT, size: (i32, i32), saved: Option<(i32, i32)>) -> (i32, i32) {
    let x_max = (work.right - size.0).max(work.left);
    let y_max = (work.bottom - size.1).max(work.top);
    match saved {
        Some((x, y)) => (x.clamp(work.left, x_max), y.clamp(work.top, y_max)),
        None => (
            work.left + (x_max - work.left) / 2,
            work.top + (y_max - work.top) / 2,
        ),
    }
}
unsafe fn place(hwnd: HWND) {
    let mut saved = fs::read_to_string(path()).ok().and_then(|s| parse(&s));
    let mut monitor = saved
        .map(|(x, y)| MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL))
        .unwrap_or(null_mut());
    if monitor.is_null() {
        saved = None;
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        monitor = MonitorFromPoint(point, MONITOR_DEFAULTTOPRIMARY);
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return;
    }
    // A monitor change can resize the window synchronously via WM_DPICHANGED.
    for _ in 0..2 {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let (x, y) = fit(
            info.rcWork,
            (rect.right - rect.left, rect.bottom - rect.top),
            saved,
        );
        if (rect.left, rect.top) == (x, y) {
            break;
        }
        SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}
fn caption(x: f32, y: f32, width: f32) -> bool {
    (EDGE..TITLE_HEIGHT).contains(&y) && (EDGE..width - 2. * BUTTON).contains(&x)
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let mut point = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            let mut rect = RECT::default();
            if ScreenToClient(hwnd, &mut point) != 0 && GetClientRect(hwnd, &mut rect) != 0 {
                let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
                if caption(
                    point.x as f32 / scale,
                    point.y as f32 / scale,
                    rect.right as f32 / scale,
                ) {
                    return HTCAPTION as LRESULT;
                }
            }
        }
        WM_NCLBUTTONDBLCLK if w == HTCAPTION as usize => return 0,
        WM_SYSCOMMAND if w & 0xfff0 == SC_MAXIMIZE as usize => return 0,
        WM_EXITSIZEMOVE if IsIconic(hwnd) == 0 && IsZoomed(hwnd) == 0 => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                if let Err(e) = fs::write(path(), format!("{} {}", rect.left, rect.top)) {
                    activity::log(&format!("Could not save panel position: {e}"));
                }
            }
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(procedure), id);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}
pub fn install(cc: &eframe::CreationContext<'_>) -> io::Result<()> {
    let RawWindowHandle::Win32(window) = cc.window_handle().map_err(io::Error::other)?.as_raw()
    else {
        return Ok(());
    };
    let hwnd = window.hwnd.get() as HWND;
    unsafe {
        place(hwnd);
        if SetWindowSubclass(hwnd, Some(procedure), 1, 0) == 0 {
            return Err(io::Error::other("Cannot initialize panel title bar"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn position_on_left_monitor() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        assert_eq!(fit(work, (920, 380), None), (-1420, 330));
        assert_eq!(fit(work, (920, 380), parse("-1800 27")), (-1800, 27));
        assert_eq!(fit(work, (920, 380), Some((-5, 999))), (-920, 660));
        assert_eq!(fit(work, (2000, 1100), None), (-1920, 0));
        assert_eq!(parse("invalid"), None);
    }
    #[test]
    fn native_drag_excludes_edges_and_buttons() {
        assert!(caption(635., 12., 740.));
        assert!(!caption(652., 12., 740.));
        assert!(!caption(730., 12., 740.));
        assert!(!caption(50., 2., 740.));
        assert!(!caption(50., 50., 740.));
    }
}
