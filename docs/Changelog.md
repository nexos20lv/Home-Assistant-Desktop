# Changelog

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

---

## [Unreleased]

### Added

- **Desktop notifications** — the WebSocket session now subscribes to `persistent_notifications_updated` (then reads `persistent_notification/get`) and `state_changed`. New persistent notifications and state changes of the entities listed in **Preferences → Sensors → Notifications → Entity state changes** (up to 20 entity ids, at most one notification every 5 seconds per entity) show a system notification and appear in a **Notifications** submenu of the tray menu (last 10, click to open the dashboard, *Clear notifications*). Settings: `desktopNotifications` (default `true`), `notifyPersistent` (default `true`), `notifyEntities` (default empty). See [docs/Notifications.md](Notifications.md).
- **Linux sensor parity** — the Linux collectors no longer return defaults: active application (`xprop` on X11 and XWayland, `hyprctl activewindow` on Hyprland), idle time when X11 idle is unavailable (Mutter `IdleMonitor.GetIdletime` and `org.freedesktop.ScreenSaver` through `gdbus`, so `sensor.<host>_desktop_status` becomes `Idle` on GNOME Wayland too), microphone (PulseAudio / PipeWire-Pulse recording streams through `pactl`, or capture devices opened under `/dev/snd/pcm`), camera (`/dev/video*` opened by a process) and Do Not Disturb (`gsettings get org.gnome.desktop.notifications show-banners` on GNOME). 9 new `ha-core` tests cover the parsers.
- **SHA256SUMS on every release** — a final `checksums` job in the release workflow downloads every asset, writes `SHA256SUMS` (SHA-256 of each file, `sha256sum` format) and attaches it to the release. `docs/Installation.md` explains how to verify a download on Linux, macOS and Windows.

---

## [2.0.1] — 2026-12-31

Packaging update with one small Linux change: automatic updates now only run on AppImage copies.

### Added

- **Arch Linux package** — `home-assistant-desktop-2.0.1-1-x86_64.pkg.tar.zst`, built in CI by `packaging/arch/build-pkg.sh`. It installs the binary, the desktop entry and the icons, and depends on `gtk3`, `webkit2gtk-4.1`, `libsoup3`, `libayatana-appindicator` and `hicolor-icon-theme`. Install with `sudo pacman -U`.
- **Custom Windows installer (NSIS)** — branded header (150×57) and sidebar (164×314) images, the app icon as installer and uninstaller icon, a language selector (English, French, Spanish, German, Italian, Portuguese, Brazilian Portuguese, Dutch, Hebrew) and an installation scope page (current user without administrator rights, or all users).
- **Custom macOS disk image (DMG)** — branded 660×400 background with logo, arrow and the hint "Drag the app into Applications".

### Changed

- The release workflow builds and attaches the Arch package on the Ubuntu job (`packaging/arch/build-pkg.sh`).
- Linux install instructions cover Arch, Debian/Ubuntu, Fedora/openSUSE and AppImage.
- **Automatic updates on Linux** — the startup check and the update prompt only run when the app runs from an AppImage (`APPIMAGE` environment variable set). On a copy installed with `pacman`, `apt` or `dnf`, *Check for updates* shows that updates come from the package manager instead of downloading an update the app cannot install.

---

## [2.0.0] — 2026-12-24

Complete rewrite of the application in Rust with Tauri v2. The Electron runtime is gone: the dashboard is rendered by the system webview (WebView2, WKWebView or WebKitGTK) and the setup and preferences windows are plain HTML/CSS/ES modules with no Node.js and no bundler. The configuration folder (`home-assistant-desktop`) and the keychain entry of the token are unchanged, so existing installations are picked up on first start.

### Added

- **New user interface** — a redesigned three-step setup wizard (local address, remote address, access token) and a six-tab Preferences window (Connection, Sensors, Appearance, Servers, System, Advanced) with light and dark themes, an unsaved-changes indicator, one "Save changes" button for every setting, Discard, `Ctrl/Cmd+S` to save and `Ctrl/Cmd+1…6` to switch tabs.
- **Hebrew (RTL) support** — 8 languages in total: English, French, Spanish, German, Italian, Portuguese, Dutch and Hebrew, with right-to-left layout.
- **Multi-server profiles** — add, rename, remove and activate servers from Preferences, or switch from the tray submenu. Each profile keeps its own local/remote URLs, "Prefer remote" and Smart Connect options. Switching server navigates the dashboard and restarts Smart Connect.
- **Smart Connect improvements** — HTTP probe of `/api/` every 5 minutes, manual "Check now", a 120 s anti-flap cooldown between Local and Remote, immediate transitions to and from Offline, a "Prefer remote" override, and a clear status card (Local / Remote / Offline, API connected, last check, queued events).
- **Live connection status** — the window title and the tray tooltip show the active server and target; the status is confirmed by an authenticated Home Assistant WebSocket (25 s pings, 45 s idle timeout) with automatic reconnection.
- **Dashboard zoom** — 50 % to 200 % through a slider (100 % default).
- **Custom CSS editor** with built-in presets (Modern Inter Typography, OLED Pure Black, Kiosk Minimal, Frosted Glass, Cyberpunk Neon) and user presets read from the `themes` folder (`/* Theme: Name */` title comment).
- **Real desktop activity sensors** — `binary_sensor.<host>_desktop_microphone`, `binary_sensor.<host>_desktop_camera` and `binary_sensor.<host>_desktop_dnd` are now actually reported, plus the new `sensor.<host>_desktop_active_app` and `sensor.<host>_desktop_media_status`. The older CPU, memory, uptime, battery and status sensors are kept.
- **Idle detection** — `sensor.<host>_desktop_status` reports `Idle` after 5 minutes without input; after 15 minutes without input the reporting period is raised to at least 5 minutes.
- **Power Saver mode** — on battery, reporting slows to at most every 15 minutes.
- **Offline delivery queue** — sensor reports that fail with a retryable error are kept in memory (up to 1 000 entries, oldest dropped) and retried with exponential backoff (5 s, 10 s, 20 s, … capped at 5 minutes); the queued count is shown in Preferences.
- **Secure token storage** — the access token is kept in the OS keychain under the same service and account names as before (`home-assistant-desktop` / `ha-api-token`) and falls back to a `token.dat` file with owner-only permissions on Unix. The token is never sent back to the UI once saved; only a masked hint is shown.
- **Automatic migration** — the old Electron `config.json` is imported on first start (URLs, CSS, scripts, sensor toggles, theme, language, window bounds, server profiles) and a plain-text `apiToken` is moved to the keychain.
- **Startup scripts with Safe Mode** — up to 20 commands, run at app start; Safe Mode (default) filters chained and destructive commands and shows a confirmation dialog before running anything.
- **Controller (gamepad) navigation** — a gamepad can drive the dashboard window: D-pad or left stick moves the highlight, A selects (hold A opens more info), X opens more info, B closes a dialog or goes back, Y opens Assist, LB/RB switch views, LT/RT page, the right stick scrolls, Menu toggles the sidebar and View toggles full screen. On by default; switch it off in Preferences → System → *Controller navigation*. The injected script (`ui/js/gamepad.js`) only reacts while the window is focused. Based on the button map proposed by @mvivirito in #13.
- **Automatic updates** — the Tauri updater checks GitHub Releases 12 s after launch when **Automatic updates** is on (default), shows the version and release notes with *Later* / *Install and restart*, verifies the package signature, installs it and restarts the app. **Check for updates** is available in Preferences → Advanced and as *Check for updates…* in the tray menu. The old `autoUpdate` preference is imported.
- **Application log** — recent events in Preferences → Advanced, with a plain-text export through a save dialog.
- **Tray menu** — Open Home Assistant, Preferences…, Reload dashboard, Picture-in-Picture, Servers submenu, Check connection now, Check for updates…, Support the project, Reset configuration…, Quit.
- **Deep links** — `ha-desktop://lovelace/home` (or `ha-desktop:///lovelace/home`) opens the path on the active server; links received before setup finishes are applied once it completes.
- **Test suite** — 50 unit tests in `ha-core` covering settings, URL handling, Smart Connect, the REST and WebSocket clients, sensors, the retry queue, Safe Mode checks, token storage and logs.

### Changed

- **Rust + Tauri v2** application: one small native binary using the system webview instead of a bundled Chromium and Node.js runtime.
- The dashboard is loaded directly in the main window; the custom title bar is replaced by the native window title (`Home Assistant Desktop — <server> · <Local|Remote|Offline>`).
- Preferences saves everything at once; editing the active server keeps the top-level address fields in sync.
- Smart Connect considers an address reachable when `/api/` answers with any status from 200 to 499; 401/403 still count as reachable and are reported as "login required" in the wizard.
- Sensor interval is selectable in minutes (1, 5 or 15); default is every minute.
- Media keys (play/pause, next, previous) are registered as global shortcuts and forwarded to the configured media player entity (default `media_player.all`).
- Theme setting applies to the app windows only (System, Light, Dark); the Home Assistant dashboard keeps its own theme.
- Window size, position and maximized state are saved again after a short debounce.
- The reset action (Preferences or tray) now removes the settings and token, closes the app windows and reopens the setup wizard.

### Removed

- Electron, Node.js and the bundled Chromium engine, with the Electron build scripts and packaging.
- `update-electron-app` and its auto-updater toggle; replaced by the signed Tauri updater described above (still controllable from *Automatic updates*).
- The biometric lock (TouchID / Windows Hello).
- The "Quick Controls" widget and the DOM injection script that patched the dashboard header.
- Frosted Glass and OLED Black as app shell themes (both are available as dashboard CSS presets instead).
- The hardcoded Linux `ozone-platform` flags that were only needed by Electron.

### Fixed

- Do Not Disturb on Windows now asks the system for its notification state (`SHQueryUserNotificationState`, quiet time) instead of reading the `NOC_GLOBAL_SETTING_TOASTS_ENABLED` registry value, which is missing on current Windows 11 (idea from #15).
- Sensors that earlier documentation listed but the app never sent (microphone, camera, Do Not Disturb, active application) are now implemented.
- A single task each handles Smart Connect, the WebSocket, sensor reporting and the delivery queue; saving settings no longer starts duplicate loops.
- Deep-link targets are validated against the active server origin, with no path traversal.
- The AppleScript call used for the active app on macOS passes fixed arguments and never goes through a shell.
- On Windows, release builds have no console window and startup scripts run hidden.
- Window bounds, display scale, language, theme, intervals and server ids are validated when settings are loaded.
- Status changes (switch, authentication lost, token rejected) are emitted immediately to the Preferences window, and repeated WebSocket/sensor errors are rate-limited in the log.
- Dynamic values in the setup and preferences windows are HTML-escaped before rendering.

---

## [1.0.30] — 2026-05-20

### Fixed
- **Linux OOM / whole-system RAM fill** — `ozone-platform-hint=auto` was applied unconditionally on Linux, including on X11 sessions (Cinnamon, GNOME-X, KDE-X). On X11, Chromium probes both the Wayland and X11 backends and accumulates GPU framebuffer memory across the GPU process lifetime — root cause of the 31 GB fill reported in [issue #5](https://github.com/nexos20lv/Home-Assistant-Desktop/issues/5). Fix: detect `WAYLAND_DISPLAY` at startup; use `ozone-platform=x11` on X11 sessions and keep `ozone-platform-hint=auto` + `WaylandWindowDecorations` only on Wayland. Also added `--disable-gpu-memory-buffer-video-frames` to cap GPU process memory from HA camera / video streams.
- **`sendMediaService` socket leak** — the `net.request` for media key calls (play/pause, next, previous) had no `response` handler, so the response body was never drained and the socket was never released. Added `response.on('data')` + `on('end')` drain (same pattern as `postSensor`).
- **Duplicate sensor tick loops** — `startSensorReporting()` is called at startup and again on every `save-settings` invocation. `clearTimeout(sensorTickTimer)` only cancels the *next scheduled* tick, not a tick that is currently mid-execution. A mid-flight tick would complete, reschedule itself, and run in parallel with the new tick loop — multiplying sensor POST traffic with each preferences save. Fixed with a generation counter: superseded ticks detect the mismatch and exit without rescheduling.
- **`inject.js` innerHTML** — title bar element was built with `innerHTML`; replaced with `createElement` + `textContent`.
- **`syncTheme` no-op** — `isDark` appeared as a bare JS identifier in the injected string instead of an interpolated value (`${isDark}`), causing a silent `ReferenceError` in the renderer. Theme attribute is now correctly set on `<html>`.

---

## [1.0.29] — 2026-05-19

### Changed
- CI: workflow now triggers only on changes to `src/**`, `package.json`, `package-lock.json`, or `.github/workflows/**` — docs-only pushes no longer produce a release

---

## [1.0.28] — 2026-05-19

### Added
- **Multi-server profiles** — manage multiple HA instances from Preferences → Servers; switch instantly via a tray radio submenu
- **Startup Dashboard Path** — configure a specific Lovelace path to open on launch (e.g. `/lovelace/home`)
- **Window state persistence** — size, position, and maximized state are saved and restored across restarts
- **WebSocket connection monitor** — real-time connection status via HA WebSocket API; Smart Connect HTTP health checks reduced to every 5 minutes as a fallback
- **Wayland native support** — Linux builds now enable `ozone-platform-hint=auto` and `WaylandWindowDecorations` automatically; no extra flags required
- `get-servers` / `save-servers` IPC handlers
- `getServers` / `saveServers` exposed via `preload-prefs.js`
- **Full documentation** — complete wiki in `docs/` (Installation, Configuration, Smart Connect, Sensors, Multi-Server, Power User, Troubleshooting, Development, Changelog)
- **Rewritten README** — feature table, sensor entity reference, keyboard shortcuts, build instructions

### Changed
- Smart Connect health check interval: 20 s → 300 s (WebSocket provides real-time status)
- Tray context menu now built by `updateTrayMenu()` and rebuilt on every server switch

---

## [1.0.27] — 2026-05-19

### Fixed
- **Memory leak / OOM crash** — undrained HTTP response bodies in `postSensor` and `healthCheckRequest` were keeping sockets and memory alive; fixed by consuming the response body (`response.on('data', () => {})`)
- **Duplicate `reportSensor` function** — a synchronous shadow declaration hoisted over the async version, causing all sensor reports to fail silently; duplicate removed
- **`nativeTheme` listener leak** — theme sync listener was not unregistered on window close; fixed with `mainWindow.once('closed', () => nativeTheme.off(...))`
- **`insertCSS` key leak** — custom CSS was re-inserted without removing the previous key, accumulating dead CSS rules
- **PowerShell console windows flashing** — all `exec()` calls on Windows now include `{ windowsHide: true }` (fixes [issue #7](https://github.com/nexos20lv/Home-Assistant-Desktop/issues/7))
- **XSS in inject.js** — disconnect button was built with `innerHTML`; replaced with DOM API (`createElementNS`, `setAttribute`, `textContent`)
- **Command injection in osascript calls** — replaced `exec(\`osascript -e ${script}\`)` with `execFile('osascript', ['-e', script])`
- **Deep link path traversal** — `handleDeepLink` now validates that the target URL shares the same origin as the configured HA URL
- **CPU usage clamp** — values now clamped to `[0, 100]`
- **French hardcoded strings in setup wizard** — `index.html` was displaying French text for all users
- **IPC listener duplication** — `onNetworkStatus` now calls `removeAllListeners` before re-registering
- **PiP window security** — `nodeIntegration: false`, `contextIsolation: true` added

### Added
- **Multi-language support (i18n)** — 7 languages: EN, FR, ES, DE, IT, PT, NL
- **Preferences menu item** — added to right-click context menu and application menu bar (`Ctrl + ,`)
- SPA navigation detection in `inject.js` via `pushState` / `replaceState` / `popstate` intercepts (removed 500 ms `setInterval`)
- Parallelized sensor collection and reporting with `Promise.all`
- Sensor delivery queue with retry (up to 1 000 queued reports, retry every 10 s)

---

## [1.0.26] — 2025

### Added
- Initial multi-language support framework

---

## [1.0.25] — 2025

### Added
- Smart Connect v2 — automatic failover between local and remote HA URLs
- Picture-in-Picture window
- Power Saver Mode for sensors
- DND / Focus sync sensor
- Active App sensor
- Global keyboard shortcut (`Ctrl + Alt + H`)
- Display scale setting (80 % – 110 %)
- Custom CSS injection
- Startup scripts with safe-mode dialog
- Biometric lock (TouchID / Windows Hello)
- Auto-updates via `update-electron-app`
- System tray with context menu

---

## [1.0.0] — Initial release

- Setup wizard (3 steps: local URL, remote URL, API token)
- HA dashboard in a native window with custom title bar
- CPU / RAM / battery / status sensors
- Media key integration
- Deep linking via `ha-desktop://`
- Dark mode sync with OS theme
- Single-instance enforcement
