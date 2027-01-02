# Invisible Borders

Invisible Borders is a Windows 11 utility that hides window borders drawn by the Desktop Window Manager (DWM). It runs in the notification area and preserves window size, position, rounded corners and shadows.

## Installation

1. Download the Windows x64 ZIP from [GitHub Releases](https://github.com/litaniecontrelapeur/Invisible-Borders/releases).
2. Extract the archive and disable any other utilities that modify window borders.
3. Double-click `Install.cmd`. The installer copies the app to `%LOCALAPPDATA%\InvisibleBorders` and starts it for your account.

Each release includes a SHA-256 checksum for the ZIP. Packages may be unsigned. To check the publisher of a signed executable, open its properties and select **Digital Signatures**.

## Using Invisible Borders

Open the app or left-click its tray icon to show the dashboard. The panel opens centered on the display under the pointer the first time. Drag the title bar to save a new position. If that display is disconnected, the panel returns to a visible display. The Borders and Windows cards contain all controls. Closing the panel leaves the utility running. Windows sign-in launches it silently. Theme, taskbar preferences and error logs are stored in `%LOCALAPPDATA%\InvisibleBorders\Logs`.

Turn on **Dialogs and popups** in the Windows card to include standard Windows dialogs and top-level popup windows. This setting is off by default and saved per user. Turning it off restores their original borders.

Right-click the notification area icon to open the menu.

| Menu item | Action |
| --- | --- |
| Pause and restore borders | Temporarily restore the original window borders. |
| Enable invisible borders | Resume hiding borders. |
| Reapply invisible borders | Refresh the borders of all compatible windows. |
| Start at sign-in | Choose whether the app starts automatically when you sign in. |
| Exit and restore borders | Restore borders and close the app. |

Automatic startup is enabled by default. The app remembers your preference across sessions. If you run `InvisibleBorders.exe` directly with automatic startup enabled, Windows uses that executable’s current location at sign-in.

## How it works

Invisible Borders uses Windows events to update borders when windows open, move, resize or change state. It also checks periodically for changes made by other applications.

The app keeps the original border colors in memory for restoration. When needed, it samples individual screen pixels along the frame and just inside the window to estimate colors and blend the border with the surrounding surface. These samples can include application content. The app saves no screenshots and requires no network connection.

## Compatibility

Invisible Borders controls the system frame. Applications that draw their own borders may still show an outline. Windows may also restrict changes to elevated or protected windows.

Borders may appear briefly while windows open or change state. Color matching applies to the entire frame, so some edges may remain visible against different backgrounds. Transparency and display filters can affect color estimates.

If a window keeps a modified border after an unexpected shutdown, close and reopen that window.

## Uninstallation

Run `Uninstall.cmd` from the extracted archive or the installation folder to remove the app and its startup entry.

## Building from source

The project uses Rust and the Windows API with eframe for the dashboard. The source supports x64 and ARM64. Release packages target x64.

With the Rust MSVC toolchain and Windows build tools installed, run the following commands from the project root.

```powershell
cargo test --locked
cargo build --release --locked
```

The compiled executable is available at `target\release\InvisibleBorders.exe`.

## Packaging and code signing

Run `./Package.ps1` in PowerShell after building to create a ZIP and its SHA-256 checksum in `target`. To sign the executable and PowerShell scripts, pass `-Thumbprint` followed by the thumbprint of a trusted code signing certificate in the current user or local machine personal store. The private key must be accessible. The script verifies each signature and timestamp before packaging. Without a certificate selection, the default build is unsigned.

## References

- [Microsoft documentation for DWM window attributes](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute)
- [Invisible Window Borders by Bo0ii](https://github.com/Bo0ii/windhawk-mods/blob/main/invisible-borders/invisible-borders.wh.cpp), the inspiration for this project
