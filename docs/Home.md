# Home Assistant Desktop 2 — Documentation

Home Assistant Desktop is a native desktop client for Home Assistant, written in **Rust** with **Tauri 2**. It shows your dashboard in the operating system webview (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux), with no bundled browser engine.

Version 2 is a full rewrite of the earlier Electron app. It keeps your settings and server profiles, imports them on first start, and adds a redesigned setup wizard, Preferences window and tray menu.

## What the app does

- **Dashboard window** — opens your Home Assistant page directly, remembers its size and position, and is restored with the window.
- **Smart Connect** — checks the local and remote addresses and switches automatically to the one that answers. See [Smart-Connect](Smart-Connect).
- **Server profiles** — keep several Home Assistant servers, each with its own local and remote URL, and switch between them from Preferences or the tray. See [Multi-Server](Multi-Server).
- **Desktop sensors** — CPU, memory, uptime, battery, media activity, microphone, camera, active application and Do Not Disturb, reported to Home Assistant as `sensor.*` and `binary_sensor.*` entities. See [Sensors](Sensors).
- **Desktop notifications** — new Home Assistant persistent notifications and state changes of chosen entities show a system notification and appear in the tray menu. See [Notifications](Notifications).
- **Global shortcut and media keys** — `Ctrl+Alt+H` (`Cmd+Alt+H` on macOS) shows or hides the window; the keyboard media keys control a media player entity.
- **Deep links** — `ha-desktop://` links open a page of the active server. See [Power-User](Power-User).
- **Customisation** — system, light or dark app theme, 8 languages (including right-to-left Hebrew), dashboard zoom, CSS presets and custom CSS. See [Custom-Themes](Custom-Themes).
- **Startup scripts** — run shell commands when the app starts, with a Safe Mode that filters risky commands and asks for confirmation.
- **Automatic updates** — checks GitHub Releases at startup, asks before installing a newer signed version and restarts; a manual check is in Preferences → Advanced and in the tray menu.
- **Controller navigation** — a gamepad can move, select and go back in the dashboard (handheld PCs, TV); toggle in Preferences → System.
- **Tray menu** — open the window, open Preferences, reload the dashboard, open a Picture-in-Picture window, switch server, check the connection now, support the project, reset the configuration, quit.

## Documentation map

| Page | What it covers |
| --- | --- |
| [Installation](Installation) | Downloads, system requirements, first start, where files are stored |
| [Configuration](Configuration) | Every setting in the Preferences window |
| [Smart-Connect](Smart-Connect) | How the local/remote switch works, timings and status |
| [Multi-Server](Multi-Server) | Server profiles and how to switch between them |
| [Sensors](Sensors) | Entity list, options, reporting schedule and limits |
| [Notifications](Notifications) | Desktop notifications, watched entities and tray list |
| [Custom-Themes](Custom-Themes) | CSS presets, the themes folder and dashboard injection |
| [Power-User](Power-User) | Deep links, shortcuts, startup scripts, logs, PiP |
| [Troubleshooting](Troubleshooting) | Common problems and where to look |
| [Development](Development) | Project layout, building from source, tests |
| [Changelog](Changelog) | What changed in version 2 |

## Architecture at a glance

```
crates/ha-core   Rust library: settings, URL rules, Smart Connect, REST/WebSocket
                 clients, secrets, sensors, delivery queue, startup scripts, logs
src-tauri        Tauri shell: windows, tray, IPC commands, background tasks
ui/              Setup wizard and Preferences: plain HTML, CSS and ES modules
themes/          Built-in CSS presets, embedded in the binary
```

There is no Node build step for the interface: `ui/` is served as static files by the app itself.

## Quick start

1. Install the app for your platform — see [Installation](Installation).
2. On first start, the setup wizard asks for your **local URL**, an optional **remote URL** and an optional **long-lived access token**.
3. Open **Preferences** from the tray menu to configure sensors, appearance, servers and system options.
