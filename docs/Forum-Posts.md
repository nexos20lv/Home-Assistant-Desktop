# Forum posts — Home Assistant Desktop 2.0

Drafts for announcing version 2.0.0. Pick the one that fits the place you post in.

**Before posting, check:**

- The `v2.0.0` release is **published** on GitHub with installers for Windows, macOS and Linux. A draft release is not visible to other people.
- The release was built with the `TAURI_SIGNING_PRIVATE_KEY` secret set, so the auto-updater works for people who install 2.0.0.
- Do not write "zero bugs" or "no bugs left". No rewrite can promise that, and one report would discredit the whole post. Say what changed and that bugs were fixed, then invite people to report what they find. The drafts below already do this.
- Replace nothing except the links if your repository or release URL differs from the ones in the drafts.

---

## 1. Home Assistant Community forum (Share your Projects)

**Title:** Home Assistant Desktop 2.0 — full rewrite in Rust + Tauri (no more Electron, automatic updates are back)

**Body:**

Hi everyone,

I maintain **Home Assistant Desktop**, a tray app that puts your Home Assistant dashboard in its own desktop window on Windows, macOS and Linux, with Smart Connect (local / remote switching), desktop sensors, multi-server profiles and optional desktop integrations. It started as an Electron app.

Version **2.0** is a complete rewrite in **Rust with Tauri v2**. The Electron runtime, Node.js and the bundled Chromium are gone: the dashboard now uses the system webview (WebView2, WKWebView, WebKitGTK), so the app is a single small native binary.

**What changed**

- **New interface** for the setup wizard and Preferences: three setup steps (local address, remote address, access token) and six preference tabs (Connection, Sensors, Appearance, Servers, System, Advanced), with a light, dark or system theme.
- **Automatic updates are back and built in.** About 12 seconds after launch the app checks GitHub Releases for a newer signed version and asks before installing it and restarting. Updates are verified with a signature key before installation. You can also check manually from *Preferences → Advanced → Updates* or from the tray menu (*Check for updates…*). The old "automatic updates" preference is carried over from 1.x.
- **Smart Connect** is more forgiving: it probes `/api/` every 5 minutes, has a manual "Check connection now" and a 120 s anti-flap cooldown between local and remote, and switches immediately to and from Offline. A "Prefer remote" option lets you stay on the remote address when you want to.
- **Live connection status** in the window title and tray tooltip, confirmed by an authenticated WebSocket (not just an HTTP probe).
- **Multi-server profiles**: add, rename, remove and switch servers in Preferences or from the tray submenu. Each profile keeps its own local/remote addresses, "Prefer remote" and Smart Connect settings.
- **Desktop sensors that actually exist.** Microphone, camera and Do Not Disturb are now reported as binary sensors, next to the media player, active application, status (Active / Idle) and the other sensors. Idle detection slows reporting after 5 and 15 minutes, Power Saver slows it on battery, and failed reports are kept in an in-memory queue and retried with backoff.
- **Security and data**: the access token is stored in the OS keychain (same service and account names as before, so an existing token keeps working) with a `token.dat` fallback. Custom CSS, startup scripts, zoom, themes and window bounds still work.
- **Controller (gamepad) navigation**: play with a gamepad on handheld PCs and TV setups — D-pad or left stick moves the highlight, A selects (hold for more info), B goes back, LB/RB switch views. On by default, toggle in Preferences → System.
- **8 languages**: English, French, Spanish, German, Italian, Portuguese, Dutch and Hebrew, with right-to-left layout for Hebrew.
- **Deep links** (`ha-desktop://lovelace/home`), Picture-in-Picture, global shortcut, media keys, launch at login, startup scripts with Safe Mode, application log with export, and the system tray menu.
- **Your 1.x setup is imported on first start**: URLs, servers, CSS, scripts, sensors, theme, language, window size. The old `config.json` is left in place as a backup and the plain-text token is moved to the keychain.

**What was removed on purpose**

- The Electron runtime and everything that came with it.
- The "Quick Controls" widget (it was a DOM injection into the dashboard).
- The biometric lock (TouchID / Windows Hello).
- Frosted and OLED as *app shell* themes. Both are still available as dashboard CSS presets.

**Fixed along the way**

- Sensors that the old docs listed but the app never sent (microphone, camera, Do Not Disturb, active application) now work.
- Saving settings no longer starts duplicate background loops.
- Deep-link targets are validated against the active server.
- Release builds on Windows have no console window, and startup scripts run hidden.
- Settings are validated when loaded (window bounds, zoom, language, theme, intervals, server ids).

**Download**

GitHub Releases: https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest

- **Windows 10/11**: installer (`.msi` / `.exe`), needs the Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and up-to-date Windows 10).
- **macOS 10.15+**: `.dmg`.
- **Linux**: `.AppImage`, `.deb` or `.rpm`; needs WebKitGTK 4.1, GTK 3 and `libayatana-appindicator` for the tray icon.

**About bugs and feedback**

This is a ground-up rewrite, so a lot of the old code and its long-standing problems are simply gone. I tested the core logic with 50 unit tests and checked the interface in a browser preview, but I could not run the desktop app on every OS and desktop environment myself. If something does not work on your machine, please open an issue with your OS, the app version (Preferences → Advanced → About) and the exported log (Preferences → Advanced → Logs → Export). That is the fastest way to get it fixed.

Docs (install, configuration, Smart Connect, sensors, themes, troubleshooting): https://github.com/nexos20lv/Home-Assistant-Desktop/tree/main/docs

Thanks for reading, and I hope 2.0 makes your wall tablet or desktop setup simpler.

---

## 2. Reddit — r/homeassistant

**Title:** I rewrote my Home Assistant Desktop app (tray dashboard, Smart Connect, sensors) in Rust + Tauri — 2.0 is out, auto-update is back

**Body:**

Hi r/homeassistant,

Some of you may know **Home Assistant Desktop**, a small tray app that opens your HA dashboard in its own window, switches between a local and a remote URL (Smart Connect), reports desktop sensors to HA and supports several servers.

I just published **version 2.0**, a complete rewrite in **Rust + Tauri v2**:

- **No more Electron.** No bundled Chromium or Node.js, just the system webview and a small native binary.
- **New UI** for the setup wizard and Preferences (light / dark / system, 8 languages including Hebrew RTL).
- **Auto-update is back**: it checks GitHub Releases 12 s after launch, verifies the update signature, asks before installing and restarts. Manual *Check for updates* in Preferences → Advanced and in the tray.
- **Better Smart Connect**: 120 s cooldown between local and remote, "Prefer remote" option, immediate offline handling, live status in the title bar confirmed over WebSocket.
- **Multi-server profiles**, each with its own local/remote URLs and options.
- **Sensors that actually get reported**: microphone, camera, Do Not Disturb as binary sensors, plus active app, status (Active/Idle), power saver, retry queue when HA is unreachable.
- **Token in the OS keychain**, deep links, PiP, media keys, controller (gamepad) navigation for handhelds, startup scripts with Safe Mode, custom CSS and themes, logs with export.
- **Import from 1.x**: your old config (URLs, servers, CSS, scripts, sensors, language) is picked up on first start.

Dropped on purpose: the old Quick Controls widget (DOM injection), the biometric lock, and frosted/OLED as app-shell themes (they remain as CSS presets).

Download: https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest
Docs: https://github.com/nexos20lv/Home-Assistant-Desktop/tree/main/docs

**Be honest with you:** it's a rewrite, so the old bugs tied to the Electron code are gone, but I can't promise there are zero bugs — I couldn't try it on every OS and desktop. If something breaks, please open an issue with your OS, the version shown in Preferences → Advanced → About, and the log exported from Preferences → Advanced → Logs → Export. I'll fix what gets reported.

Feedback on the UI and on Smart Connect behaviour is very welcome.

---

## 3. Short version (Discord, Mastodon, GitHub discussion, release post)

**Home Assistant Desktop 2.0 is out** — full rewrite in Rust + Tauri v2.

The Electron runtime is gone (system webview, small native binary), the interface is new (light/dark, 8 languages), Smart Connect and multi-server profiles are improved, desktop sensors (mic, camera, DND, active app, idle) now really report, and **automatic updates are back**: signed updates from GitHub Releases, checked at startup and on demand, with a confirmation before install and restart.

New in 2.0: controller (gamepad) navigation, a cleaner interface, signed automatic updates, and a Windows Do Not Disturb sensor that works on current Windows 11. Your 1.x configuration is imported on first start. Windows, macOS and Linux builds: https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest

It is a rewrite, so most old bugs are gone with the old code, but I can't claim it is bug-free everywhere. If you find something, open an issue with your OS, the version and the exported log — docs and issue tracker: https://github.com/nexos20lv/Home-Assistant-Desktop

---

## 4. Reply in the existing Home Assistant Community topic

For the topic **“Home Assistant Desktop - A Modern, Glassmorphism Client for Windows, Mac & Linux”** (Share your Projects). Post as a normal reply in that topic. It answers RickyH's two reports from April and announces 2.0 without opening a new topic.

**Reply:**

Hi everyone,

Quick update: **Home Assistant Desktop 2.0 is out**, a complete rewrite in Rust with Tauri v2. Download and full notes: https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest

@RickyH, two answers to your questions from April:

- **The PC sensors do not appear in the tray menu.** They are reported to Home Assistant as entities named `sensor.<hostname>_desktop_*` and `binary_sensor.<hostname>_desktop_*` (CPU, memory, uptime, battery, status, media, microphone, camera, Do Not Disturb, active app). They need a long-lived access token: paste it in *Preferences → Sensors*. If an entity is still missing, check that its toggle is on in that tab, then look at *Preferences → Advanced → Application log* (failed deliveries are logged there).
- **Crash when opening the weather radar map or a heavy dashboard.** That was the bundled Chromium engine of 1.x (renderer and GPU memory). 2.0 does not bundle Chromium any more: the dashboard runs in the system webview (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux). Please install 2.0.0 and tell me if the radar page still crashes. If it does, open an issue with the log exported from *Preferences → Advanced → Logs → Export*.

What changed in 2.0, in short:

- Rust + Tauri v2: one small native binary, no Electron and no Node.js.
- New setup wizard and Preferences window, light / dark / system theme, 8 languages including Hebrew (RTL).
- **Automatic updates are back**: signed updates from GitHub Releases, checked 12 s after launch, with a confirmation before installing and restarting. Manual check in *Preferences → Advanced → Updates* and in the tray.
- Desktop sensors that really report: microphone, camera and Do Not Disturb as binary sensors, plus active app, media status, CPU, memory, uptime, battery and Active / Idle status. Offline reports are queued in memory and retried.
- Smart Connect: 120 s cooldown between local and remote, *Prefer remote* option, immediate offline handling, live status in the window title and tray, confirmed by an authenticated WebSocket.
- Multi-server profiles, dashboard zoom, custom CSS presets, Picture-in-Picture, deep links, startup scripts with Safe Mode, and controller (gamepad) navigation for handhelds and TV setups.
- Your 1.x settings are imported on the first start (URLs, servers, CSS, scripts, sensors, language, window size). The old `config.json` stays on disk as a backup.

Installers are attached to that release:

| System | Requirements | File |
| --- | --- | --- |
| Windows 10 / 11 (x64) | Microsoft Edge WebView2 Runtime | `.exe` installer or `.msi` |
| macOS 11 or later (Apple Silicon and Intel) | WKWebView (built in) | `.dmg` (`aarch64` or `x64`) |
| Linux (x64) | WebKitGTK 4.1, GTK 3, libsoup 3, libayatana-appindicator3 | `.deb`, `.rpm` or `.AppImage` |

The builds are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper may warn on first start.

This is a ground-up rewrite, so the bugs tied to the old Electron code are gone with it, but I can't promise it is bug-free on every system and every dashboard. If something breaks, open an issue with your OS, the version shown in *Preferences → Advanced → About*, and the log exported from *Preferences → Advanced → Logs → Export* — that is the fastest way to get it fixed.

The user guide, configuration notes and troubleshooting pages are in the `docs` folder of the repository.
