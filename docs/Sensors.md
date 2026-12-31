# Desktop Sensors

Home Assistant Desktop reports the state of your computer to Home Assistant as regular entities. No HACS integration or custom component is needed: the app writes entity states through the Home Assistant REST API.

> Version 2.0 is a native rewrite in Rust. Entity ids now include your sanitized computer hostname (for example `sensor.my_pc_desktop_cpu_usage`) so several computers can report at the same time.

---

## Prerequisites

1. In Home Assistant: open your profile → **Security** → **Long-lived access tokens** → **Create token**. Copy the token immediately.
2. In the app: **Preferences → Sensors → Add a token**, paste it, then **Save changes**.
3. Make sure at least one activity toggle is on under **Activity reported** (all are on by default).

Without a token, no sensor is sent. The app still works as a dashboard; the status card shows **No token**.

---

## Entity naming

All entities use the computer hostname, cleaned as follows: trimmed, lowercased, only `a-z`, `0-9` and `_` kept, every other character replaced by `_`, leading and trailing `_` removed. If nothing remains, `unknown_pc` is used.

| Hostname | Prefix |
|---|---|
| `My-PC` | `my_pc` |
| `DESKTOP-01` | `desktop_01` |
| `MacBook-Pro-de-Leo` | `macbook_pro_de_leo` |

Every entity also carries a stable `unique_id` derived from the app's install id (a random identifier created at first launch and stored in `settings.json`), so entity ids can follow you in Home Assistant even if the hostname changes.

---

## Entity reference

`<host>` is the sanitized hostname described above.

### Core entities (sent on every report)

| Entity | State | Attributes | Platforms |
|---|---|---|---|
| `sensor.<host>_desktop_cpu_usage` | CPU load, `%` | `friendly_name`, `unit_of_measurement`, `icon` | Windows, macOS, Linux |
| `sensor.<host>_desktop_memory_usage` | Memory used, `%` | `total_memory_gb`, `free_memory_gb` | Windows, macOS, Linux |
| `sensor.<host>_desktop_uptime` | Uptime in hours, two decimals | `unit_of_measurement: h` | Windows, macOS, Linux |
| `sensor.<host>_desktop_status` | `Active` or `Idle` | `hostname`, `platform`, `arch`, `uptime_hours`, `is_idle`, `active_app`, `dnd_mode` | Windows, macOS, Linux |
| `sensor.<host>_desktop_battery` | Battery level, `%` | `status`: `charging`, `discharging`, `full` or `unknown` | Only when a battery exists |

`sensor.<host>_desktop_status` becomes `Idle` when no keyboard or mouse input was seen for at least 300 seconds (5 minutes). When the system cannot report idle time, the value is 0 and the status stays `Active`. On Linux, idle time comes from `user-idle` (X11), then Mutter's `IdleMonitor.GetIdletime` (GNOME on Wayland and X11) and then the `org.freedesktop.ScreenSaver` interface (KDE and others) through `gdbus`; a desktop that implements none of them reports `Active`.

### Active application

Enabled by **Active application** in **Activity reported**.

| Entity | State | Notes |
|---|---|---|
| `sensor.<host>_desktop_active_app` | Name of the foreground application (for example `firefox` or `Code`) | Sent only when **Active application** is on. `Unknown` when the name cannot be read. |

The same value is copied into the `active_app` attribute of `_desktop_status` (it reads `hidden` there when reporting is off). Reading the foreground app works on Windows and macOS. On Linux it reads the active X11 or XWayland window with `xprop` (`_NET_ACTIVE_WINDOW`, `_NET_WM_PID`) and the process name from `/proc/<pid>/comm`; on Hyprland `hyprctl activewindow -j` is used first. Other Wayland desktops (GNOME, KDE, Sway without XWayland) report `Unknown`.

### Media, microphone and camera

Enabled by **Media activity**.

| Entity | State | Attributes | Notes |
|---|---|---|---|
| `sensor.<host>_desktop_media_status` | `In Use` or `Idle` | `camera_active`, `microphone_active` | `In Use` when the microphone or the camera is being used |
| `binary_sensor.<host>_desktop_microphone` | `on` / `off` | icon | Sent when **Microphone in use** is on |
| `binary_sensor.<host>_desktop_camera` | `on` / `off` | icon | Sent when **Camera in use** is on |

Detection reads the Windows privacy settings (CapabilityAccessManager) on Windows. On Linux the microphone is `on` while a PulseAudio / PipeWire-Pulse client records a source (`pactl list short source-outputs`) or a process has a capture device open under `/dev/snd/pcmC*D*c`, and the camera is `on` while a process has a `/dev/video*` device open. Processes of other users are not visible, and PipeWire camera portals are not detected. On macOS these values are always `off` / `Idle`.

### Do Not Disturb

Enabled by **Do Not Disturb**. On Windows the state reflects whether notifications are disabled in Windows Settings (`SHQueryUserNotificationState` = `QUNS_QUIET_TIME`). On Linux it reads `gsettings get org.gnome.desktop.notifications show-banners` (GNOME; `false` means Do Not Disturb). On macOS and other Linux desktops the sensor is always `off`.

| Entity | State |
|---|---|
| `binary_sensor.<host>_desktop_dnd` | `on` / `off` |

### What is not reported

- No media title, artist, album or album art. The old Electron sensor list mentioned media metadata; version 2.0 only reports whether the microphone or camera is in use, and uses media keys as remote controls (see [Power-User](Power-User)).
- No microphone audio, camera images, keystrokes or window contents. Only the flags listed above.

---

## Reporting schedule

The **Update interval** setting offers **Every minute**, **Every 5 minutes** and **Every 15 minutes** (default: every minute). The sensor loop wakes every 10 seconds and sends a report when the interval has elapsed.

Two rules lengthen the interval automatically:

| Condition | Minimum time between reports |
|---|---|
| Idle for 900 seconds (15 minutes) | 5 minutes |
| **Power saver** on, running on battery, not charging | 15 minutes |

**Power saver** has no effect on a desktop without a battery. After waking, resuming or changing settings, a report is sent at the next loop wake (at most 10 seconds later).

---

## Delivery, offline mode and the queue

Each report is a `POST /api/states/<entity_id>` call with the token as a Bearer credential.

- **Accepted token, Home Assistant reachable:** states are updated immediately.
- **Token rejected (HTTP 401 or 403):** the report is dropped, not retried, and the log shows `Home Assistant rejected the access token (HTTP 401)` with the hint `Check the token in Preferences → Sensors`.
- **Network error, timeout, or any other HTTP error (4xx or 5xx):** the report is put in an in-memory queue (up to 1000 entries; the oldest entry is dropped when the queue is full) and retried in the background every 10 seconds with exponential backoff (10 s, 20 s, 40 s, … capped at 5 minutes).
- The queue lives in memory only: it is lost when the app quits. The **Connection** tab shows `N queued events` in the status card while entries are waiting.

Queue entries keep the address and token captured when they were queued.

---

## Connection status (WebSocket)

When a token is set, the app also opens the Home Assistant WebSocket API (`ws://` or `wss://` on the active address, path `/api/websocket`) and authenticates with the same token. This is used only for the status shown in the app:

- **Preferences → Connection** shows **API connected** (green), **API not authenticated** (amber) or **No token**.
- An authentication failure is logged as `Home Assistant rejected the access token` with the hint `Generate a new long-lived token in your Home Assistant profile`.
- The socket reconnects 8 seconds after a disconnect, and keeps itself alive with periodic pings. It also subscribes to `persistent_notifications_updated` (then asks for the list with `persistent_notification/get`) and `state_changed`; these events feed desktop notifications (see [Notifications](Notifications)), not sensors.

The WebSocket goes to the address chosen by Smart Connect; when Smart Connect falls back to the other address, the socket follows it. See [Smart-Connect](Smart-Connect).

---

## Example dashboard usage

```yaml
type: entities
title: My PC
entities:
  - entity: sensor.my_pc_desktop_status
  - entity: sensor.my_pc_desktop_active_app
  - entity: sensor.my_pc_desktop_cpu_usage
  - entity: sensor.my_pc_desktop_memory_usage
  - entity: binary_sensor.my_pc_desktop_microphone
  - entity: binary_sensor.my_pc_desktop_camera
  - entity: binary_sensor.my_pc_desktop_dnd
  - entity: sensor.my_pc_desktop_battery
```

Typical automation: turn the office lights off when `binary_sensor.my_pc_desktop_camera` has been `off` and `sensor.my_pc_desktop_status` has been `Idle` for 30 minutes.
