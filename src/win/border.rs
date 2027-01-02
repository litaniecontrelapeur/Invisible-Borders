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

unsafe fn geometry(hwnd: Hwnd) -> Option<(Rect, i32)> {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 ||
        attribute::<u32>(hwnd, CLOAKED)? != 0 {
        return None;
    }
    let rect = attribute::<Rect>(hwnd, FRAME_BOUNDS)?;
    let thickness = attribute::<u32>(hwnd, FRAME_THICKNESS)? as i32;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if !(0..=16).contains(&thickness) || width <= 2 * thickness || height <= 2 * thickness {
        return None;
    }
    Some((rect, thickness))
}

pub unsafe fn visible_color(hwnd: Hwnd) -> Option<u32> {
    let (rect, thickness) = geometry(hwnd)?;
    if thickness == 0 { return None; }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let x = rect.left + width / 2;
    let y = rect.top + height / 2;
    let inset = thickness / 2;
    let points = [
        Point { x: rect.left + inset, y },
        Point { x: rect.right - 1 - inset, y },
        Point { x, y: rect.top + inset },
        Point { x, y: rect.bottom - 1 - inset },
    ];
    frame_color(pixels(hwnd, points)?)
}

unsafe fn pixels<const N: usize>(hwnd: Hwnd, points: [Point; N]) -> Option<[u32; N]> {
    // An overlap, off-screen edge or transparent window makes the sample unsafe.
    if points.iter().any(|&pt| super::GetAncestor(WindowFromPoint(pt), 2) != hwnd) {
        return None;
    }
    screen_pixels(points)
}

// XAML hit testing can return the window behind Open With even inside
// its visible title area. Only sample the active dialog, away from corners.
pub unsafe fn dialog_surface(hwnd: Hwnd) -> Option<u32> {
    if super::GetForegroundWindow() != hwnd { return None; }
    let (rect, thickness) = geometry(hwnd)?;
    let x = (rect.left + rect.right) / 2;
    let y = rect.top + thickness.max(1) + 1;
    if rect.right - rect.left < 120 || y + 2 >= rect.bottom { return None; }
    let points = std::array::from_fn::<_, 6, _>(|i| Point {
        x: x + (i as i32 % 3 - 1) * 24,
        y: y + (i as i32 / 3) * 2,
    });
    let colors = screen_pixels(points)?;
    if super::GetForegroundWindow() != hwnd { return None; }
    uniform_surface(colors)
}

fn uniform_surface(colors: [u32; 6]) -> Option<u32> {
    let center = colors[1];
    colors.iter().all(|&c| [0, 8, 16].into_iter().all(|shift| {
        ((c >> shift) & 255u32).abs_diff((center >> shift) & 255) <= 3
    })).then_some(center)
}

unsafe fn screen_pixels<const N: usize>(points: [Point; N]) -> Option<[u32; N]> {
    let dc = GetDC(0);
    if dc == 0 { return None; }
    let colors = points.map(|pt| GetPixel(dc, pt.x, pt.y));
    ReleaseDC(0, dc);
    (!colors.contains(&u32::MAX)).then_some(colors)
}

// Probe on a later event, after DWM has had time to compose the hidden frame.
pub unsafe fn top_match(hwnd: Hwnd, previous: u32) -> Option<u32> {
    let (rect, thickness) = geometry(hwnd)?;
    let width = rect.right - rect.left;
    let depth = thickness.max(1);
    if width < 120 || rect.bottom - rect.top < depth + 8 { return None; }
    let points = std::array::from_fn::<_, 9, _>(|i| Point {
        x: rect.left + width * (3 + (i % 3) as i32) / 8,
        y: rect.top + [0, depth, depth + 2][i / 3],
    });
    Some(match_line(pixels(hwnd, points)?, previous))
}

fn match_line(samples: [u32; 9], previous: u32) -> u32 {
    let edge = samples[0];
    let bar = samples[3];
    if !samples[..3].iter().all(|&c| c == edge)
        || !samples[3..].iter().all(|&c| c == bar) {
        return NONE;
    }
    let brightness = |c: u32| (c & 255) * 30 + ((c >> 8) & 255) * 59 + (c >> 16) * 11;
    if edge == previous || brightness(edge).abs_diff(brightness(bar)) >= 9600 {
        bar
    } else {
        NONE
    }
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
    fn matches_contrasting_lines_and_keeps_a_successful_match() {
        for (edge, bar) in [(0xffffff, 0x242528), (0x101010, 0xeeeeee)] {
            let mut samples = [bar; 9];
            samples[..3].fill(edge);
            assert_eq!(match_line(samples, NONE), bar);
            assert_eq!(match_line([bar; 9], bar), bar);
            samples[5] ^= 1;
            assert_eq!(match_line(samples, NONE), NONE);
        }
        assert_eq!(match_line([0x222222; 9], NONE), NONE);
    }

    #[test]
    fn dialog_surface_accepts_minor_variation_but_rejects_content() {
        let mut colors = [0x323232; 6];
        colors[0] = 0x333333;
        assert_eq!(uniform_surface(colors), Some(0x323232));
        colors[5] = 0xffffff;
        assert_eq!(uniform_surface(colors), None);
    }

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
