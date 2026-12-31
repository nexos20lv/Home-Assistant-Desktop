# Home Assistant Desktop — User Guide

This guide walks through everyday use of Home Assistant Desktop 2.0. For technical detail, see the [documentation](docs/Home.md).

## 1. Install and first launch

Download the package for your system from the [Releases page](https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest) and install it. On first launch the **setup wizard** opens.

### The setup wizard

| Step | What to enter | Notes |
|---|---|---|
| 1. Local address | The address of Home Assistant on your home network, for example `homeassistant.local:8123` or `192.168.1.20:8123` | `http://` is added for you and trailing slashes are removed. *Test connection* checks the address before you continue. |
| 2. Remote address *(optional)* | The address used outside your home, for example `https://your-home.ui.nabu.casa` | Works with Home Assistant Cloud, DuckDNS, Cloudflare Tunnel or your own reverse proxy. Leave empty if you only connect at home. |
| 3. Access token *(optional)* | A long-lived token from Home Assistant | In Home Assistant: *your profile → Security → Long-lived access tokens → Create token*. The token enables live status, the sensors and the media keys. You can also add it later. |

Pick your language at the top right of the wizard at any time; the whole interface follows immediately. Click **Finish setup**: the dashboard opens in its own window.

> The token is stored in your system's secure storage (Keychain on macOS, Credential Manager on Windows, Secret Service on Linux). It is never shown in full again, not even in Preferences.

## 2. The window, the tray and the shortcuts

- **Dashboard window** — loads your Home Assistant interface directly. The title bar shows your server name and the live connection state: `Local`, `Remote` or `Offline`.
- **Closing the window** hides it to the tray; Home Assistant Desktop keeps running so sensors and media keys keep working. Use **Quit** in the tray menu to exit completely.
- **Tray icon** — *Open Home Assistant*, *Preferences…*, *Reload dashboard*, *Picture-in-Picture*, your servers (when you have more than one), *Notifications* (when notifications were shown: the last 10; click one to open the dashboard, or *Clear notifications*), *Check connection now*, *Check for updates…*, *Support the project*, *Reset configuration…* and *Quit*.
- **Global shortcut** — `Ctrl+Alt+H` (`Cmd+Alt+H` on macOS) shows or hides the window from any application. You can turn it off in *Preferences → System*.
- **Media keys** — play/pause, next track and previous track are sent to the media player entity set in *Preferences → Sensors*.

## 3. Preferences

Open Preferences from the tray menu. Each tab explains its options in one line. Nothing is applied until you click **Save changes** in the bottom bar.

- **Connection** — your local and remote URLs, *Smart Connect*, *Prefer the remote address*, and the startup page (the path opened when the dashboard loads, for example `/lovelace/home`). The card at the top shows the current state, the API status, the last check and a *Check now* button.
- **Sensors** — your access token (saved, replaceable or removable), the media player entity, what activity is reported (media activity, microphone, camera, active application, Do Not Disturb), how often (every minute, 5 minutes or 15 minutes) and *Power saver*.
- **Appearance** — *Theme* (System, Light, Dark) for the app windows, *Language*, *Dashboard zoom* (50 % to 200 %), a *Custom CSS preset* list, a *Custom CSS* box and a *Reload dashboard* button.
- **Servers** — add, rename, remove and activate server profiles. Each profile has its own local URL, remote URL, *Prefer remote* and *Smart Connect* switches. The active server is marked with a check.
- **System** — *Launch at startup*, *Global shortcut*, *Media keys* (always on), *Controller navigation*, startup scripts and *Safe mode*.
- **Advanced** — the application log (refresh, export, clear), updates (*Automatic updates*, *Check for updates*, *Install and restart*), version and folders, links, and *Reset and disconnect* to start over from the setup wizard.

### Keyboard shortcuts in Preferences

| Shortcut | Action |
|---|---|
| `Ctrl+S` / `Cmd+S` | Save changes |
| `Ctrl+1` … `Ctrl+6` / `Cmd+1` … `Cmd+6` | Switch between tabs |

A dot next to **Unsaved changes** appears at the bottom left whenever your edits differ from the saved settings. **Discard** puts everything back.

## 4. Smart Connect in practice

When Smart Connect is on, the app tests both your local and remote addresses:

1. If the local address answers, it is used — even if the remote one also works. Traffic stays on your network.
2. When local stops answering, the dashboard and the API move to the remote address.
3. When both fail, the state becomes **Offline**. Sensor reports are kept in a queue and sent when a connection returns.
4. After a switch between local and remote, the app waits **2 minutes** before switching back, so a flaky network cannot make the dashboard bounce between addresses. Going offline and coming back is not delayed.

If you prefer to always use the remote address (for example while travelling with a VPN), enable **Prefer the remote address** in *Connection*.

Full rules and timing: [docs/Smart-Connect.md](docs/Smart-Connect.md).

## 5. More than one Home Assistant server

In *Preferences → Servers*, click **Add a server**, give it a name, its local and remote URLs, then click the round button next to it (or **Use this server**) to make it active. Save. You can also switch directly from the tray's **Servers** submenu.

Each server keeps its own addresses and Smart Connect options. Switching servers navigates the dashboard to the new server and re-runs Smart Connect. The access token is shared by all profiles.

Details: [docs/Multi-Server.md](docs/Multi-Server.md).

## 6. Sensors in Home Assistant

With a token configured, the app creates entities prefixed with your computer's name (lowercase):

| Entity | Example value |
|---|---|
| `sensor.<pc>_desktop_status` | `Active` / `Idle` |
| `sensor.<pc>_desktop_cpu_usage` | `12` (%) |
| `sensor.<pc>_desktop_memory_usage` | `48` (%) |
| `sensor.<pc>_desktop_uptime` | `26.50` (hours) |
| `sensor.<pc>_desktop_active_app` | `Firefox` (Windows, macOS; Linux X11 and Hyprland) |
| `sensor.<pc>_desktop_media_status` | `In Use` / `Idle` |
| `binary_sensor.<pc>_desktop_microphone` | `on` / `off` (Windows, Linux) |
| `binary_sensor.<pc>_desktop_camera` | `on` / `off` (Windows, Linux) |
| `binary_sensor.<pc>_desktop_dnd` | `on` / `off` (Windows, GNOME on Linux) |
| `sensor.<pc>_desktop_battery` | `87` (%) — when a battery exists |

Example automation — pause the TV when a call starts on your computer:

```yaml
automation:
  - alias: Pause the TV when the microphone is in use
    triggers:
      - trigger: state
        entity_id: binary_sensor.my_pc_desktop_microphone
        to: "on"
    actions:
      - action: media_player.media_pause
        target:
          entity_id: media_player.living_room_tv
```

A new computer gets new entities; the old ones simply stop updating. Every entity and attribute is listed in [docs/Sensors.md](docs/Sensors.md).

## 7. Making the dashboard yours

- **Zoom** — move the *Dashboard zoom* slider and save. The dashboard scales immediately; 100 % is the default.
- **Custom CSS** — paste CSS into *Custom CSS*. It is injected when the dashboard loads, for example:

  ```css
  ha-card { border-radius: 18px; }
  ```

- **Presets** — choose a preset in *Custom CSS preset* to load its CSS into the box: Modern Inter Typography, OLED Pure Black, Kiosk Minimal, Frosted Glass or Cyberpunk Neon. Save to apply.
- **Your own preset files** — click *Open themes folder* and drop a `.css` file there. Start it with a comment such as `/* Theme: My Theme */` to name it in the list. Click the refresh icon in the list after adding a file.

The **Theme** setting (System, Light, Dark) only changes the setup and preferences windows; the Home Assistant interface keeps its own theme.

Details: [docs/Custom-Themes.md](docs/Custom-Themes.md).

## 8. Startup scripts

Under *Preferences → System → Commands*, add one shell command per line (up to 20). They run once when the app starts, for example `wakeonlan AA:BB:CC:DD:EE:FF`.

**Safe mode** is on by default. It blocks chained commands (`&&`, `||`, `;`, backticks) and destructive commands, then shows a confirmation listing what will run before anything starts. With Safe mode off, every line runs immediately. Scripts run with your user account and their output is not kept.

## 9. Deep links

Links of the form `ha-desktop:///lovelace/security` open that page in the dashboard window on your active server. Both `ha-desktop:///lovelace/security` and `ha-desktop://lovelace/security` work. Links to other addresses are refused and opened in your default browser instead.

## 10. Logs and troubleshooting

*Preferences → Advanced* shows the last 300 events (connections, switches, sensor errors, script launches). **Export** writes them to a text file of your choice; **Clear logs** empties the list. Logs never contain your token.

If a connection test fails:

| Message | What to check |
|---|---|
| The server did not answer in time | Is Home Assistant running? Is the address right? Are you on the same network or VPN? |
| Connection refused | Port (usually 8123) and the `http://` scheme for local addresses. |
| TLS certificate error | The certificate of this remote address is not trusted. |
| Host name cannot be resolved | Spelling of the host name; for `.local` names, your network's mDNS support. |
| Login required | The address works. If the API badge says *API not authenticated*, add or replace your token in *Preferences → Sensors*. |

More cases, including missing sensors, a blank dashboard, keychain warnings and Linux packages, are covered in [docs/Troubleshooting.md](docs/Troubleshooting.md).

## 11. Starting over

*Preferences → Advanced → Reset and disconnect* removes the saved settings and token, closes the windows and reopens the setup wizard. You can also use *Reset configuration…* in the tray menu.

## 12. Coming from version 1.x (Electron)

Install 2.0 and launch it: the app imports your old `config.json` automatically (addresses, servers, zoom, custom CSS, language, window size) and moves your API token into the OS keychain. The configuration folder is unchanged, so themes you added to `themes/` keep working.

Removed from 1.x: the *Quick Controls* widget, the biometric lock toggle, the frosted/OLED shell themes and the browser-mode DOM injection script. The old `config.json` stays on disk untouched as a backup. Everything that changed is listed in [docs/Changelog.md](docs/Changelog.md).

## 13. Updates

Home Assistant Desktop updates itself from GitHub Releases.

- **At startup**, about 12 seconds after launch, the app checks for a newer version when *Automatic updates* is on (the default). If one exists, a dialog shows the version and the release notes. Choose **Install and restart**, or **Later**.
- **Manually**, open *Preferences → Advanced → Updates* and click *Check for updates*. When a newer version is offered, click *Install and restart*. The tray menu also has *Check for updates…*.
- **During the update**, the app downloads the package, checks its signature, installs it and restarts. Your settings, servers, token and themes are kept.
- **Without an update**, the row shows *Up to date* with your version. If the check fails (no network, GitHub unreachable), it says so and nothing else happens.
- **Turn it off** with *Automatic updates* in *Preferences → Advanced*, then *Save changes*. Manual checks still work.

## 14. Controller (gamepad) navigation

A connected gamepad can drive the dashboard window, which is useful on handheld PCs and on a TV. It is on by default; switch it off in *Preferences → System → Controller navigation*.

| Control | Action |
| --- | --- |
| D-pad or left stick | Move the highlight |
| A | Select the highlighted item; hold A for more info on a card or row with an entity |
| X | More info |
| B | Close the open dialog, otherwise go back |
| Y | Open Assist |
| LB / RB | Previous / next view |
| LT / RT | Page up / page down |
| Right stick | Scroll |
| Menu | Toggle the sidebar |
| View | Toggle full screen |

The highlight moves between visible, clickable items: cards, buttons, links, tabs and fields. Navigation only reacts while the dashboard window has the focus.

## 15. Desktop notifications

Home Assistant Desktop can notify you when Home Assistant sends something new. A system notification appears and an entry is added to the tray menu under **Notifications**. Both need an access token (the WebSocket connection uses it).

In *Preferences → Sensors → Notifications*:

- **Desktop notifications** — the master switch (on by default).
- **Home Assistant notifications** — notify when Home Assistant creates a persistent notification (for example from an automation that calls `persistent_notification.create`).
- **Entity state changes** — type the entity ids to watch, separated by commas or new lines, for example `binary_sensor.front_door, alarm_control_panel.home`. A notification appears when one of them changes state (at most one every 5 seconds per entity).

Notifications that already existed before the app started are not shown again. The tray submenu keeps the last 10 notifications; click one to open the dashboard, or choose **Clear notifications**. Full details: [docs/Notifications.md](docs/Notifications.md).
