# Invisible Borders 0.1.1 (experimental)

Native Rust utility for Windows 11, designed to hide DWM window borders while preserving window geometry, rounded corners and shadows. No Windhawk, injected DLLs, Electron, WebView2, system services, network access or third-party Cargo dependencies. All application text and installation scripts are in English.

## Run the compiled application (no Rust required)

The **Windows x64 distribution** contains `InvisibleBorders.exe`. Extract the entire distribution ZIP, disable the Invisible Window Borders mod in Windhawk, then double-click `Install.cmd`. The installer copies the executable to `%LOCALAPPDATA%\InvisibleBorders`, creates a per-user Startup shortcut and launches the utility. No administrator privileges or development tools should be necessary. The application starts automatically at each sign-in. To try it without installing, run `InvisibleBorders.exe` directly; this does not enable automatic startup.

The notification-area menu offers:

- Pause and restore borders
- Enable invisible borders
- Reapply invisible borders
- Exit and restore borders

To remove the installed application and its Startup shortcut, run `Uninstall.cmd` from the distribution or the installation folder. If a window retains its altered color after an unexpected termination, reopen that window. If you installed an earlier prototype, this installer uses the same installation directory and stops the old process before replacing it.

The executable is not digitally signed. Review the source and build logs before trusting the result. Do not disable Windows security features to run it.

## Build online using GitHub Actions (no local Rust required)

This **source package** does not contain an executable. A Windows build workflow is provided in `.github/workflows/windows.yml`. To produce the executable without installing development tools on your PC:

1. Create a GitHub repository, preferably private, with an initial README.
2. Extract the source ZIP. Upload `Cargo.toml`, `Cargo.lock`, the `src` directory, `Install.cmd`, `Install.ps1`, `Uninstall.cmd`, `Uninstall.ps1` and `README.md` to the repository root using **Add file > Upload files**. Commit them to the default branch. Preserve `src/main.rs` under `src/`, not at the root. Upload `.gitignore` if desired.
3. If the workflow was not uploaded, use **Add file > Create new file** and enter `.github/workflows/windows.yml` as its full path. Paste the contents of the included workflow file and commit it to the default branch. Windows File Explorer may hide the `.github` directory; enable hidden items if needed. Do not omit it.
4. Open **Actions > Build Invisible Borders for Windows**. Select the automatically triggered run, or click **Run workflow** on the default branch. GitHub builds the application on a Windows runner, runs the included unit tests and packages the EXE and scripts. GitHub Actions must be enabled, and your account must have available Actions minutes.
5. After a successful run, download **InvisibleBorders-Windows-x64** from the run's **Artifacts** section. Extract it and follow the installation steps above. Verify the SHA-256 hash if desired using `Get-FileHash .\InvisibleBorders.exe -Algorithm SHA256` in PowerShell and compare with `SHA256.txt`.

The supplied workflow targets Windows x64. The source also has a 64-bit ARM configuration, but this package does not provide an ARM64 build or test. A developer who already has the MSVC Rust toolchain may alternatively run `cargo test --locked --offline` and `cargo build --release --locked --offline`; this is not necessary for users of a compiled package.

## Design and performance

- One application thread, blocking Win32 message loop, out-of-context WinEvent callbacks, coalesced 120 ms retries for window initialization.
- Reapplies the DWM border attribute at startup, window creation/show, activation, restore, state changes, move/resize completion, theme changes and Explorer restart.
- A fallback timer reconciles windows every 1.5 seconds. When the border attribute can be read, it avoids unnecessary writes. If the read is unsupported, a write may be attempted on each reconciliation. This is a timer, not a busy loop.
- Release optimization, link-time optimization, single codegen unit, stripped symbols. The supplied CI build uses the static MSVC C runtime to avoid requiring a separate Visual C++ runtime installation for the app.
- Single-instance mutex, automatic notification-area icon recovery after Explorer restart, best-effort border restoration on normal exit. The tray menu has a reentry guard.

## Limitations and validation

This is an independent, out-of-process implementation. The original Windhawk mod intercepts calls inside applications; this utility does not. It cannot guarantee that a border never briefly appears, nor can it remove borders drawn by an application itself or guarantee access to protected or elevated windows. It does not implement every special-window setting of the original mod. No CPU, RAM, latency, stability or Windows integration measurements have been made. The source and workflow have been prepared but have not been compiled or run in the author's current environment. The five included unit tests cover style filtering only, not real Windows behavior.

Before replacing Windhawk permanently, test on a VM or test account: Explorer, Settings, Notepad, browsers, Terminal, dialogs, elevated apps, multiple monitors, Snap, Alt+Tab, minimize/restore, theme switches, Explorer restart, sign-in startup and border restoration. Use Task Manager to measure CPU and memory at idle and during rapid window changes. If persistent borders appear, keep the original mod as a fallback.

## References

- Microsoft DWM window attributes: https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
- Original Invisible Window Borders mod by Bo0ii: https://github.com/Bo0ii/windhawk-mods/blob/main/invisible-borders/invisible-borders.wh.cpp
