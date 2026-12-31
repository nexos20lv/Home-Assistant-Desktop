# Troubleshooting

---

## Start with the logs

Open **Preferences → Advanced → Logs**. The panel shows the last 300 events of the current session: settings loaded, Smart Connect switches, WebSocket authentication, sensor delivery failures, blocked scripts and more. Use **Export** to save them as a text file (a save dialog opens) so you can attach it to an issue, and **Clear logs** to start fresh.

Logs live in memory only and are lost when the app quits, so export them before quitting.

---

## Connection problems

### The status card says Offline

The status card in **Preferences → Connection** shows the current target: **Local**, **Remote** or **Offline**, with the address in use and the time of the last check.

1. Open the address in a browser on the same computer. If it does not load there either, the problem is the network or Home Assistant itself.
2. Check the port: `http://192.168.1.20:8123`, not `http://192.168.1.20`.
3. For HTTPS, make sure the certificate is valid and trusted by the system. The app rejects invalid or self-signed certificates.
4. Click **Check now** in the status card (or **Check connection now** in the tray) to retry immediately.

Smart Connect checks both addresses at launch, then every 5 minutes. After switching between Local and Remote, it will not switch back for 120 seconds (to avoid flapping when the signal is unstable). Going Offline, or coming back online, is immediate.

### Test connection errors

**Test connection** in the setup wizard shows one of these messages. The same error codes are used internally by Smart Connect checks.

| Message | Meaning and fix |
|---|---|
| Invalid address | The URL must start with `http://` or `https://` and contain a host name. The wizard adds `http://` automatically when the scheme is missing. |
| The server did not answer in time | No answer within 7 seconds. Check the address, the port, Wi-Fi/VPN and that Home Assistant is running. |
| TLS certificate error | The certificate is invalid, expired or self-signed. Use a trusted certificate or `http://` on the local network. |
| This host name cannot be resolved | Wrong spelling, or the name (for example `homeassistant.local`) is not announced on your network. Try the IP address. |
| The connection was refused | Something answered but refused the connection. Check the port and that Home Assistant accepts external connections. |
| Network error | Anything else: proxy, firewall, DNS or interface problem. |

An HTTP answer below 500 counts as reachable. A 401 or 403 answer is reported as reachable with **Login required**: that is normal for a fresh Home Assistant without a token, and the login page will load in the dashboard.

### The token is rejected

The status card shows **API not authenticated**, and the log contains `Home Assistant rejected the access token` or `Home Assistant rejected the access token (HTTP 401)`.

- The token was deleted in Home Assistant, or belongs to another user or another server.
- Create a new token in your profile → **Security** → **Long-lived access tokens**, then paste it in **Preferences → Sensors → Replace token** and save.
- A token works on one Home Assistant instance only. If you use several servers, keep in mind that the token is shared by all profiles.

### The dashboard is blank or shows an error page

- Reload it: tray menu → **Reload dashboard**, or **Preferences → Appearance → Reload dashboard**.
- Remove broken CSS: **Preferences → Appearance**, clear **Custom CSS**, save, then reload. A bad CSS rule usually does not blank the page, but it can hide elements.
- Check that the startup page exists: an empty **Startup page** opens the default dashboard.
- On a brand-new server, Home Assistant may show its onboarding page; finish it in the browser first.

---

## Smart Connect behaviour

| Symptom | Explanation |
|---|---|
| Stays on Remote at home | Local was tested first and did not answer. Check the local URL, the port and that the phone/computer is on the same network (guest Wi-Fi blocks local access). |
| Takes up to 2 minutes to go back to Local | Normal: Local ↔ Remote changes are rate-limited to one every 120 seconds. |
| Switches back and forth | The cooldown should prevent this. If it still happens, check the logs for `Smart Connect switched to` lines and fix the unstable address. |
| Always Remote | **Prefer the remote address** is on for the active server. Turn it off. |
| No failover at all | **Smart Connect** is off in the server settings: the app uses the local URL whenever one is set. |

Other settings that trigger an immediate re-check when saved: editing the local or remote URL, toggling Smart Connect or Prefer remote, and switching the active server.

---

## Sensors do not appear in Home Assistant

Check in this order:

1. **Is a token saved?** The status card must not show **No token**. Without a token, nothing is sent and nothing is queued.
2. **Which entity names?** Entities are built from your computer hostname: `sensor.<hostname>_desktop_cpu_usage`. For a PC named `My-PC`, look for `sensor.my_pc_desktop_cpu_usage` (see [Sensors](Sensors) for the cleaning rules).
3. **Are the matching toggles on?** **Active application**, **Media activity** (with **Microphone in use** and **Camera in use**) and **Do Not Disturb** control their own entities. `sensor.<host>_desktop_battery` only exists on a device with a battery.
4. **Platform limits.** Active application works on Windows, macOS and Linux (X11 and Hyprland). Microphone and camera work on Windows and Linux; Do Not Disturb works on Windows and GNOME. On macOS these entities stay `off`.
5. **Look at the logs**: `Sensor delivery failed, queued for retry` means the reports are waiting in the queue (the status card shows `N queued events`); `Home Assistant rejected the access token (HTTP 401)` means the token must be replaced.
6. **Wait for the interval.** The default interval is one minute; after 15 minutes idle it slows to one report every 5 minutes, and to one every 15 minutes with **Power saver** on battery.

Queued reports are kept in memory only: quitting the app loses them. The latest state is always sent again at the next report.

---

## Token and keychain

The token is stored in the system keychain. If the keychain is unavailable (typical on minimal Linux desktops without a secret service), the app logs `OS keychain unavailable; token saved to a local file` and writes `token.dat` in the configuration folder instead. The setting still works; the token is simply protected by file permissions only.

**Remove** in **Preferences → Sensors** clears the token from both places and takes effect when you click **Save changes**.

---

## Themes and CSS

- **A preset does nothing at first.** Selecting a preset only copies its CSS into the **Custom CSS** box. Click **Save changes**, then **Reload dashboard**.
- **My custom theme is missing from the list.** The file must end in `.css` and be in the folder opened by **Open themes folder**. Reopen the Preferences window to rescan the folder.
- **A CSS rule has no effect.** Home Assistant cards often live in shadow DOM: make selectors more specific and add `!important`. `{{...}}` template variables are not supported.
- **The app windows keep the wrong language.** Language is saved with **Save changes**; the setup wizard has its own language selector at the top right.

---

## Shortcuts and media keys

| Problem | Check |
|---|---|
| `Ctrl+Alt+H` does nothing | **Preferences → System → Global shortcut** must be on. If another program already owns the combination, the log shows `Global shortcut Ctrl+Alt+H is unavailable`: disable the other program or accept that the shortcut is unavailable. |
| Media keys do nothing | A token is required (the log says `Media key ignored: no access token configured` if not). Check the **Media player entity** exists in Home Assistant (`media_player.all` by default) and that the key is not grabbed by another player. Unavailable keys are logged at startup. |
| Picture-in-picture does not open | Choose **Picture-in-Picture** in the tray menu. It needs a configured local or remote URL; if the dashboard window is not loaded, it shows the startup page. |
| Launch at startup does nothing | Toggle **Launch at startup**, click **Save changes**. On Linux the desktop environment must allow autostart entries; on macOS the login item may need approval in System Settings → General → Login Items. |

---

## Startup scripts

- A script does not run in Safe Mode: the log shows `Blocked unsafe startup script` for chained commands (`&&`, `||`, `;`, backticks), lines over 200 characters and destructive patterns. The confirmation dialog also appears only when at least one command passed the check.
- **Skip** in the dialog means nothing runs for this launch.
- Scripts run once at app start, not when the dashboard reloads, and their output is not captured.
- There is a limit of 20 lines.

---

## Updates

| Problem | Check |
|---|---|
| *Could not check for updates* in Preferences or the tray | The check reads `https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest/download/latest.json`. Check your internet connection, a proxy or firewall blocking `github.com`, and retry later. The log keeps the technical reason (`Update check failed`). |
| No update is offered, but a newer release exists | The release must be **published** (not a draft) and must contain `latest.json` plus the signed packages, which the release workflow creates. Releases without the signing key do not include them. |
| *The update could not be installed* | Retry from **Preferences → Advanced → Updates**, or download the installer for your system from the Releases page. On Linux the AppImage and `.deb`/`.rpm` packages update differently: the AppImage replaces itself, while a `.deb`/`.rpm` install may need the new package from the Releases page. |
| Automatic updates are off or nothing happens at startup | Enable **Preferences → Advanced → Automatic updates** and click **Save changes**. The startup check runs 12 seconds after launch and asks before doing anything. The manual **Check for updates** button always works. |
| The app does not restart after an update | Start it again from the menu. On Windows the installer closes the app during installation. |

---

## Desktop notifications

| Problem | Check |
| --- | --- |
| No notification appears | **Preferences → Sensors → Notifications → Desktop notifications** must be on and a token must be set (the WebSocket needs it). The entity must be listed under **Entity state changes** as a valid id (`binary_sensor.front_door`), and the state value must change. |
| Nothing for persistent notifications | **Home Assistant notifications** must be on. Notifications that existed before the app started or connected are not replayed; only new ones notify. |
| System toast missing but the tray entry exists | Windows: Do Not Disturb is on. macOS: allow notifications for Home Assistant Desktop in System Settings → Notifications. Linux: the desktop needs a notification daemon (`org.freedesktop.Notifications`). The log shows `Could not show a desktop notification` when the system refused it. |
| Too many notifications for one sensor | The app already limits one notification per entity every 5 seconds. Watch the state value instead (`on`/`off`) or remove the entity from the list. |

---

## Platform notes

| System | Requirement |
|---|---|
| Windows 10 / 11 | Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and up-to-date Windows 10). |
| macOS 10.15+ | Built-in WebKit. The active application sensor uses `osascript`; macOS may ask for Automation permission. |
| Linux | WebKitGTK 4.1, GTK 3 and `libayatana-appindicator` (tray icon). Without the appindicator library the tray icon does not appear; the app still runs. Active app uses `xprop` (X11/XWayland) or `hyprctl` (Hyprland); Do Not Disturb uses `gsettings` (GNOME); idle time uses `user-idle` (X11) then `gdbus` (Mutter / `org.freedesktop.ScreenSaver`); microphone uses `pactl` or `/proc`; camera uses `/proc`. Missing tools simply leave that value at its default. |

On Linux, idle detection needs a desktop session that reports idle time (X11, GNOME Wayland through Mutter, or a KDE/ScreenSaver implementation); on other Wayland compositors `sensor.<host>_desktop_status` stays `Active`.

---

## Reset the app

**Preferences → Advanced → Reset and disconnect** (or **Reset configuration…** in the tray) asks for confirmation, then:

- deletes `settings.json` and clears the token from the keychain and `token.dat`,
- closes the dashboard and Preferences windows,
- opens the setup wizard again.

Your custom `themes/*.css` files are kept. If you want to start completely fresh, also delete the `home-assistant-desktop` folder in your configuration directory.

---

## Still stuck?

Export the logs (**Preferences → Advanced → Logs → Export**) and open an issue on GitHub with: your operating system, the app version (shown in **Advanced → About**), the log file, and what you expected to happen.
