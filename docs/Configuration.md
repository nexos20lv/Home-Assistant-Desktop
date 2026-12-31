# Configuration

All settings live in one window: **Preferences**. Open it from the tray menu (**Preferences…**). The window has six sections in the left navigation: **Connection**, **Sensors**, **Appearance**, **Servers**, **System** and **Advanced**.

Changes are kept in memory until you press **Save changes**. While something is pending, the footer shows *Unsaved changes* and the **Discard** button becomes active. Closing the window without saving drops the pending edits. **Save changes** saves every section at once.

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` / `Cmd+S` | Save changes |
| `Ctrl+1` … `Ctrl+6` (also with `Cmd`) | Jump to a section |

## Connection

| Setting | Key in `settings.json` | Default | Description |
| --- | --- | --- | --- |
| Local URL | `haUrl` | *(empty)* | Address used first on your local network. `http://` is added when the scheme is missing; trailing slashes are removed. |
| Remote URL | `remoteUrl` | *(empty)* | Address used away from home or as the Smart Connect fallback. |
| Smart Connect | `smartConnectEnabled` | `true` | Checks both addresses and switches automatically. See [Smart-Connect](Smart-Connect). |
| Prefer the remote address | `useRemote` | `false` | Always use the remote URL when it is set, even if the local URL answers. |
| Startup page | `startupPath` | *(empty)* | Path opened when the dashboard loads, e.g. `/lovelace/home`. Empty opens the root. |

The card at the top shows the active server, the current target (**Local**, **Remote** or **Offline**), whether the WebSocket API is authenticated, the address in use, the time of the last check, the number of queued sensor reports, and a **Check now** button.

The local and remote URLs shown here belong to the active server profile. Editing them also updates that profile when you save. If you manage several servers, the **Servers** section is the better place to edit them.

## Sensors

See [Sensors](Sensors) for the full entity list and timing rules.

- **Access token** — paste a long-lived access token to add or replace it. **Remove** clears it from the keychain and from the fallback file. Once saved, only a masked hint such as `••••abcd` is shown.
- **Media player entity** (`mediaPlayerEntity`, default `media_player.all`) — the `media_player` entity that receives play/pause, next and previous commands from the keyboard media keys.
- **Activity reported** — independent switches for **Media activity** (`reportMedia`), and its two sub-options **Microphone in use** (`reportMic`) and **Camera in use** (`reportCamera`), plus **Active application** (`reportActiveApp`, entity `sensor.<name>_desktop_active_app`) and **Do Not Disturb** (`reportDnd`). All are on by default.
- **Update interval** (`sensorIntervalMinutes`) — **Every minute** (default), **Every 5 minutes** or **Every 15 minutes**.
- **Power saver** (`powerSaverMode`, default off) — report at most every 15 minutes while on battery and not charging.

- **Notifications** — **Desktop notifications** (`desktopNotifications`, default on) is the master switch. **Home Assistant notifications** (`notifyPersistent`, default on) notifies new persistent notifications. **Entity state changes** (`notifyEntities`, default empty) is a comma- or new-line-separated list of entity ids (up to 20) whose state changes notify, at most once every 5 seconds per entity. See [Notifications](Notifications).

Coverage of the activity sensors depends on the platform (see [Sensors](Sensors)): Windows reports all of them; macOS reports the active application; Linux reports the active application on X11 and Hyprland, Do Not Disturb on GNOME, and microphone and camera use from running applications. The switches are kept in the settings file on every platform.

## Appearance

- **Theme** (`theme`, default `system`) — **System**, **Light** or **Dark**. It applies to the setup wizard and Preferences windows. The Home Assistant dashboard keeps its own Home Assistant theme.
- **Language** (`language`, default *System default*) — English, Français, Español, Deutsch, Italiano, Português, Nederlands or עברית. It applies to the app windows only, and Hebrew switches the layout to right-to-left.
- **Dashboard zoom** (`displayScale`, 50–200 %, default 100 %) — zoom applied to the dashboard window.
- **Custom CSS preset** — loads a preset from the themes folder into the CSS box below. **Open themes folder** opens the folder in your file manager.
- **Custom CSS** (`customCss`) — CSS injected into the dashboard page each time it loads and when you save. **Clear** empties the box. There are no template variables: the text is injected as written.
- **Reload dashboard** — reloads the dashboard window, which re-applies the saved CSS.

Details about presets and the themes folder are in [Custom-Themes](Custom-Themes).

## Servers

See [Multi-Server](Multi-Server). Each profile stores a name, a local URL, a remote URL, a **Prefer remote** switch and a **Smart Connect** switch. The radio button on a card selects the active server.

## System

| Setting | Key | Default | Description |
| --- | --- | --- | --- |
| Launch at startup | `autoLaunch` | `false` | Start the app when you sign in |
| Global shortcut | `globalShortcut` | `false` | Register `Ctrl+Alt+H` (`Cmd+Alt+H` on macOS) to show or hide the window from any application |
| Media keys | — | always on | Play/pause, next and previous track are forwarded to the selected media player |
| Controller navigation | `gamepadNavigation` | `true` | Drive the dashboard with a gamepad (D-pad or left stick to move, A to select, hold A for more info, B to go back, LB/RB for views). See [Power-User](Power-User#controller-navigation) for the full button map |
| Startup scripts | `startupScripts` | *(empty)* | Shell commands, one per line, run when the app starts |
| Safe mode | `startupScriptsSafeMode` | `true` | Filter risky commands and ask for confirmation before running |

If the global shortcut is already taken by another application, the app logs a warning in **Advanced → Application log** and keeps running without it. The media keys are always registered; when one of them is unavailable, an informational line is written to the log.

Startup scripts are run as your user account: `cmd /C <command>` on Windows and `sh -c <command>` on macOS and Linux. They run once, when the app finishes starting (not when you open Preferences). Up to 20 lines are used, empty lines are ignored. In Safe Mode:

- commands longer than 200 characters, chained commands (`&&`, `||`, `;`, backticks) and destructive commands (`rm -rf /`, `mkfs`, `shutdown`, `reboot`, `del /s`, `dd if=`, fork bombs, `format c:`) are skipped and logged;
- the remaining commands are listed in a confirmation dialog; they run only if you choose **Run scripts**.

Safe Mode is a guard rail, not a sandbox. Only add commands you trust.

## Advanced

- **Application log** — a ring buffer of recent events with time, level (`INFO`, `WARN`, `ERROR`) and message. **Refresh** reloads it, **Clear** empties it, **Export** writes a `.txt` file to the location you choose (the file dialog proposes your Downloads folder with a timestamped name `ha-desktop-logs-YYYYMMDD-HHMMSS.txt`). The log is kept in memory only and is lost when the app quits.
- **Updates** — *Automatic updates* (on by default): check GitHub Releases at startup and ask before installing. The row below shows the installed version, the last result (*Up to date*, *Version x.y.z is available*, errors, or *Not checked yet*) and a button: **Check for updates**, then **Install and restart** when a newer version exists. Updates are signed and verified before installation; see [Power-User](Power-User#automatic-updates).
- **About** — version, platform and architecture, configuration folder and themes folder paths, links to GitHub, the documentation and the support page.
- **Reset the app** — **Reset and disconnect** asks for confirmation, then removes the saved URLs, server profiles and access token, closes the dashboard and Preferences, and opens the setup wizard again. The tray menu has the same action under **Reset configuration…**; the old `config.json` is not imported again.

## Keyboard and mouse extras

- **Ctrl + mouse wheel** zooms the dashboard window; `Ctrl+0` resets the zoom (webview zoom, independent from *Dashboard zoom*).
- Links that point to a site other than your configured servers open in your default browser instead of the dashboard window.
- Clicking the tray icon opens the dashboard. `Alt+F4` or the close button hides the window to the tray while the app keeps running; use **Quit Home Assistant Desktop** in the tray menu to exit.

## The settings file

`settings.json` is written next to the old configuration file (see [Installation](Installation)). The keys are camelCase and match the table columns above, plus:

| Key | Description |
| --- | --- |
| `servers` | Array of `{id, name, localUrl, remoteUrl, useRemote, smartConnect}` |
| `activeServerId` | `id` of the active profile; `haUrl`, `remoteUrl`, `useRemote` and `smartConnectEnabled` mirror it |
| `window` | `{width, height, x, y, maximized}` — dashboard window geometry |
| `installId` | Random identifier created on first start, used as the `unique_id` prefix of the sensor entities |

Missing or invalid values are repaired on load: URLs are normalised, zoom is clamped to 50–200, unknown intervals fall back to 1 minute, unknown themes to `system`, unknown languages to `en`, and a single-server configuration without profiles gets a **Home** profile. Sensor entities keep stable `unique_id` values thanks to `installId`, so they survive a settings reset only if you keep that file.
