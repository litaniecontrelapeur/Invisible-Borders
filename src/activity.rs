use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};
pub fn logs() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_else(|| env::temp_dir().into_os_string()))
        .join("InvisibleBorders/Logs")
}
pub fn log(message: &str) {
    let mut now = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
    let path = logs().join("Activity.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        let _ = fs::rename(&path, logs().join("Activity.previous.log"));
    }
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(path) {
        let _ = writeln!(
            file,
            "{:04}-{:02}-{:02}  {:02}:{:02}:{:02}    {message}",
            now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
        );
    }
}
