# Development Guide

This guide describes how Home Assistant Desktop 2 is built, how the pieces fit together, and how to extend it. It targets contributors working on version 2.x (Rust + Tauri v2). The 1.x Electron code base has been removed.

## Tech stack

| Layer | Technology |
| --- | --- |
| Backend / core logic | Rust (edition 2021, workspace version `2.0.0`) |
| Desktop shell | Tauri v2 (`tauri` 2.13, `tauri-build` 2.8) |
| Dashboard rendering | System webview: WebView2 (Windows), WKWebView (macOS), WebKitGTK 4.1 (Linux) |
| Setup and Preferences UI | Plain HTML, CSS and ES modules, no bundler, no Node.js at runtime |
| HTTP / WebSocket | `reqwest` 0.12 (rustls), `tokio-tungstenite` 0.30 |
| Secrets | `keyring` 4 (OS keychain), fallback file `token.dat` |
| System metrics | `sysinfo` 0.40, `battery` 0.7, `user-idle` 0.6 |

There is no JavaScript framework and no build step for the UI: `ui/` is shipped as-is and embedded into the binary by Tauri.

## Repository layout

```
Cargo.toml                  Workspace (crates/ha-core + src-tauri), release profile
crates/ha-core/             Pure logic, no GUI dependencies, unit-tested
  src/config.rs             Settings, ServerProfile, WindowState, normalize, legacy import
  src/urls.rs               URL normalization, validation, startup URL, WebSocket URL, deep links
  src/smart_connect.rs      Smart Connect decision table and 120 s anti-flap state machine
  src/ha.rs                 Home Assistant REST client (connection check, states, services)
  src/ws.rs                 Home Assistant WebSocket session (authentication handshake only)
  src/sensors.rs            Entity reports built from a desktop snapshot, effective interval
  src/platform.rs           CPU/RAM/uptime, idle time, battery, active app, mic/camera, DND
  src/queue.rs              Retry queue for sensor reports (FIFO, max 1000, backoff)
  src/logs.rs               In-memory log ring buffer (300 entries) and text export
  src/notify.rs             Desktop notification rules: watched entities, persistent notifications, dedupe, cooldowns
  src/scripts.rs            Startup script parsing and Safe Mode command checks
  src/secrets.rs            Token storage (keychain + fallback file) and masked hint
  src/paths.rs              Config folder, settings.json, legacy config.json, token.dat, themes/
src-tauri/                  Tauri v2 application crate "ha-desktop"
  build.rs                  tauri_build::build()
  tauri.conf.json           Product name, identifier, frontendDist ../ui, bundle settings
  capabilities/default.json Permissions for the "setup" and "preferences" windows
  icons/                    Generated from ui/assets/logo.svg (png, ico, icns)
  src/main.rs               Binary entry point (calls ha_desktop_lib::run)
  src/lib.rs                Plugins, tray, deep links, shortcuts, autostart, startup scripts, window events
  src/state.rs              AppState (settings, token, status, queue, revision channel, paths)
  src/commands.rs           IPC commands called by the UI
  src/tasks.rs              Background loops: Smart Connect, WebSocket, sensors, delivery queue
  src/windows.rs            Main, setup, preferences and PiP windows; navigation guard; titles; injected CSS and controller script
  src/tray.rs               Tray icon and menu
  src/update.rs             Updater plugin: startup and manual checks, prompt, install, restart
  src/notifications.rs      System notifications (tauri-plugin-notification) and the recent list shown in the tray
  src/themes.rs             Built-in CSS presets (embedded) and user themes from themes/
ui/                         Frontend embedded in the binary (frontendDist)
  index.html                Setup wizard (3 steps)
  preferences.html          Preferences window shell
  css/tokens.css            Design tokens, light and dark themes
  css/base.css              Reset and shared components (buttons, inputs, switch, segmented, badges)
  css/setup.css             Setup wizard layout
  css/preferences.css       Preferences layout
  js/api.js                 Bridge to Tauri (invoke/listen) with fallback to mock.js
  js/mock.js                In-memory mock used only outside Tauri (browser preview)
  js/i18n.js                Language list, resolveLanguage, t(), applyI18n()
  js/icons.js               Inline SVG icon set
  js/ui.js                  DOM helpers (escape, toast, switchControl, timeAgo, theme, paths)
  js/setup.js               Setup wizard logic
  js/preferences.js         Preferences logic (tabs, dirty state, save/discard)
  locales/translations.json Flat-key translations for 8 languages
themes/                     Built-in CSS presets (compiled into the binary via include_str!)
docs/                       Documentation
```

## Architecture

### `crates/ha-core`

Everything that is not UI or platform glue lives here. The crate has no Tauri, GTK or WebView dependency, so it compiles and is tested on any platform with `cargo test -p ha-core`.

| Module | Responsibility |
| --- | --- |
| `config` | `Settings`, `ServerProfile`, `WindowState` (serde, `camelCase`). `normalize()` clamps scale to 50–200, validates language, theme, intervals, server ids, window size and fills `install_id` (UUID v4). `from_legacy_json()` imports the Electron `config.json` (`haUrl`, `remoteUrl`, `shellTheme`, `windowBounds`, `servers`, …). `legacy_token()` extracts the old plain-text `apiToken`. `load_settings()` / `save_settings()` read and write atomically `settings.json`. |
| `urls` | `normalize_url`, `is_valid_http_url`, `origin_of`, `startup_url(base, path)`, `websocket_url` (`http→ws`, `https→wss`, `/api/websocket`), `deep_link_target` (maps `ha-desktop://…` onto the active server origin, rejects other origins and path traversal), `is_external_url_allowed` (http/https/mailto only). |
| `smart_connect` | Pure `desired_target()` decision table and the `SmartConnect` state machine that applies the cooldown. |
| `ha` | `build_client()` (rustls, user agent `HomeAssistantDesktop/<version>`), `check_connection()` (`GET /api/` with 7 s timeout; reachable when the status is 200–499; `authRequired` when 401/403), `post_state()` (`POST /api/states/<entity_id>`), `call_service()` (`POST /api/services/<domain>/<service>`). `ApiError` tells retryable errors (network, 5xx, 429) from permanent ones. |
| `ws` | `ws_session(url, token, options, on_event)`: connects to `/api/websocket`, sends the auth message, reports `Connected`, `Authenticated`, `AuthInvalid`, `Disconnected(reason)`; pings every 25 s and gives up after 45 s of silence. With `WsOptions` it subscribes to `persistent_notifications_updated` (id 1, plus `persistent_notification/get` id 2, read again after each update) and `state_changed` (id 3), and forwards `WsEvent::Event` and `WsEvent::Result`. |
| `notify` | Desktop notification rules: `parse_entity_list` (valid ids, dedupe, max 20), `state_change_notification`, `parse_persistent_notifications`, `SeenNotifications` (seed on first read), `Cooldowns` (5 s per entity). |
| `sensors` | `build_reports(snapshot, settings)` returns the list of entity states to POST; `effective_interval()` computes the reporting period. |
| `platform` | `Metrics` (CPU, memory), `hostname`, `idle_seconds`, `battery_info`, `active_app`, `media_in_use`, `dnd_active`, `collect_snapshot`. Platform-specific functions are selected with `cfg(windows)`, `cfg(target_os = "macos")` and `cfg(not(...))`; see below. |
| `queue` | `DeliveryQueue`: FIFO of failed sensor reports, capacity `MAX_QUEUE = 1000` (oldest dropped), `take_due` / `requeue`, exponential `backoff(attempts) = min(5 s × 2^attempts, 300 s)`. |
| `logs` | `LogBuffer`: ring buffer of `LOG_CAPACITY = 300` entries (`timestamp`, `level`, `message`, `details`), newest first through `recent()`, plain-text `export_text()`. |
| `scripts` | `parse_startup_scripts()` (one command per line, empty lines ignored, max 20 lines) and `is_command_safe()` (Safe Mode guard: max 200 chars, blocks `&&`, `||`, `;`, backticks and destructive patterns such as `rm -rf /`, `mkfs`, `shutdown`, `reboot`, `del /s`, `dd if=`, `format c:`). |
| `secrets` | Keychain entry with service `home-assistant-desktop` and account `ha-api-token` (same names as the Electron version, so existing users keep their token). Falls back to `token.dat` (mode 0600 on Unix) when no keychain is available. `hint()` returns a masked value like `••••abcd`. |
| `paths` | `config_dir()/home-assistant-desktop` on all platforms: `settings.json`, legacy `config.json`, `token.dat`, `themes/`. |

Machine-dependent code paths in `platform.rs`:

| Function | Windows | macOS | Linux |
| --- | --- | --- | --- |
| `active_app` | `GetForegroundWindow` + `QueryFullProcessImageNameW` (`windows-sys`), no PowerShell, no console window | `osascript` querying System Events for the frontmost process | `None` (reported as `Unknown`) |
| `media_in_use` | Registry `CapabilityAccessManager\ConsentStore\webcam` and `\microphone` (`winreg`) | `(false, false)` | `(false, false)` |
| `dnd_active` | Registry `Notifications\Settings`, `NOC_GLOBAL_SETTING_TOASTS_ENABLED == 0` | `false` | `false` |
| `idle_seconds` | `user-idle` (Windows API) | `user-idle` | `user-idle` over D-Bus |

### `src-tauri`

| File | Responsibility |
| --- | --- |
| `main.rs` | Calls `ha_desktop_lib::run()`. Sets `windows_subsystem = "windows"` in release builds to avoid a console window. |
| `lib.rs` | Loads settings (or imports the legacy `config.json` and migrates `apiToken` to the keychain), builds `AppState`, registers plugins (`single-instance`, `deep-link`, `global-shortcut`, `autostart`, `dialog`, `opener`, `updater`), exposes the 20 IPC commands, creates the tray, registers shortcuts, opens the main window or the setup wizard, schedules the startup update check (`update::spawn_startup_check`, 12 s after launch when `autoUpdate` is on), handles window events (close hides the main window to the tray, saves geometry; closing the wizard before setup exits the app) and runs startup scripts. |
| `state.rs` | `AppState`: `settings` (RwLock), `token` (RwLock), `logs`, `http` client, `smart` state machine, `status` (`NetStatus`), `revision` (tokio `watch` channel), `queue`, `paths`, `quitting`, `pending_deep_link`, `update` (`Mutex<UpdateCheck>`). `bump_revision()` notifies every background loop that settings changed. |
| `commands.rs` | `#[tauri::command]` functions and the `Bootstrap` payload (see IPC below). |
| `tasks.rs` | `start_services()` spawns four async loops and runs startup scripts. |
| `windows.rs` | Creates the windows, guards navigation (same-origin allowed, other http/https links open in the default browser), builds the init script (custom CSS + `window.__HAD_GAMEPAD__` + `ui/js/gamepad.js` embedded with `include_str!`), injects and updates custom CSS, toggles controller navigation at runtime (CustomEvent `had-gamepad`), applies zoom and theme, updates title and tray tooltip, persists window geometry (debounced 600 ms). |
| `tray.rs` | Tray icon `main-tray`: Open Home Assistant, Preferences…, Reload dashboard, Picture-in-Picture, Servers (checkable submenu, rebuilt on change), Check connection now, Check for updates…, Support the project, Reset configuration…, Quit. Left click shows the main window. |
| `update.rs` | `UpdateCheck { available, version, notes, currentVersion, lastChecked, error }` in `AppState.update`. `check(app, manual)` runs `app.updater()?.check()` (endpoint `.../releases/latest/download/latest.json`) and stores the result; `install(app)` runs `download_and_install` (signature verified against `plugins.updater.pubkey`) then `app.restart()`, so it never returns; `spawn_startup_check` waits 12 s and prompts with a native dialog (Later / Install and restart) when `autoUpdate` is on; `spawn_manual_check` backs the tray item and shows the outcome in a dialog. |
| `themes.rs` | `list(themes_dir, logs)`: built-in presets from `themes/*.css` via `include_str!` plus `*.css` files found in `<config>/themes`. A leading `/* Theme: Name */` comment gives the display name. |

### Windows created at runtime

| Label | URL | Size | Notes |
| --- | --- | --- | --- |
| `main` | External URL of the active Home Assistant server (startup path appended) | Saved in settings, default 1200×800, min 900×600 | Runs without Tauri IPC access (`capabilities/default.json` only covers `setup` and `preferences`). Custom CSS is injected with an initialization script and updated with `eval`. Closing hides the window to the tray. |
| `setup` | `index.html` | 940×640, not resizable | Closed automatically when `complete_setup` succeeds. |
| `preferences` | `preferences.html` | 1060×720, min 880×600 | |
| `pip` | External URL (same origin as the active server) | 420×260, always on top | Created on demand by the `toggle_pip` command, exposed as **Picture-in-Picture** in the tray menu. |

### Background tasks

All loops wait on the `revision` watch channel, so a saved setting, a server switch or a token change is picked up immediately instead of after the next timer tick.

| Loop | Period / wake-up | What it does |
| --- | --- | --- |
| `smart_connect_loop` | Every 300 s, or on revision change | Calls `evaluate_smart_connect()`: probes local and remote `/api/` in parallel (unless Smart Connect is off or "Prefer remote" is set), applies the decision, updates `NetStatus`, window title and tray tooltip, emits `status-changed` and navigates the main window when the target changes. |
| `ws_loop` | Reconnect after 8 s; waits 15 s when no URL or token is set | Opens a WebSocket to the active URL, updates `authenticated`, emits `status-changed` on change. When the target is `Offline` and the WebSocket authenticates, Smart Connect is re-evaluated immediately. |
| `sensor_loop` | Wakes every 10 s, posts when the effective interval has elapsed | Collects a snapshot on a blocking thread, builds reports, POSTs each one. Retryable failures go to the delivery queue; 401 is logged (throttled). Emits `sensors-reported`. |
| `queue_loop` | Every 10 s | Takes due reports from the queue and retries them against the current active URL, requeueing with backoff on failure. |

Smart Connect rules (`smart_connect.rs`, `tasks.rs`):

- "Prefer remote" forces the remote URL whenever one is configured.
- With Smart Connect off, the local URL is used if configured, otherwise the remote URL.
- With Smart Connect on, local wins when it answers, otherwise remote, otherwise `Offline`.
- The first switch is immediate. After a switch between Local and Remote, the opposite switch is blocked for 120 s. Transitions to or from `Offline` are always immediate.
- A URL change, a server switch or a reset clears the Smart Connect state (`reset()`).

Sensor reporting period (`sensors::effective_interval`): the configured interval (1, 5 or 15 minutes), at least 5 minutes when the machine has been idle for 15 minutes or more, and at least 15 minutes on battery (not charging) when Power Saver mode is on. The `sensors-reported` work itself only starts when a token is set and a base URL is known.

Startup scripts run once when `start_services()` starts the first time: `cmd /C <command>` on Windows with `CREATE_NO_WINDOW`, `sh -c <command>` elsewhere. In Safe Mode (default), lines that fail `is_command_safe()` are skipped and a confirmation dialog lists the remaining commands before anything runs.

### Settings and data flow

`save_settings` (the "Save changes" button in Preferences, `Ctrl/Cmd+S`) is the central write path:

1. The top-level URL fields are copied into the active server profile (`sync_into_active_server()`), then `normalize()` runs.
2. The command compares the new settings with the stored ones to detect URL, CSS, zoom, shortcut, autostart and active-server changes.
3. `TokenAction` is applied: `{ "type": "keep" }`, `{ "type": "set", "token": "…" }` or `{ "type": "clear" }`. The token never goes back to the UI once saved; only `tokenSet` and `tokenHint` are returned.
4. Settings are written to `settings.json`.
5. Side effects run only when needed: autostart registration, global shortcut registration, tray rebuild and Smart Connect reset, CSS/zoom/theme on the main window.
6. `bump_revision()` wakes the background loops. If a URL or the token changed, Smart Connect is re-evaluated; when the active server changed, the main window is navigated to the new server.
7. A fresh `Bootstrap` is returned to the UI.

## IPC

The frontend calls Rust through `call(command, args)` in `ui/js/api.js`, which uses `window.__TAURI__.core.invoke` (`withGlobalTauri: true`). Events are received through `listen(event, handler)`.

Commands (registered in `src-tauri/src/lib.rs` → `generate_handler!`):

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_bootstrap` | – | `Bootstrap` |
| `test_connection` | `url`, `token?` (`null` = use saved token, `""` = no token) | `{ ok, authRequired, code, error }` (`error`: `invalidUrl`, `timeout`, `tls`, `dns`, `refused`, `network`) |
| `complete_setup` | `localUrl`, `remoteUrl`, `token?`, `language?` | `Bootstrap` (errors: `missingUrl`, `invalidUrl`) |
| `save_settings` | `settings`, `tokenAction` | `Bootstrap` (errors: `missingUrl`, `invalidUrl`, `unknownServer`, `atLeastOneServer`, or a storage error) |
| `switch_server` | `id` | `Bootstrap` |
| `save_servers` | `servers`, `activeServerId` | `Bootstrap` |
| `check_now` | – | `NetStatus` |
| `get_logs` | – | `LogEntry[]` |
| `clear_logs` | – | – |
| `export_logs` | – | path of the saved file, or `null` when cancelled |
| `get_themes` | – | `ThemePreset[]` |
| `open_themes_folder` | – | folder path |
| `open_external` | `url` | – |
| `open_preferences` | – | – |
| `reload_main` | – | – |
| `toggle_pip` | – | – |
| `check_update` | – | `UpdateCheck` (runs a check even when `autoUpdate` is off; same shape as `Bootstrap.update`) |
| `install_update` | – | never returns on success: downloads, verifies, installs and restarts the app. Throws `noUpdate` when no update is pending. |
| `disconnect` | – | – (removes settings and token, closes the app windows and reopens the setup wizard) |
| `quit_app` | – | – |

Events:

| Event | Payload | Emitted by |
| --- | --- | --- |
| `status-changed` | `NetStatus { target, updatedAt, authenticated, activeUrl, serverName }` | `tasks.rs` when Smart Connect or the WebSocket changes the status |
| `sensors-reported` | number of reports posted | `tasks.rs` after a sensor round |

`Bootstrap` (all fields `camelCase`):

```json
{
  "settings": { "...": "Settings" },
  "tokenSet": true,
  "tokenHint": "••••abcd",
  "net": { "target": "local", "updatedAt": 0, "authenticated": true, "activeUrl": "", "serverName": "Home" },
  "logs": [],
  "themes": [{ "id": "modern-inter", "name": "Modern Inter Typography", "content": "/* … */", "custom": false }],
  "queueLen": 0,
  "update": { "available": false, "version": null, "notes": null, "currentVersion": "2.0.0", "lastChecked": null, "error": null },
  "app": { "version": "2.0.0", "platform": "linux", "arch": "x86_64", "configDir": "…", "themesDir": "…" }
}
```

`Settings` fields: `haUrl`, `remoteUrl`, `useRemote` (default `false`), `smartConnectEnabled` (`true`), `startupPath`, `servers[{ id, name, localUrl, remoteUrl, useRemote, smartConnect }]`, `activeServerId`, `displayScale` (100, 50–200), `customCss`, `startupScripts`, `startupScriptsSafeMode` (`true`), `reportMedia` (`true`), `reportDnd` (`true`), `reportMic` (`true`), `reportCamera` (`true`), `reportActiveApp` (`true`), `sensorIntervalMinutes` (1, 5 or 15; default 1), `powerSaverMode` (`false`), `autoLaunch` (`false`), `autoUpdate` (`true`), `desktopNotifications` (`true`), `notifyPersistent` (`true`), `notifyEntities` (`""`, normalised to `"a.b, c.d"`), `gamepadNavigation` (`true`), `globalShortcut` (`false`), `mediaPlayerEntity` (`media_player.all`), `theme` (`system`, `light` or `dark`), `language` (`""` = follow system), `window { width, height, x, y, maximized }`, `installId`.

When the app has a single server, `normalize()` creates a "Home" profile automatically; with more than one, `haUrl`/`remoteUrl`/`useRemote`/`smartConnectEnabled` mirror the active profile.

## Frontend

- `ui/index.html` + `ui/js/setup.js`: three steps (local URL, remote URL, access token). URLs are normalized on blur (`homeassistant.local:8123` → `http://homeassistant.local:8123`) with an inline hint, `test_connection` shows the result, `Enter` advances, and `complete_setup` is called with `{ localUrl, remoteUrl, token, language }`.
- `ui/preferences.html` + `ui/js/preferences.js`: six tabs (Connection, Sensors, Appearance, Servers, System, Advanced). Inputs carry a `data-bind` path such as `servers.0.localUrl`; `onBind()` writes into the in-memory `form` object. `isDirty()` compares `form` with the last saved copy (plus token draft and token action). "Save changes" calls `save_settings`, "Discard" restores the saved copy, and `Ctrl/Cmd+S` saves. `Ctrl/Cmd+1…6` switches tabs. Servers can be added, removed and activated; when the active server is edited, the top-level URL fields are kept in sync.
- Appearance changes preview immediately (`data-theme` on `<html>`), and the language selector re-renders all texts without reloading.
- `ui/js/api.js` exports `call`, `listen`, `isTauri` and `modKey` (`⌘` on macOS, `Ctrl` elsewhere). It never touches Tauri APIs directly.
- No inline scripts: every page loads a single ES module. `csp` is `null` in `tauri.conf.json` because the dashboard is a remote webview.

### Internationalisation

- `ui/js/i18n.js` holds `LANGUAGES` (code + native label) and `RTL = ['he']`. `resolveLanguage('')` falls back to `navigator.language`, then `en`.
- `ui/locales/translations.json` maps a language code to a flat object of dot-separated keys (`prefs.sensors.tokenHelp`). Values may contain `{name}` placeholders filled by `t(key, vars)`; missing keys fall back to English.
- Static markup uses `data-i18n`, `data-i18n-placeholder`, `data-i18n-title`, `data-i18n-aria`.
- `SUPPORTED_LANGUAGES` in `crates/ha-core/src/config.rs` validates the saved language.

Check that every key used in the UI exists in all eight languages (run from the repository root):

```bash
node -e '
const fs = require("fs");
const tr = JSON.parse(fs.readFileSync("ui/locales/translations.json", "utf8"));
const keys = new Set();
for (const f of ["ui/index.html", "ui/preferences.html", "ui/js/setup.js", "ui/js/preferences.js", "ui/js/ui.js", "ui/js/i18n.js"]) {
  const s = fs.readFileSync(f, "utf8");
  for (const m of s.matchAll(/data-i18n(?:-html|-title|-aria|-placeholder)?="([^"]+)"/g)) keys.add(m[1]);
  for (const m of s.matchAll(/\bt\(\s*[\x27"]([a-zA-Z0-9_.-]+)[\x27"]/g)) keys.add(m[1]);
}
let bad = 0;
for (const [lang, table] of Object.entries(tr)) {
  const missing = [...keys].filter((k) => table[k] === undefined);
  if (missing.length) { bad += missing.length; console.log(lang, "missing:", missing.join(", ")); }
}
console.log("checked", keys.size, "literal keys,", bad, "missing");
'
```

The script only checks literal keys; keys built at runtime (`prefs.nav.${id}`, `prefs.${tab}.title`, `status.${target}`, `prefs.sensors.interval${n}`, `prefs.appearance.theme_${id}`, `prefs.advanced.links*`) must be kept in sync by hand. Keep the `{placeholders}` identical across languages (the variable name may be localised in prose, but the key name must match).

### Previewing the UI in a browser

`ui/` is static, and `ui/js/api.js` falls back to `ui/js/mock.js` when `window.__TAURI__` is absent. To preview:

```bash
python3 -m http.server 3000 --directory ui
# open http://localhost:3000/index.html and http://localhost:3000/preferences.html
```

The mock keeps settings, token, logs, themes and status in memory and answers `get_bootstrap`, `test_connection`, `complete_setup`, `save_settings`, `check_now`, `get_logs`, `clear_logs`, `export_logs`, `get_themes` and `open_themes_folder`. Any URL containing `fail` or `unreachable` simulates a timeout in `test_connection`. Windows opened this way are not sized by Tauri, so resize the browser to 940×640 (setup) and 1060×720 (preferences) to see the real proportions. Neither the mock nor the preview is part of the shipped app behaviour.

## How-to

### Add a language

1. Add `{ code: 'xx', label: 'Native name' }` to `LANGUAGES` in `ui/js/i18n.js`; add the code to `RTL` if the language is right-to-left.
2. Add an `"xx"` block in `ui/locales/translations.json` with every key (copy `en` and translate; keep placeholders).
3. Add the code to `SUPPORTED_LANGUAGES` in `crates/ha-core/src/config.rs` (otherwise `normalize()` resets an unknown saved language to `en`).
4. Run the key-coverage script above and open the preview with `?` language selector set to the new language.

### Add an IPC command

1. Write `#[tauri::command] pub fn my_command(app: AppHandle, arg: String) -> Result<T, String>` in `src-tauri/src/commands.rs`. Use `app.state::<AppState>()` to reach settings, token, logs or the HTTP client.
2. Register it in the `tauri::generate_handler![…]` list in `src-tauri/src/lib.rs`.
3. Call it from the UI with `await call('my_command', { arg })` (argument names are converted to camelCase on the JS side). Add a case in `ui/js/mock.js` if the preview should support it.

### Controller navigation script

`ui/js/gamepad.js` is plain JS embedded in the binary (`include_str!`) and injected into the dashboard webview through the window init script; it uses no IPC and sends no data. It reads `window.__HAD_GAMEPAD__ = { enabled }` and listens to the `had-gamepad` CustomEvent dispatched by `apply_settings_to_main` when `gamepadNavigation` changes. Only the main frame runs it, and it only acts while `document.hasFocus()`. The Rust side only stores the setting and injects the script, so the navigation logic can be tested in a plain page with a mocked `navigator.getGamepads` (a `<ha-card data-entity="light.x">` element receives `hass-more-info` from hold A or X).
4. Only the `setup` and `preferences` windows can call commands; the main window shows the remote dashboard and has no IPC permission.

### Add a sensor

1. In `crates/ha-core/src/sensors.rs`, add the entity in `build_reports()` with `sensor.<host>_desktop_<name>` or `binary_sensor.<host>_desktop_<name>`, including `friendly_name`, `icon` and a `unique_id` built from `settings.install_id`.
2. Add a boolean to `Settings` in `config.rs` (with a default, a `report_*` mapping in `from_legacy_json` if relevant) and gate the report on it.
3. Collect the raw value in `platform.rs` (`Snapshot` field, `collect_snapshot`), using `#[cfg(...)]` variants that return a safe default on unsupported platforms.
4. Extend the unit tests in `sensors.rs` (entity id, payload, disabled case) and, if you added a `cfg` branch, check it compiles for the other targets.
5. In Preferences, add the toggle to `templateSensors()` in `ui/js/preferences.js` (bind to the new field), then add the matching label and help keys to all eight languages in `ui/locales/translations.json`.
6. Run `cargo test -p ha-core` and `cargo check -p ha-desktop`.

### Add a theme preset

1. Create `themes/<id>.css` starting with a title comment, for example `/* Theme: My Preset */`.
2. Add an entry `("<id>", "My Preset", include_str!("../../themes/<id>.css"))` to `BUILTIN` in `src-tauri/src/themes.rs`.
3. Rebuild. The preset appears under "Built-in presets" in Preferences → Appearance. User themes are dropped into `<config>/themes` as `.css` files and need no rebuild.

## Testing and checks

```bash
cargo test -p ha-core       # 62 unit tests (config, urls, smart_connect, ha, ws, sensors, queue, scripts, secrets, logs, platform, notify)
cargo check -p ha-desktop   # type-check the Tauri shell and its dependencies
cargo build -p ha-desktop   # link the debug binary: target/debug/home-assistant-desktop
```

`ha-core` tests cover the pure logic: settings normalization and legacy import, URL and deep-link validation, the Smart Connect decision table and cooldown, the REST client against a local mock server, the WebSocket session, sensor reports and intervals, the retry queue, Safe Mode command checks, token fallback and logs. There are also two small tests in `src-tauri/src/themes.rs` (run with `cargo test -p ha-desktop`).

Before opening a pull request:

- `cargo test -p ha-core` passes.
- `cargo check -p ha-desktop` builds without errors or new warnings.
- The i18n key-coverage script reports 0 missing keys.
- The UI has been looked at in the browser preview (light and dark, one RTL language, narrow width) or in a real build.

## Building

### Prerequisites

- Rust stable (edition 2021; recent stable toolchains such as 1.77+ are recommended).
- **Windows**: MSVC build tools (Visual Studio 2022 "Desktop development with C++"), WebView2 runtime (preinstalled on Windows 10/11), NSIS and/or WiX if you build installers.
- **macOS**: Xcode Command Line Tools (`xcode-select --install`).
- **Linux** (Debian/Ubuntu names): `build-essential`, `curl`, `wget`, `file`, `libssl-dev`, `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`. WebKitGTK 4.1 and GTK 3 are required at runtime.

The Tauri CLI is only needed for installers and icon generation:

```bash
npx @tauri-apps/cli@2 --version     # or: cargo install tauri-cli --version "^2"
```

### Build commands

```bash
# Debug run (compiles the app and opens the windows)
cargo run -p ha-desktop

# Release binary without installers
cargo build --release -p ha-desktop
# → target/release/home-assistant-desktop (home-assistant-desktop.exe on Windows)

# Installers (MSI/NSIS, DMG/app, .deb/.rpm/.AppImage)
npx @tauri-apps/cli@2 build
# → target/release/bundle/
```

`tauri.conf.json` uses `frontendDist: "../ui"` and defines no `beforeBuildCommand`: the UI files are read directly, and `cargo build` works without Node.js.

Release profile (`Cargo.toml`): `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

Release builds are produced in CI by `.github/workflows/release.yml`: the `test` job runs `cargo test -p ha-core`, then the `build` job runs `tauri-apps/tauri-action` on Windows, macOS (Apple Silicon on `macos-latest` and Intel x64 on `macos-15-intel`) and Ubuntu 22.04 and attaches the bundles, the signed updater packages and `latest.json`; the Ubuntu job also builds and attaches the Arch Linux package with `packaging/arch/build-pkg.sh` from the compiled binary; a final `checksums` job then writes `SHA256SUMS` for all release assets and uploads it to the release to a draft GitHub release when a `v*` tag is pushed (or the workflow is started manually). Signing requires the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and, if the key has a password, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; the matching public key is `plugins.updater.pubkey` in `tauri.conf.json`. A local copy of the generated key is in `.secrets/` (gitignored, never commit it). The updater only sees published releases.

### Application icon

The icons in `src-tauri/icons/` (PNG sizes, `icon.ico`, `icon.icns`) are generated from the SVG logo:

```bash
npx @tauri-apps/cli@2 icon ui/assets/logo.svg -o src-tauri/icons
```

Re-run this command after changing `ui/assets/logo.svg`, then rebuild.

## Notes and gotchas

- `Settings` is serialised in `camelCase`; the TypeScript-free UI relies on those exact names.
- The error strings returned by commands (`missingUrl`, `invalidUrl`, `unknownServer`, `atLeastOneServer`, `timeout`, `tls`, `dns`, `refused`, `network`) are mapped to translated messages in `ui/js/setup.js` (`errorText`) and `ui/js/preferences.js` (`saveError`). Add a translation key if you add a new error.
- The token is never sent back to the UI; do not add a command that returns it.
- The main window has no IPC access by design. Anything that must reach Rust goes through the tray or the Preferences window.
- `reset_config()` removes `settings.json` and the token, destroys the dashboard and Preferences windows and reopens the setup wizard; the process stays alive.
- Auto-update uses `tauri-plugin-updater` (`src/update.rs`). `settings.autoUpdate` only gates the startup check; the tray item and the Preferences button always run a manual check. `install` restarts the app with `app.restart()`, so code after it in that path is unreachable. Changing the public key means every installed copy is cut off from updates: keep the private key safe and never regenerate it without a reason.
- Cross-compiling from Linux to Windows or macOS is not supported out of the box because `ring` (pulled in by rustls) needs a C toolchain for the target; run `cargo check --target …` on the matching OS or in CI.
