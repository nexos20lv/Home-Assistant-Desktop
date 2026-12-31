<div align="center">

  <img src="ui/assets/logo.svg" width="88" alt="Home Assistant Desktop logo">

  # Home Assistant Desktop

  **A fast, native Home Assistant client for Windows, macOS and Linux — rebuilt from scratch in Rust.**

  <a href="https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest"><img src="https://img.shields.io/github/v/release/nexos20lv/Home-Assistant-Desktop?style=for-the-badge&color=0a84ff" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-2ea44f?style=for-the-badge" alt="Platforms">
  <img src="https://img.shields.io/badge/Rust%20%2B%20Tauri%202-native-000000?style=for-the-badge&logo=rust" alt="Rust and Tauri 2">
  <img src="https://img.shields.io/badge/languages-8-8957e5?style=for-the-badge" alt="8 languages">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-f0b429?style=for-the-badge" alt="MIT license"></a>

  [Features](#features) • [Screenshots](#screenshots) • [Installation](#installation) • [Build from source](#build-from-source) • [Documentation](#documentation) • [Support](#support)

</div>

---

Home Assistant Desktop puts your dashboard in its own window, keeps you connected at home **and** away, and turns your computer into a real Home Assistant node: CPU, memory, uptime, battery, active app, microphone, camera, Do Not Disturb and media keys, all reported through the official REST and WebSocket APIs.

Version **2.0** is a complete rewrite of the original Electron app. The user interface is new, the core is written in Rust, and the renderer uses the system webview instead of a bundled browser.

## Why a rewrite?

| | Electron 1.x | Rust 2.0 |
|---|---|---|
| Runtime | Node.js + bundled Chromium | A single native binary running on the system webview (WebView2, WKWebView, WebKitGTK) |
| Memory and disk | Full browser engine shipped with the app | Small binary and the webview the OS already provides |
| Business logic | JavaScript spread across Electron processes | `crates/ha-core`, a standalone Rust crate with unit tests |
| Interface | Busy, inconsistent, hard-coded strings | One design system, light and dark themes, 8 languages including right-to-left Hebrew |
| Security | Token in a plain JSON file | Token in the OS keychain (Keychain, Credential Manager, Secret Service) with a protected fallback |
| Updates | `update-electron-app` toggle | Signed in-app updates from GitHub Releases; asks before installing and restarting, manual check in Preferences and in the tray |

## Features

- **Smart Connect** — tests your local and remote addresses and switches automatically. Local is always preferred when it answers. A 120-second cooldown stops flapping between local and remote, while going offline and coming back are immediate. The window title and the tray tooltip always show the current state: `Local`, `Remote` or `Offline`.
- **Three-step setup wizard** — local address, remote address, access token. Addresses are normalised (`homeassistant.local:8123` becomes `http://homeassistant.local:8123`), and you can test the connection before you finish.
- **Modern Preferences window** — Connection, Sensors, Appearance, Servers, System and Advanced, with one *Save changes* button, an unsaved-changes indicator, `Ctrl+S`, and keyboard navigation.
- **Multi-server profiles** — keep Home and Office side by side, each with its own local and remote URL and Smart Connect options. Switch from Preferences or directly from the tray menu.
- **Desktop sensors** — `sensor.*_desktop_cpu_usage`, `memory_usage`, `uptime`, `status`, `active_app`, `media_status`, `battery`, plus `binary_sensor.*_desktop_microphone`, `_camera` and `_dnd`. Reports are queued while offline and delivered when the connection returns. All sensors work on Windows, macOS and Linux (Linux: active app on X11 and Hyprland, Do Not Disturb on GNOME, microphone and camera from running applications).
- **Desktop notifications** — the WebSocket connection also listens for Home Assistant events: new persistent notifications and state changes of the entities you list (for example doors or the alarm) show a system notification and appear in the tray menu under **Notifications**. See [docs/Notifications.md](docs/Notifications.md).
- **Power Saver** — reports less often when the computer is idle or running on battery, without losing accuracy.
- **Media keys** — play/pause, next and previous track are forwarded to the media player of your choice.
- **Tray, global shortcut and Picture-in-Picture** — `Ctrl+Alt+H` (`Cmd+Alt+H` on macOS) shows or hides the window from any app; the tray keeps Home Assistant one click away and opens a small always-on-top Picture-in-Picture window.
- **Deep links** — `ha-desktop:///lovelace/security` opens that page on your active server. Any other URL is opened in your default browser instead.
- **Dashboard customisation** — zoom from 50 % to 200 %, your own CSS injected on load, five built-in presets (Modern Inter Typography, OLED Pure Black, Kiosk Minimal, Frosted Glass, Cyberpunk Neon) and custom presets read from your themes folder.
- **Automatic updates** — when the app starts it checks GitHub Releases for a newer signed version and asks before installing it and restarting. You can also check on demand from *Preferences → Advanced* or the tray menu (*Check for updates…*). Your settings are kept.
- **Controller (gamepad) navigation** — drive the dashboard with a gamepad on handheld PCs and TV setups: D-pad or left stick to move the highlight, A to select (hold for more info), B to go back, LB/RB to switch views, LT/RT to page, right stick to scroll. On by default; switch it off in *Preferences → System*.
- **Startup scripts with Safe Mode** — run simple shell commands at launch; Safe Mode blocks risky ones and asks for confirmation first.
- **Automatic migration from 1.x** — the new app reads the old `config.json`, imports your settings and moves your API token into the OS keychain. Nothing to re-enter.

## Screenshots

| Setup wizard | Preferences — light |
|---|---|
| ![Setup wizard](docs/screenshots/setup.png) | ![Preferences in light theme](docs/screenshots/preferences-light.png) |

| Preferences — dark | Right-to-left (Hebrew) |
|---|---|
| ![Preferences in dark theme](docs/screenshots/preferences-dark.png) | ![Preferences in Hebrew, right to left](docs/screenshots/preferences-rtl.png) |

| Sensors and token | Appearance and presets |
|---|---|
| ![Sensors settings](docs/screenshots/preferences-sensors.png) | ![Appearance settings](docs/screenshots/preferences-appearance.png) |

| Server profiles | Advanced, logs and updates |
|---|---|
| ![Server profiles](docs/screenshots/preferences-servers.png) | ![Advanced settings](docs/screenshots/preferences-advanced.png) |

## Installation

Download the latest build for your system from the [Releases page](https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest).

| System | Package | Requirements |
|---|---|---|
| Windows 10 / 11 | `.exe` installer (NSIS, with language selector and per-user / all-users choice) or `.msi` | Microsoft Edge WebView2, already present on Windows 10 and 11 |
| macOS 11+ (Apple Silicon and Intel) | `.dmg` (branded background) | One `.dmg` per architecture: `aarch64` for Apple Silicon and `x64` for Intel Macs. Xcode Command Line Tools are **not** needed to run the app |
| Linux | `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) or AppImage | WebKitGTK 4.1 and `libayatana-appindicator3` (present on Ubuntu 22.04+ with a desktop) |

The app is not yet signed with a paid certificate. On Windows, SmartScreen may ask you to confirm the first launch; on macOS, right-click the app and choose *Open* the first time.

Each release also includes `SHA256SUMS`, with the SHA-256 hash of every file. See [Verify a download](docs/Installation.md#verify-a-download) for the commands on Linux, macOS and Windows.

## Quick start

1. Launch the app. The setup wizard opens on first run.
2. **Local address** — for example `homeassistant.local:8123` or `http://192.168.1.20:8123`. Press *Test connection* if you want to check it now.
3. **Remote address** (optional) — for example `https://your-home.ui.nabu.casa`. Leave it empty if you only connect at home.
4. **Access token** (optional) — in Home Assistant open *your profile → Security → Long-lived access tokens → Create token*, then paste it here. The token unlocks live status, sensors and media keys. You can add it later in Preferences.
5. *Finish setup* saves everything and opens your dashboard.

## Desktop sensors at a glance

Entities are named after your computer (`My-PC` becomes `my_pc`). The full list, attributes and examples are in [docs/Sensors.md](docs/Sensors.md).

| Entity | What it reports |
|---|---|
| `sensor.<host>_desktop_status` | `Active` or `Idle` (after 5 minutes without input), with hostname, platform and active app as attributes |
| `sensor.<host>_desktop_cpu_usage` / `_memory_usage` / `_uptime` | CPU %, memory %, uptime in hours |
| `sensor.<host>_desktop_active_app` | The focused application (Windows and macOS) |
| `sensor.<host>_desktop_media_status` | `In Use` or `Idle`, with `microphone_active` and `camera_active` |
| `binary_sensor.<host>_desktop_microphone` / `_camera` | `on` while an app is using the microphone or camera (Windows) |
| `binary_sensor.<host>_desktop_dnd` | `on` while Do Not Disturb or Focus Assist is enabled (Windows) |
| `sensor.<host>_desktop_battery` | Battery percentage and charging state, on devices with a battery |

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+H` / `Cmd+Alt+H` | Show or hide the window from any application |
| `Ctrl+S` / `Cmd+S` | Save changes in Preferences |
| `Ctrl+1` … `Ctrl+6` / `Cmd+1` … `Cmd+6` | Jump to a Preferences tab |
| Media play/pause, next, previous | Sent to the configured `media_player` entity |

## Build from source

You need [Rust](https://rustup.rs) 1.77 or newer. The frontend is plain HTML, CSS and JavaScript: there is no Node build step.

```bash
# Run the app (debug build)
cargo run -p ha-desktop

# Run the core unit tests (settings, Smart Connect, URL and deep-link rules,
# sensor payloads, queue, clients)
cargo test -p ha-core

# Release binary: target/release/home-assistant-desktop
cargo build --release -p ha-desktop

# Installers and app bundles (needs the Tauri CLI, no global install required)
npx @tauri-apps/cli@2 build
```

Linux system packages (Debian/Ubuntu): `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`.
macOS: Xcode Command Line Tools. Windows: MSVC build tools, WebView2 and NSIS (for the installer).

Architecture, conventions and how to add a language, a command, a sensor or a theme are described in [docs/Development.md](docs/Development.md).

### Releases and automatic updates

Pushing a tag `vX.Y.Z` runs `.github/workflows/release.yml`: the core tests run first, then the bundles are built on Windows, macOS and Ubuntu 22.04 and attached to a draft GitHub release. The workflow also produces the signed update packages and the `latest.json` manifest that the in-app updater reads from `https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest/download/latest.json`.

Two repository secrets are needed for signing (**Settings → Secrets and variables → Actions**):

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | Content of the private key generated with `npx @tauri-apps/cli@2 signer generate -w had-updater.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Password of that key (leave unset if the key has no password) |

The matching public key is already in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). Keep the private key secret and backed up: without it, installed copies cannot verify new updates. Publish the draft release after checking the assets; the updater only sees published releases.

## Configuration folder

Settings live in the same folder as the Electron version:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\home-assistant-desktop` |
| macOS | `~/Library/Application Support/home-assistant-desktop` |
| Linux | `~/.config/home-assistant-desktop` |

It contains `settings.json`, `themes/` for your CSS presets, and `token.dat` only when the OS keychain is unavailable. The old `config.json` is imported once and then left untouched.

## Migrating from 1.x

Just install 2.0 and start it. On first launch it imports `config.json` (addresses, servers, theme, zoom, custom CSS, scripts, language, window size) and moves the stored token into the OS keychain. If you had a remote URL, Smart Connect is enabled with your existing preference.

Some things from 1.x are gone on purpose: the Electron runtime, the fake *Quick Controls* widget, the biometric lock toggle and the old frosted/OLED shell themes. See [docs/Changelog.md](docs/Changelog.md) for the complete list, and [docs/Troubleshooting.md](docs/Troubleshooting.md) if something from your old setup did not carry over.

## Documentation

| Guide | Contents |
|---|---|
| [Home](docs/Home.md) | Overview and feature tour |
| [Installation](docs/Installation.md) | Packages, requirements and first launch |
| [Configuration](docs/Configuration.md) | Every setting in the Preferences window |
| [Smart Connect](docs/Smart-Connect.md) | How local and remote failover works |
| [Multi-Server](docs/Multi-Server.md) | Server profiles and switching |
| [Sensors](docs/Sensors.md) | Entities, attributes, schedule and automation examples |
| [Custom Themes](docs/Custom-Themes.md) | App theme, zoom, CSS presets and your own CSS |
| [Power User](docs/Power-User.md) | Config files, deep links, shortcuts, startup scripts |
| [Troubleshooting](docs/Troubleshooting.md) | Common problems and their fixes |
| [Development](docs/Development.md) | Architecture, build, tests and contribution guide |
| [User Guide](USER_GUIDE.md) | A single walkthrough for everyday use |
| [Changelog](docs/Changelog.md) | What changed in every version |

## Support

Home Assistant Desktop is free and open source. If it saves you time:

[![Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-nexos20-ffdd00?style=for-the-badge&logo=buymeacoffee&logoColor=000000)](https://buymeacoffee.com/nexos20)

Bug reports and ideas are welcome on the [issue tracker](https://github.com/nexos20lv/Home-Assistant-Desktop/issues). When you report a problem, attach the log export from *Preferences → Advanced → Export*: it contains no token and no personal data beyond the entity names shown on screen.

## License

MIT © NeXoS_20. Home Assistant is a trademark of Nabu Casa, Inc. This project is not affiliated with Nabu Casa.
