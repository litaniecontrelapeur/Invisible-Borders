# Invisible Borders 0.3.0 (experimental)

Native Rust utility for Windows 11, designed to hide DWM window borders while preserving window geometry, rounded corners and shadows. No Windhawk, injected DLLs, Electron, WebView2, system services, network access or third-party Cargo dependencies. All application text and installation scripts are in English.

## Run the compiled application (no Rust required)

Download the Windows x64 ZIP from [GitHub Releases](https://github.com/litaniecontrelapeur/Invisible-Borders/releases). Extract it, disable the Invisible Window Borders mod in Windhawk and double-click `Install.cmd`. The installer copies the executable to `%LOCALAPPDATA%\InvisibleBorders` and launches it for your account.

Invisible Borders starts automatically at each Windows sign-in by default. Running `InvisibleBorders.exe` directly also registers its current path. Use **Start at sign-in** in the tray menu to change this preference. The app remembers your choice when you reopen it. Pausing or exiting affects the current session.

The notification-area menu offers:

- Pause and restore borders
- Enable invisible borders
- Reapply invisible borders
- Start at sign-in
- Exit and restore borders

Run `Uninstall.cmd` from the distribution or installation folder to remove the installed app and its startup entry. If a window retains its altered color after an unexpected termination, reopen that window.

The executable is not digitally signed. Review the source and build logs before trusting the result. Do not disable Windows security features to run it.

## Build and publish with GitHub Actions

The Windows workflow builds and tests the x64 package on each push to `main` or `master`. You can also run it manually from **Actions**. On `main`, a successful build publishes a GitHub release for the version in `Cargo.toml` if that version has no release yet. The ZIP contains the executable, scripts, README and `SHA256.txt`. The separate `.sha256` file verifies the ZIP.

For a local MSVC build, run `cargo test --locked --offline` and `cargo build --release --locked --offline`. The source supports 64-bit ARM, while the workflow targets x64.

## Design and performance

- One application thread, blocking Win32 message loop, out-of-context WinEvent callbacks, coalesced 120 ms retries for window initialization. Reconciliation processes windows directly during enumeration and reuses the retry buffer.
- The tray icon follows the Windows system theme. The menu follows the app theme and uses the Windows menu font at the current monitor's DPI.
- Reapplies the DWM border attribute at startup, window creation/show, activation, restore, state changes, move/resize completion, theme changes and Explorer restart.
- A fallback timer reconciles windows every 1.5 seconds. If Windows exposes the original border color, the app saves it directly. Otherwise it reads one pixel at the midpoint of each visible frame edge. It holds only the inferred color in memory and defers changes when any sample point is obstructed or unavailable.
- Four matching pixels indicate a solid color. For a varying frame the app uses the Windows default on restoration unless it already saved a solid color. A theme, display filter or translucent frame can change the visible pixels, so the inferred color may differ from the original DWM setting.
- Release optimization, link-time optimization, single codegen unit, stripped symbols. The supplied CI build uses the static MSVC C runtime to avoid requiring a separate Visual C++ runtime installation for the app.
- Single-instance mutex, automatic notification-area icon recovery after Explorer restart, best-effort border restoration on normal exit. The tray menu has a reentry guard.

## Limitations and validation

This is an independent, out-of-process implementation. The original Windhawk mod intercepts calls inside applications; this utility does not. It cannot guarantee that a border never briefly appears, nor can it remove borders drawn by an application itself or guarantee access to protected or elevated windows. It does not implement every special-window setting of the original mod. Unit tests cover style filtering and border color inference. Windows integration requires a desktop session.

## References

- Microsoft DWM window attributes: https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
- Original Invisible Window Borders mod by Bo0ii: https://github.com/Bo0ii/windhawk-mods/blob/main/invisible-borders/invisible-borders.wh.cpp
