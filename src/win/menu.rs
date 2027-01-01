use super::{wide, Bool, Handle, Hwnd, Point, CMD_EXIT, CMD_REFRESH, CMD_STARTUP, CMD_TOGGLE};
use std::cell::Cell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::null;

pub const WM_MEASUREITEM: u32 = 0x002c;
pub const WM_DRAWITEM: u32 = 0x002b;

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MeasureItem {
    kind: u32,
    control: u32,
    id: u32,
    width: u32,
    height: u32,
    data: usize,
}

#[repr(C)]
struct DrawItem {
    kind: u32,
    control: u32,
    id: u32,
    action: u32,
    state: u32,
    menu: Handle,
    dc: Handle,
    rect: Rect,
    data: usize,
}

#[repr(C)]
struct MenuInfo {
    size: u32,
    mask: u32,
    style: u32,
    max_height: u32,
    background: Handle,
    help_id: u32,
    data: usize,
}

#[repr(C)]
struct LogFont {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    options: [u8; 8],
    face: [u16; 32],
}

#[repr(C)]
struct NonClientMetrics {
    size: u32,
    dimensions: [i32; 5],
    caption: LogFont,
    small_caption_dimensions: [i32; 2],
    small_caption: LogFont,
    menu_dimensions: [i32; 2],
    menu: LogFont,
    status: LogFont,
    message: LogFont,
    padded_border: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> Bool;
    fn SystemParametersInfoForDpi(action: u32, size: u32, data: *mut c_void, flags: u32, dpi: u32) -> Bool;
    fn SetMenuInfo(menu: Handle, info: *const MenuInfo) -> Bool;
    fn GetDC(hwnd: Hwnd) -> Handle;
    fn ReleaseDC(hwnd: Hwnd, dc: Handle) -> i32;
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    fn DrawTextW(dc: Handle, text: *const u16, len: i32, rect: *mut Rect, flags: u32) -> i32;
    fn GetSysColor(index: i32) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontIndirectW(font: *const LogFont) -> Handle;
    fn CreateSolidBrush(color: u32) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> Bool;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, len: i32, size: *mut Point) -> Bool;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
}

#[derive(Clone, Copy)]
struct Style {
    font: Handle,
    background: Handle,
    foreground: u32,
    disabled: u32,
    selected: Handle,
    selected_text: u32,
    separator: Handle,
    width: u32,
    height: u32,
    padding: i32,
    enabled: bool,
    startup: bool,
}

thread_local! {
    static STYLE: Cell<Option<Style>> = const { Cell::new(None) };
}

fn label(id: i32, enabled: bool) -> &'static str {
    match id {
        super::CMD_OPEN => "Open dashboard",
        CMD_TOGGLE if enabled => "Pause and restore borders",
        CMD_TOGGLE => "Enable invisible borders",
        CMD_REFRESH => "Reapply invisible borders",
        CMD_STARTUP => "Start at sign-in",
        CMD_EXIT => "Exit and restore borders",
        _ => "",
    }
}

unsafe fn style(host: Hwnd, pt: Point, enabled: bool, startup: bool) -> Option<Style> {
    // Position the hidden owner on the tray's monitor before querying its DPI.
    SetWindowPos(host, 0, pt.x, pt.y, 0, 0, 0x0015);
    let dpi = GetDpiForWindow(host).max(96);
    let scale = |px: i32| (px * dpi as i32 + 48) / 96;
    let mut metrics: NonClientMetrics = zeroed();
    metrics.size = size_of::<NonClientMetrics>() as u32;
    if SystemParametersInfoForDpi(0x29, metrics.size, (&mut metrics as *mut NonClientMetrics).cast(), 0, dpi) == 0 {
        return None;
    }
    let font = CreateFontIndirectW(&metrics.menu);
    let dc = GetDC(host);
    if font == 0 || dc == 0 {
        if font != 0 { DeleteObject(font); }
        if dc != 0 { ReleaseDC(host, dc); }
        return None;
    }
    let old = SelectObject(dc, font);
    let mut extent = Point { x: 0, y: 0 };
    let mut width = 0;
    for id in [super::CMD_OPEN, CMD_TOGGLE, CMD_REFRESH, CMD_STARTUP, CMD_EXIT] {
        let text = wide(label(id, enabled));
        GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut extent);
        width = width.max(extent.x);
    }
    SelectObject(dc, old);
    ReleaseDC(host, dc);

    let (background, foreground, disabled, hover, hover_text, line) = if super::high_contrast() {
        (GetSysColor(4), GetSysColor(7), GetSysColor(17), GetSysColor(13), GetSysColor(14), GetSysColor(16))
    } else if super::light_theme("AppsUseLightTheme") {
        (0xfafafa, 0x202020, 0x777777, 0xe9e9e9, 0x202020, 0xd5d5d5)
    } else {
        (0x262626, 0xf5f5f5, 0x999999, 0x404040, 0xffffff, 0x505050)
    };
    let padding = scale(12);
    Some(Style {
        font,
        background: CreateSolidBrush(background),
        foreground,
        disabled,
        selected: CreateSolidBrush(hover),
        selected_text: hover_text,
        separator: CreateSolidBrush(line),
        width: (width + padding * 4) as u32,
        height: (extent.y + scale(14)) as u32,
        padding,
        enabled,
        startup,
    })
}

pub unsafe fn track(host: Hwnd, enabled: bool) -> i32 {
    let mut pt = Point { x: 0, y: 0 };
    if super::GetCursorPos(&mut pt) == 0 { return 0; }
    let menu = super::CreatePopupMenu();
    if menu == 0 { return 0; }
    let startup = super::startup::enabled();
    let style = style(host, pt, enabled, startup);
    STYLE.with(|slot| slot.set(style));
    if let Some(s) = style {
        let info = MenuInfo {
            size: size_of::<MenuInfo>() as u32,
            mask: 2,
            background: s.background,
            ..zeroed()
        };
        SetMenuInfo(menu, &info);
    }
    for id in [super::CMD_OPEN, CMD_TOGGLE, CMD_REFRESH, CMD_STARTUP, 0, CMD_EXIT] {
        let disabled = id == CMD_REFRESH && !enabled;
        if id == 0 && style.is_none() {
            super::AppendMenuW(menu, 0x0800, 0, null());
        } else if style.is_some() {
            let flags = 0x0100 | u32::from(disabled || id == 0);
            super::AppendMenuW(menu, flags, id as usize, null());
        } else {
            let checked = id == CMD_STARTUP && startup;
            let flags = u32::from(disabled) | (u32::from(checked) * 8);
            super::AppendMenuW(menu, flags, id as usize, wide(label(id, enabled)).as_ptr());
        }
    }
    super::SetForegroundWindow(host);
    let choice = super::TrackPopupMenu(menu, 0x0100 | 0x0080 | 0x0002, pt.x, pt.y, 0, host, null());
    super::DestroyMenu(menu);
    STYLE.with(|slot| slot.set(None));
    if let Some(s) = style {
        for object in [s.font, s.background, s.selected, s.separator] {
            DeleteObject(object);
        }
    }
    super::PostMessageW(host, super::WM_NULL, 0, 0);
    choice
}

pub unsafe fn measure(data: isize) -> isize {
    let Some(s) = STYLE.with(Cell::get) else { return 0; };
    let item = &mut *(data as *mut MeasureItem);
    item.width = s.width;
    item.height = if item.id == 0 { s.padding as u32 } else { s.height };
    1
}

pub unsafe fn draw(data: isize) -> isize {
    let Some(s) = STYLE.with(Cell::get) else { return 0; };
    let item = &mut *(data as *mut DrawItem);
    let disabled = item.state & 0x0006 != 0;
    let selected = item.state & 1 != 0 && !disabled;
    let mut rect = item.rect;
    FillRect(item.dc, &rect, if selected { s.selected } else { s.background });
    rect.left += s.padding;
    rect.right -= s.padding;
    if item.id == 0 {
        rect.top = (rect.top + rect.bottom) / 2;
        rect.bottom = rect.top + 1;
        FillRect(item.dc, &rect, s.separator);
        return 1;
    }
    let old = SelectObject(item.dc, s.font);
    let mode = SetBkMode(item.dc, 1);
    let color = if disabled { s.disabled } else if selected { s.selected_text } else { s.foreground };
    let previous = SetTextColor(item.dc, color);
    if item.id as i32 == CMD_STARTUP && s.startup {
        DrawTextW(item.dc, wide("✓").as_ptr(), -1, &mut rect, 0x0024);
    }
    rect.left += s.padding * 2;
    let text = wide(label(item.id as i32, s.enabled));
    DrawTextW(item.dc, text.as_ptr(), -1, &mut rect, 0x0024);
    SetTextColor(item.dc, previous);
    SetBkMode(item.dc, mode);
    SelectObject(item.dc, old);
    1
}
