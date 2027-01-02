use super::{wide, Handle, RegGetValueW};
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const SETTINGS: &str = "Software\\InvisibleBorders";
const NAME: &str = "InvisibleBorders";
const DISABLED: &str = "StartupDisabled";
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;
const NOT_FOUND: i32 = 2;

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(key: Handle, path: *const u16, name: *const u16,
        kind: u32, data: *const c_void, size: u32) -> i32;
    fn RegDeleteKeyValueW(key: Handle, path: *const u16, name: *const u16) -> i32;
}

unsafe fn remove(path: &str, name: &str) -> bool {
    let result = RegDeleteKeyValueW(super::HKCU, wide(path).as_ptr(), wide(name).as_ptr());
    result == 0 || result == NOT_FOUND
}

pub unsafe fn enabled() -> bool {
    RegGetValueW(super::HKCU, wide(RUN).as_ptr(), wide(NAME).as_ptr(),
        2, null_mut(), null_mut(), null_mut()) == 0
}

unsafe fn enable() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false; };
    let mut command = vec![b'"' as u16];
    command.extend(exe.as_os_str().encode_wide());
    command.extend("\" --background\0".encode_utf16());
    // The Run key supports command lines of up to 260 characters.
    if command.len() > 261 { return false; }
    let path = wide(RUN);
    let name = wide(NAME);
    let mut current = [0u16; 261];
    let mut size = std::mem::size_of_val(&current) as u32;
    let result = RegGetValueW(super::HKCU, path.as_ptr(), name.as_ptr(), 2,
        null_mut(), current.as_mut_ptr().cast(), &mut size);
    if result == 0 && current.starts_with(&command) { return true; }
    if result != 0 && result != NOT_FOUND { return false; }
    RegSetKeyValueW(super::HKCU, path.as_ptr(), name.as_ptr(), REG_SZ,
        command.as_ptr().cast(), (command.len() * 2) as u32) == 0
}

pub unsafe fn initialize() -> bool {
    match super::read_dword(SETTINGS, DISABLED) {
        Ok(1) => true,
        Ok(_) | Err(NOT_FOUND) => enable(),
        Err(_) => false,
    }
}

pub unsafe fn toggle() -> bool {
    if enabled() {
        // Remember the opt-out even when the executable is launched manually.
        let value = 1u32;
        if RegSetKeyValueW(super::HKCU, wide(SETTINGS).as_ptr(), wide(DISABLED).as_ptr(),
            REG_DWORD, (&value as *const u32).cast(), 4) != 0 {
            return false;
        }
        if remove(RUN, NAME) { return true; }
        remove(SETTINGS, DISABLED);
        false
    } else {
        if !enable() { return false; }
        if remove(SETTINGS, DISABLED) { return true; }
        remove(RUN, NAME);
        false
    }
}

const POPUPS: &str = "IncludePopups";

pub unsafe fn popups() -> bool {
    matches!(super::read_dword(SETTINGS, POPUPS), Ok(1))
}

pub unsafe fn set_popups(on: bool) -> bool {
    let value = u32::from(on);
    RegSetKeyValueW(super::HKCU, wide(SETTINGS).as_ptr(), wide(POPUPS).as_ptr(),
        REG_DWORD, (&value as *const u32).cast(), 4) == 0
}
