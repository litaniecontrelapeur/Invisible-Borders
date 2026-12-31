use super::{Bool, DwmGetWindowAttribute, DwmSetWindowAttribute, Handle, Hwnd, Point};
use std::mem::size_of;

pub const NONE: u32 = 0xFFFF_FFFE;
pub const DEFAULT: u32 = 0xFFFF_FFFF;
const BORDER: u32 = 34;
const FRAME_BOUNDS: u32 = 9;
const CLOAKED: u32 = 14;
const FRAME_THICKNESS: u32 = 37;

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
extern "system" {
    fn IsWindowVisible(hwnd: Hwnd) -> Bool;
    fn IsIconic(hwnd: Hwnd) -> Bool;
    fn IsZoomed(hwnd: Hwnd) -> Bool;
    fn WindowFromPoint(point: Point) -> Hwnd;
    fn GetDC(hwnd: Hwnd) -> Handle;
    fn ReleaseDC(hwnd: Hwnd, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetPixel(dc: Handle, x: i32, y: i32) -> u32;
}

unsafe fn attribute<T: Default>(hwnd: Hwnd, id: u32) -> Option<T> {
    let mut value = T::default();
    let hr = DwmGetWindowAttribute(hwnd, id, (&mut value as *mut T).cast(), size_of::<T>() as u32);
    (hr >= 0).then_some(value)
}

pub unsafe fn get_border(hwnd: Hwnd) -> Option<u32> {
    attribute(hwnd, BORDER)
}

pub unsafe fn set_border(hwnd: Hwnd, color: u32) -> bool {
    DwmSetWindowAttribute(hwnd, BORDER, (&color as *const u32).cast(), 4) >= 0
}

// DWM exposes the frame geometry even when the color is write-only. Sample
// only the outer edge. Never save a screenshot or read the client area.
pub unsafe fn visible_color(hwnd: Hwnd) -> Option<u32> {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 ||
        attribute::<u32>(hwnd, CLOAKED)? != 0 {
        return None;
    }
    let rect = attribute::<Rect>(hwnd, FRAME_BOUNDS)?;
    let thickness = attribute::<u32>(hwnd, FRAME_THICKNESS)? as i32;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if thickness <= 0 || width <= 2 * thickness || height <= 2 * thickness {
        return None;
    }
    let x = rect.left + width / 2;
    let y = rect.top + height / 2;
    let inset = thickness / 2;
    let points = [
        Point { x: rect.left + inset, y },
        Point { x: rect.right - 1 - inset, y },
        Point { x, y: rect.top + inset },
        Point { x, y: rect.bottom - 1 - inset },
    ];
    // An overlap, off-screen edge or transparent window makes the sample unsafe.
    if points.iter().any(|&pt| super::GetAncestor(WindowFromPoint(pt), 2) != hwnd) {
        return None;
    }
    let dc = GetDC(0);
    if dc == 0 { return None; }
    let colors = points.map(|pt| GetPixel(dc, pt.x, pt.y));
    ReleaseDC(0, dc);
    frame_color(colors)
}

fn frame_color(colors: [u32; 4]) -> Option<u32> {
    if colors.contains(&u32::MAX) { return None; }
    // A solid custom DWM color is consistent across all four sides. Windows'
    // default frame often includes translucent pixels and varies by edge.
    if colors.iter().all(|&color| color == colors[0]) {
        Some(colors[0])
    } else {
        Some(DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_border_retains_its_exact_color() {
        assert_eq!(frame_color([0x00ff00; 4]), Some(0x00ff00));
        assert_eq!(frame_color([0x3322ed; 4]), Some(0x3322ed));
    }

    #[test]
    fn translucent_frame_uses_system_default() {
        assert_eq!(frame_color([0x222222, 0x222222, 0x333333, 0x111111]), Some(DEFAULT));
    }

    #[test]
    fn missing_pixel_defers_the_change() {
        assert_eq!(frame_color([0x00ff00, u32::MAX, 0x00ff00, 0x00ff00]), None);
    }
}
