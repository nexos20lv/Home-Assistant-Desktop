# Power User Guide

Everything in this page goes beyond the Preferences window: where the app stores its files, what the tray and global shortcuts do, and how to automate the app.

---

## Configuration folder

The app keeps the same folder name as the old Electron version, so your existing configuration is found automatically.

| System | Folder |
|---|---|
| Windows | `%APPDATA%\home-assistant-desktop` |
| macOS | `~/Library/Application Support/home-assistant-desktop` |
| Linux | `~/.config/home-assistant-desktop` |

| File | Purpose |
|---|---|
| `settings.json` | All settings (see the reference below) |
| `token.dat` | Access token fallback, written only when the OS keychain is unavailable |
| `themes\*.css` (`themes/*.css`) | Your custom dashboard CSS presets |
| `config.json` | Legacy Electron settings — read once for migration, never modified |

The exact paths are shown in **Preferences → Advanced → About**.

### settings.json reference

The file is written by the app, in camelCase. Close the app before editing it by hand; values are validated and corrected when loaded.

| Key | Default | Meaning |
|---|---|---|
| `haUrl` | `""` | Local URL of the active server |
| `remoteUrl` | `""` | Remote URL of the active server |
| `useRemote` | `false` | Always prefer the remote URL |
| `smartConnectEnabled` | `true` | Automatic Local / Remote failover |
| `startupPath` | `""` | Path appended to the URL when the dashboard opens |
| `servers` | `[]` | Server profiles: `{ id, name, localUrl, remoteUrl, useRemote, smartConnect }` |
| `activeServerId` | `""` | Id of the active server profile |
| `displayScale` | `100` | Dashboard zoom in percent (50–200) |
| `customCss` | `""` | CSS injected into the dashboard |
| `startupScripts` | `""` | Shell commands, one per line |
| `startupScriptsSafeMode` | `true` | Safe Mode for startup scripts |
| `reportMedia`, `reportMic`, `reportCamera`, `reportDnd`, `reportActiveApp` | `true` | Desktop sensor toggles |
| `sensorIntervalMinutes` | `1` | `1`, `5` or `15` |
| `powerSaverMode` | `false` | Slow down sensor reports on battery |
| `autoLaunch` | `false` | Launch at login |
| `autoUpdate` | `true` | Check GitHub Releases at startup and ask before installing an update |
| `desktopNotifications` | `true` | Desktop notifications (system toast + tray submenu) |
| `notifyPersistent` | `true` | Notify new Home Assistant persistent notifications |
| `notifyEntities` | `""` | Comma-separated entity ids whose state changes notify (up to 20) |
| `gamepadNavigation` | `true` | Controller (gamepad) navigation in the dashboard window |
| `globalShortcut` | `false` | Enable the global Ctrl+Alt+H shortcut (on when chosen in Preferences) |
| `mediaPlayerEntity` | `media_player.all` | Entity that receives media key commands |
| `theme` | `"system"` | `system`, `light` or `dark` (app windows) |
| `language` | `""` | Empty = follow the system; otherwise `en`, `fr`, `es`, `de`, `it`, `pt`, `nl`, `he` |
| `window` | `1200 × 800` | `{ width, height, x, y, maximized }` of the dashboard window |
| `installId` | generated | Persistent random id used in sensor `unique_id`s |

The top-level URL fields belong to the active server: saving in Preferences copies them into `servers[activeServerId]`.

### Access token storage

The token is stored in the operating system keychain under the service `home-assistant-desktop` and account `ha-api-token` (the same pair the Electron version used, so an existing token is reused). When no keychain is available, the app falls back to the plain file `token.dat` in the configuration folder and logs a warning. The token is never shown again in full: Preferences only show a masked hint (`••••` plus the last characters).

### Migration from the Electron version

When `settings.json` does not exist yet and `config.json` is found, the app imports it once: URLs, Smart Connect, startup path, custom CSS, startup scripts and their Safe Mode, sensor toggles, interval, power saver, auto launch, automatic updates, global shortcut, media player entity, zoom, window bounds, server profiles and the language. `shellTheme` is mapped to `light` or `dark`. The old plain-text `apiToken` is moved into the keychain (or `token.dat`) and `config.json` is left untouched.

---

## Tray icon and window

Closing the dashboard window hides it to the system tray; the app keeps running. Left-clicking the tray icon shows the window again. The tray menu contains:

| Item | Action |
|---|---|
| Open Home Assistant | Show and focus the dashboard |
| Preferences… | Open the Preferences window |
| Reload dashboard | Reload the Home Assistant page (re-applies the startup path) |
| Picture-in-Picture | Open or close the small always-on-top window |
| Servers | Submenu listing your server profiles; the active one is checked. Selecting one switches server immediately. |
| Check connection now | Run a Smart Connect check immediately |
| Check for updates… | Check GitHub Releases now; offers to install and restart when a newer version exists |
| Support the project | Open the author's support page in your browser |
| Reset configuration… | After a confirmation: remove settings and token and reopen the setup wizard |
| Quit Home Assistant Desktop | Quit completely |

The tray tooltip reads `Home Assistant Desktop — Local`, `— Remote` or `— Offline`, matching the dashboard window title (`Home Assistant Desktop — <server> · Local`).

### Automatic updates

- **Automatic updates** (on by default) runs a silent check 12 seconds after launch. When a newer version exists, a dialog shows the version and release notes with **Later** and **Install and restart**. The result is also logged (`Update available: vX.Y.Z`, `No update available`, `Update check failed`).
- **Preferences → Advanced → Updates** shows the installed version and the last result, with **Check for updates** and, when an update is available, **Install and restart**.
- **Check for updates…** in the tray menu runs the same check and reports the result in a dialog.
- Packages are downloaded from the GitHub release and verified against the public key in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) before installation. Then the app installs the package and restarts; `settings.json`, the token and your themes are untouched.
- The manifest is read from `https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest/download/latest.json`, so `github.com` (and its release download hosts) must be reachable. Only published releases are seen by the updater.

### Controller navigation

When `gamepadNavigation` is on (default), a controller can drive the dashboard window while it has the focus. The script (`ui/js/gamepad.js`) is embedded in the binary and injected into the dashboard page; it uses the browser Gamepad API and sends nothing over the network, and it does not use the Tauri IPC bridge.

| Control | Action |
| --- | --- |
| D-pad or left stick | Move the highlight to the nearest clickable item in that direction |
| A | Select the highlighted item; hold A for more info on the entity (cards, rows with an entity) |
| X | More info on the highlighted entity |
| B | Close the open dialog, otherwise go back in the dashboard history |
| Y | Open Assist (when the dashboard exposes the Assist entry) |
| LB / RB | Previous / next view tab |
| LT / RT | Page up / page down |
| Right stick | Scroll |
| Menu | Toggle the sidebar |
| View | Toggle full screen |

The highlight only visits visible, enabled items inside the viewport and follows Home Assistant's own markup: cards, tiles, buttons, icon buttons, tabs, list items, links and form fields. Turn it off in **Preferences → System → Controller navigation**; no restart is needed, the running dashboard reacts at once.

Only one instance runs: starting the app again focuses the existing window (a `--quit` command-line argument asks the running instance to quit). Links outside the configured Home Assistant servers always open in your default browser.

---

## Global shortcuts and media keys

| Shortcut | Scope | Action |
|---|---|---|
| `Ctrl+Alt+H` (`Cmd+Alt+H` on macOS) | Global, when **Global shortcut** is on | Show or hide the dashboard window from any application |
| `MediaPlayPause`, `MediaTrackNext`, `MediaTrackPrevious` | Global, always on | Send `media_player.play_pause`, `media_player.media_next_track` or `media_player.media_previous_track` to the configured **Media player entity** |
| `Ctrl+S` / `Cmd+S` | Preferences window | Save changes |
| `Ctrl+1` … `Ctrl+6` | Preferences window | Jump to a tab |

If a shortcut is already claimed by another program, the app logs a warning (`Global shortcut Ctrl+Alt+H is unavailable`, or an info entry for an unavailable media key) and carries on without it. Media keys need a token; without one, a key press is ignored and logged.

### Picture-in-picture

The PiP window is a small always-on-top 420 × 260 window showing the page currently open in the dashboard (or the startup page if the dashboard is not loaded). Toggle it from the tray menu with **Picture-in-Picture**. It uses the same dashboard zoom and the same injected custom CSS as the main window, and it is closed when the app resets its configuration or when you toggle it again. It needs at least one configured URL.

---

## Deep links

The app registers the `ha-desktop://` scheme at startup, so other programs, scripts and automations can open a page on your Home Assistant server. Both forms are accepted:

```
ha-desktop:///lovelace/home
ha-desktop://lovelace/security?tab=1
```

The path is appended to the origin of the currently active address (the one Smart Connect chose); the app never navigates to another host. A link that does not resolve to the same origin is rejected and logged (`Rejected deep link`). If the app is not configured yet, the last link is kept and opened once setup finishes.

Example: an automation on another machine can run `xdg-open "ha-desktop:///lovelace/security"` (Linux), `open "ha-desktop:///lovelace/security"` (macOS) or `start "" "ha-desktop:///lovelace/security"` (Windows) to bring the app up on that page.

---

## Startup page

**Preferences → Connection → Startup page** sets the path opened when the dashboard loads. Root is used when empty. Examples: `/lovelace/home`, `/lovelace/0`, `/energy`, `/history`.

---

## Startup scripts

**Preferences → System → Startup scripts** runs shell commands when the app starts, after the main window and the background services have started. They run once per app launch, not when the dashboard reloads.

- One command per line. Empty lines are ignored and at most 20 lines are used.
- Windows runs each line with `cmd /C` (without a console window); macOS and Linux run `sh -c`.
- Commands run with your user account and the app does not wait for them. **Their output is discarded**: nothing is captured, and no value can be reused in CSS or elsewhere.

### Safe Mode

**Safe mode** is on by default. With Safe Mode on:

1. Each line is checked first. Lines longer than 200 characters, lines containing chained commands (`&&`, `||`, `;`, backticks) and lines matching destructive patterns (`rm -rf /`, `mkfs`, `shutdown`, `reboot`, `del /s`, `dd if=`, `format c:`, fork bombs) are blocked and logged as `Blocked unsafe startup script`.
2. If at least one command remains, the app shows a confirmation dialog titled **Run startup scripts?** listing the commands, with the buttons **Skip** and **Run scripts**.
3. **Run scripts** executes them; **Skip** logs `Startup scripts skipped by user`.

This is a guard rail, not a sandbox. With **Safe mode** off, every line (still limited to 20) runs immediately at startup without confirmation. Only add commands you trust.

Examples:

```
wakeonlan AA:BB:CC:DD:EE:FF
python3 /home/leo/scripts/evening-lights.py
```

---

## Logs

**Preferences → Advanced → Logs** shows the last 300 events kept in memory: settings loaded, Smart Connect switches, WebSocket authentication, sensor delivery failures, blocked scripts, and so on. Logs are not written to disk and start again at each launch.

- **Export** opens a save dialog (default name `ha-desktop-logs-YYYYMMDD-HHMMSS.txt`) and writes the log there.
- The refresh icon reloads the list; the trash icon clears it (**Clear logs**).

---

## Reset

**Preferences → Advanced → Reset and disconnect** (or **Reset configuration…** in the tray) removes `settings.json`, clears the token from the keychain and `token.dat`, closes the dashboard and Preferences windows, and reopens the setup wizard. Your `themes/*.css` files are not deleted.
