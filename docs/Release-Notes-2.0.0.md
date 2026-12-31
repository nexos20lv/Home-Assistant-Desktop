Home Assistant Desktop 2.0 is a complete rewrite of the app in **Rust + Tauri v2**. The Electron runtime, Node.js and the bundled Chromium are gone: the dashboard now uses the system webview (WebView2, WKWebView or WebKitGTK) and the app ships as one small native binary.

Your settings from 1.x are imported on first start (URLs, server profiles, custom CSS, startup scripts, sensor options, theme, language, window size) and the old `apiToken` is moved to the system keychain. The old `config.json` is kept on disk as a backup.

## Highlights

- **New interface** — three-step setup wizard and six-tab Preferences window (Connection, Sensors, Appearance, Servers, System, Advanced), light / dark / system themes, one *Save changes* button, Discard, `Ctrl/Cmd+S` to save, `Ctrl/Cmd+1…6` to switch tabs.
- **Controller (gamepad) navigation** — use a gamepad in the dashboard (handhelds, TV PCs): D-pad or left stick moves the highlight, A selects (hold for more info), X opens more info, B closes a dialog or goes back, Y opens Assist, LB/RB switch views, LT/RT page, the right stick scrolls, Menu toggles the sidebar, View toggles full screen. On by default; toggle in *Preferences → System → Controller navigation*. Thanks to @mvivirito for the button map in #13.
- **Automatic updates are back** — signed updates from GitHub Releases. A silent check runs 12 s after launch when *Automatic updates* is on (default); the app shows the version and release notes and asks before installing and restarting. Manual *Check for updates* is in *Preferences → Advanced → Updates* and in the tray menu (*Check for updates…*).
- **Smart Connect** — `/api/` probe every 5 minutes, manual *Check connection now*, 120 s anti-flap cooldown between Local and Remote, immediate switches to and from Offline, *Prefer remote* option, and a clear status card.
- **Live connection status** in the window title and tray tooltip, confirmed by an authenticated Home Assistant WebSocket with automatic reconnection.
- **Multi-server profiles** — add, rename, remove and switch servers in Preferences or from the tray submenu. Each profile keeps its own local/remote URLs, *Prefer remote* and Smart Connect setting.
- **Desktop sensors that really report** — microphone, camera and Do Not Disturb as binary sensors, plus active app, media status, CPU, memory, uptime, battery and status (Active / Idle). Idle detection slows reporting after 5 and 15 minutes, Power Saver slows it on battery, and failed reports are queued in memory and retried with backoff.
- **8 languages** — English, French, Spanish, German, Italian, Portuguese, Dutch and Hebrew (with right-to-left layout).
- **Kept and improved** — deep links (`ha-desktop://lovelace/home`), Picture-in-Picture, global shortcut, media keys, launch at login, custom CSS with built-in presets, dashboard zoom (50–200 %), startup scripts with Safe Mode, application log with export, system tray menu.

## Added

- New setup wizard and Preferences window, with Hebrew (RTL) and 8 languages in total.
- Multi-server profiles with tray submenu; switching a server navigates the dashboard and restarts Smart Connect.
- Dashboard zoom slider, custom CSS editor with five built-in presets, and user presets read from the `themes` folder.
- Real `binary_sensor.<host>_desktop_microphone`, `..._camera`, `..._dnd`, plus `sensor.<host>_desktop_active_app` and `sensor.<host>_desktop_media_status`. CPU, memory, uptime, battery and status sensors are kept.
- Idle detection (status `Idle` after 5 minutes without input; slower reporting after 15 minutes) and Power Saver mode on battery.
- Offline delivery queue for sensor reports (up to 1 000 entries, exponential backoff, queued count shown in Preferences).
- Secure token storage in the OS keychain under the same service and account names as 1.x, with a `token.dat` fallback. The token is never sent back to the UI once saved.
- Automatic migration of the 1.x `config.json`.
- Startup scripts with Safe Mode (up to 20 commands, risky commands filtered, confirmation dialog).
- Controller (gamepad) navigation for the dashboard window, on by default (Preferences → System → *Controller navigation*).
- Automatic updates (Tauri updater, signed packages, startup check and manual check, tray item).
- Application log with plain-text export.
- Deep links (`ha-desktop://lovelace/home`), including links received before setup finishes.
- 50 unit tests covering settings, URL handling, Smart Connect, REST and WebSocket clients, sensors, retry queue, Safe Mode checks, token storage and logs.

## Changed

- Rust + Tauri v2 application using the system webview instead of a bundled Chromium and Node.js runtime.
- The native window title shows the status: `Home Assistant Desktop — <server> · <Local|Remote|Offline>`.
- Preferences saves everything at once; editing the active server keeps the top-level address fields in sync.
- Smart Connect counts any `/api/` answer from 200 to 499 as reachable (401/403 are reported as "login required" in the wizard).
- Sensor interval is selectable in minutes (1, 5 or 15; default 1).
- Media keys (play/pause, next, previous) are forwarded to the configured media player entity (default `media_player.all`).
- Theme setting applies to the app windows only; the Home Assistant dashboard keeps its own theme.
- Window size, position and maximized state are saved again after a short debounce.
- Reset (Preferences or tray) now removes settings and token, closes the app windows and reopens the setup wizard.

## Fixed

- Do Not Disturb on Windows now reads the system notification state (`SHQueryUserNotificationState`, quiet time) instead of the `NOC_GLOBAL_SETTING_TOASTS_ENABLED` registry value, which is absent on current Windows 11 (idea from #15).
- Sensors that earlier documentation listed but the app never sent (microphone, camera, Do Not Disturb, active application) are now implemented.
- One task each handles Smart Connect, the WebSocket, sensor reporting and the delivery queue; saving settings no longer starts duplicate loops.
- Deep-link targets are validated against the active server origin, with no path traversal.
- The AppleScript call used for the active app on macOS passes fixed arguments and never goes through a shell.
- On Windows, release builds have no console window and startup scripts run hidden.
- Window bounds, display scale, language, theme, intervals and server ids are validated when settings are loaded.
- Status changes (switch, authentication lost, token rejected) reach the Preferences window immediately, and repeated WebSocket/sensor errors are rate-limited in the log.
- Dynamic values in the setup and Preferences windows are HTML-escaped before rendering.

## Removed

- Electron, Node.js and the bundled Chromium engine, with the Electron build scripts and packaging.
- `update-electron-app` and its auto-updater toggle — replaced by the signed Tauri updater above.
- The biometric lock (TouchID / Windows Hello).
- The "Quick Controls" widget and the DOM injection script that patched the dashboard header.
- Frosted Glass and OLED Black as app shell themes (both are still available as dashboard CSS presets).
- The hardcoded Linux `ozone-platform` flags that were only needed by Electron.

## Installation

Prebuilt packages are attached to this release. The app is not code-signed yet, so Windows SmartScreen and macOS Gatekeeper may show a warning on first launch.

| System | Requirements | File |
| --- | --- | --- |
| Windows 10 / 11 (x64) | Microsoft Edge WebView2 Runtime (already installed on up-to-date Windows) | `.exe` installer or `.msi` |
| macOS 11 or later (Apple Silicon and Intel) | WKWebView (part of macOS) | `.dmg` (aarch64 for Apple Silicon, x64 for Intel) |
| Linux (x64) | WebKitGTK 4.1, GTK 3, libsoup 3, libayatana-appindicator3 | `.deb`, `.rpm` or `.AppImage` |

### Windows

1. Download the `.exe` installer (or the `.msi`).
2. Run it. If SmartScreen shows a warning, choose **More info → Run anyway**.
3. Start **Home Assistant Desktop** from the Start menu.

### macOS

This release provides two macOS builds: `HomeAssistantDesktop` `.dmg` files with `aarch64` in the name for Apple Silicon and `x64` for Intel Macs. In Terminal, `uname -m` prints `arm64` on Apple Silicon and `x86_64` on Intel if you are not sure.

1. Download the `.dmg` that matches your Mac and open it.
2. Drag **Home Assistant Desktop** to **Applications**.
3. The first time, open it with right-click → **Open** if Gatekeeper blocks the unsigned build.

### Linux

On Debian or Ubuntu (22.04 or later), install the runtime libraries first:

```bash
sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1
```

- **Debian / Ubuntu:** `sudo apt install ./home-assistant-desktop_2.0.0_amd64.deb`
- **Fedora / openSUSE:** `sudo dnf install ./home-assistant-desktop-2.0.0-1.x86_64.rpm` (or your package manager's equivalent)
- **AppImage:** `chmod +x home-assistant-desktop_2.0.0_amd64.AppImage`, then run it. The tray icon needs `libayatana-appindicator3`.

## Upgrading from 1.x

Install 2.0.0 over your current version. The first start imports your settings from the old `config.json` and moves the token to the system keychain. Updates from 2.0.0 onward are installed by the built-in updater; the 1.x auto-updater is gone with Electron.

## Notes

- The release is built by GitHub Actions on Windows, macOS and Linux. Automatic updates are verified with a signature key before installation; a failed check never blocks the app.
- Full documentation: [README](https://github.com/nexos20lv/Home-Assistant-Desktop#readme), [User guide](https://github.com/nexos20lv/Home-Assistant-Desktop/blob/main/USER_GUIDE.md), [Troubleshooting](https://github.com/nexos20lv/Home-Assistant-Desktop/blob/main/docs/Troubleshooting.md), [Changelog](https://github.com/nexos20lv/Home-Assistant-Desktop/blob/main/docs/Changelog.md).
- Found a problem? Open an issue with your OS, the version shown in *Preferences → Advanced → About*, and the log exported from *Preferences → Advanced → Logs → Export*.
