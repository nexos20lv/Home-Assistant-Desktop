# CLAUDE.md

Instructions for AI assistants and contributors working in this repository.

## What this project is

**Home Assistant Desktop 2.0** — a native desktop client for Home Assistant, written in **Rust + Tauri v2**. The old Electron implementation (Node.js main process, Chromium renderer, React-less HTML pages, `inject.js`) was removed in 2.0 and must not be brought back. If an old doc, snippet or memory mentions `src/main`, `src/renderer`, `package.json` scripts or `electron-store`, it is outdated.

- Repository: `nexos20lv/Home-Assistant-Desktop`
- Version: `2.0.1` (`Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` must stay in sync)
- License: MIT
- User-facing docs are in English (`README.md`, `USER_GUIDE.md`, `docs/`); the app itself is translated into 8 languages.

## Repository layout

```
Cargo.toml                 workspace: crates/ha-core + src-tauri
crates/ha-core/            all business logic, no GUI dependencies, unit-tested
  src/config.rs            Settings, ServerProfile, WindowState, normalisation, legacy import, load/save
  src/urls.rs              URL normalisation, allowed external links, startup URL, deep-link parsing
  src/smart_connect.rs     pure decision table + anti-flap state machine (120 s cooldown)
  src/ha.rs                REST client (connection test, POST /api/states/<entity>, service calls)
  src/ws.rs                WebSocket client (auth, ping/pong, reconnect)
  src/sensors.rs           sensor payloads, entity ids, interval rules (idle, Power Saver)
  src/platform.rs          CPU/RAM/uptime, idle time, battery, active app, mic/camera, DND
  src/queue.rs             offline delivery queue with backoff
  src/scripts.rs           startup-script parsing and Safe Mode checks
  src/secrets.rs           keychain token storage + token.dat fallback
  src/logs.rs              in-memory ring buffer (300 entries) and export text
  src/notify.rs            desktop notification rules: watched entity list, persistent notifications, dedupe, cooldowns
  src/paths.rs             config folder layout (shared with the Electron version)
src-tauri/                 Tauri shell: binary `home-assistant-desktop`
  src/lib.rs               plugin setup, tray, shortcuts, deep links, startup scripts, reset, run
  src/main.rs              thin entry point
  src/state.rs             AppState, NetStatus, shared handles
  src/tasks.rs             background loops: Smart Connect, WebSocket, sensors, queue
  src/commands.rs          20 IPC commands (get_bootstrap, save_settings, check_now, check_update, ...)
  src/windows.rs           main / setup / preferences / PiP windows, navigation guard, title
  src/tray.rs              tray icon, menu and events
  src/update.rs            updater plugin: startup/manual check, prompt, install, restart
  src/notifications.rs     system notifications (tauri-plugin-notification) + recent list shown in the tray menu
  src/themes.rs            built-in CSS presets (embedded) + custom files from the themes folder
  tauri.conf.json          frontendDist ../ui, withGlobalTauri, identifier com.nexos20.hadesktop
  capabilities/default.json  permissions for the setup and preferences windows
  icons/                   generated from ui/assets/logo.svg (do not edit by hand)
ui/                        vanilla HTML + CSS + ES modules, NO bundler, NO npm dependencies
  index.html + js/setup.js           setup wizard window
  preferences.html + js/preferences.js  preferences window
  css/tokens.css           design tokens (light + dark). Use variables, never raw colours
  css/base.css             shared components (buttons, inputs, switch, segmented, badges, toasts)
  css/setup.css, css/preferences.css
  js/{api,i18n,ui,icons,mock}.js     bridge, translations, DOM helpers, inline SVG icons, browser mock
  locales/translations.json         flat dot-keys for en, fr, es, de, it, pt, nl, he
themes/*.css               built-in dashboard presets, embedded with include_str! by themes.rs
docs/, USER_GUIDE.md       user and developer documentation
.github/workflows/release.yml     CI: tests + Tauri bundles on Windows, macOS and Ubuntu
```

## Commands

```bash
cargo test -p ha-core          # 62 unit tests, the main safety net
cargo check -p ha-desktop      # fast type check of the Tauri shell
cargo run -p ha-desktop        # run the app (needs the frontend in ui/, no build step)
cargo build --release -p ha-desktop   # target/release/home-assistant-desktop
npx @tauri-apps/cli@2 build    # installers/bundles for the current OS
npx @tauri-apps/cli@2 icon ui/assets/logo.svg -o src-tauri/icons   # regenerate icons
```

There is no `npm install`, no Vite, no TypeScript and no JS test runner. Do not add a frontend toolchain.

## Architecture rules

1. **Logic belongs in `crates/ha-core`.** If a rule can be tested without a window (URL handling, switching decisions, payload shapes, interval maths, parsing), put it in `ha-core` with unit tests and keep the Tauri layer thin.
2. **`ha-core` must not depend on Tauri or GTK.** Platform-specific code uses `#[cfg(windows)]`, `#[cfg(target_os = "macos")]`, `#[cfg(unix)]` inside `platform.rs`.
3. **Rust settings are `snake_case`, the JSON/TS boundary is `camelCase`** (`#[serde(rename_all = "camelCase")]`). The frontend sends and receives camelCase only.
4. **The frontend is plain ES modules.** `window.__TAURI__.core.invoke` through `ui/js/api.js`; one HTML file per window; no inline scripts (CSP is currently `null` in `tauri.conf.json`, do not make it stricter without testing the dashboard URL load).
5. **Secrets never cross to the UI.** Commands return `tokenSet` and `tokenHint` (last 4 characters), never the token. The token lives in the OS keychain, with `token.dat` in the config folder only as a fallback.
6. **Config folder compatibility is intentional**: `dirs::config_dir()/home-assistant-desktop`, `settings.json` now, `config.json` from Electron is read once for migration. Do not rename the folder.
7. **Dashboard window loads the Home Assistant URL directly** (`WebviewUrl::External`). The Preferences, Setup and PiP windows load local pages. Never inject UI chrome into the Home Assistant dashboard; custom CSS only is injected on load and on save.
8. **Background work runs in four loops** (`tasks.rs`): Smart Connect every 300 s, WebSocket session with reconnect, sensor reporting, queue flush every 10 s. They wake early when `AppState::bump_revision()` is called after a settings change. Keep it that way instead of spawning new tasks per action.
9. **Smart Connect semantics are covered by tests** (`smart_connect.rs`): ok = HTTP 200..499, local preferred, `useRemote` forces remote, first switch immediate, Local↔Remote flips blocked for 120 s after a switch, transitions to/from Offline immediate. Do not change the rule without changing the tests and `docs/Smart-Connect.md`.
10. **Sensors**: entities are derived from the sanitised hostname (`safe_hostname`). CPU, memory, uptime, status, battery are `sensor.*`; microphone, camera and DND are `binary_sensor.*`. Status is `Idle` after 300 s without input. Idle ≥ 900 s forces at least 5 min between reports; Power Saver on battery forces at least 15 min. Windows reports every activity sensor, macOS the active app, and Linux the active app (X11 `xprop`, Hyprland `hyprctl`), microphone (PulseAudio/PipeWire `pactl` or `/dev/snd/pcm`), camera (`/dev/video*`) and DND (GNOME `gsettings`); idle time on Linux falls back from X11 to Mutter `IdleMonitor` and `org.freedesktop.ScreenSaver` through `gdbus`. `docs/Sensors.md` is the reference table.
11. **Desktop notifications**: `ha_core::notify` holds the pure rules (entity list `parse_entity_list`, `state_change_notification`, `parse_persistent_notifications`, `SeenNotifications`, `Cooldowns`). The WebSocket session (`ha_core::ws::ws_session` with `WsOptions`) subscribes to `persistent_notifications_updated` (id 1, then `persistent_notification/get` id 2) and `state_changed` (id 3) and forwards `WsEvent::Event` / `WsEvent::Result`; `tasks.rs` filters with the current settings and calls `crate::notifications::show`, which sends the system notification through `tauri-plugin-notification`, pushes to the recent list (10 entries) and refreshes the tray menu (`Notifications (N)` submenu). Persistent notifications already present on connect are seeded, not replayed.

## UI conventions

- **Design tokens first**: colours, radii, shadows and focus rings come from `ui/css/tokens.css` (`--surface`, `--text-2`, `--accent`, ...). Both light and dark themes must look right; test dark mode for any new component.
- **Layout primitives** in `preferences.css`: `.section`, `.section-title`, `.card`, `.row` (+ `.stack`, `.indent`, `.is-disabled`), `.card-foot`. New settings must reuse them.
- In `preferences.js`, the view is re-rendered from `state.form` (a deep clone of the settings) on every structural change. Inputs use `data-bind="path"` (dot paths such as `servers.0.localUrl`), buttons use `data-action="..."`, and all rendering goes through the `row()` / `toggleRow()` / `switchControl()` helpers. Escape every dynamic value with `esc()`.
- Icon-only buttons need `aria-label` and `title`; inputs need a `<label>`/`aria-label`. Focus states use `--focus`.
- Direction-agnostic CSS: use `margin-inline-start`, `padding-inline-end`, `inset-inline-end`; RTL is checked by switching the language to Hebrew. URLs, tokens, paths and logs stay left-to-right (`unicode-bidi: plaintext`, `.log-view { direction: ltr }`).
- The real windows are 940×640 (setup, not resizable), 1060×720 with a 880×600 minimum (preferences) and 900×600 minimum (dashboard). Both local pages also have a narrow fallback below 760 px; keep it working.

## i18n rules

- `ui/locales/translations.json` holds 8 languages (`en`, `fr`, `es`, `de`, `it`, `pt`, `nl`, `he`) with flat dot keys and `{name}` placeholders. English is the fallback.
- HTML uses `data-i18n`, `data-i18n-placeholder`, `data-i18n-title`, `data-i18n-aria`. JS uses `t('key', { vars })`. Dynamic families (`prefs.<tab>.title`, `prefs.nav.<id>`, `status.<target>`, `prefs.sensors.interval<N>`, `prefs.appearance.theme_<id>`) are built with template strings.
- **Every key must exist in all 8 languages with the same placeholders.** After changing UI text, run the key coverage and placeholder checks from `docs/Development.md`.
- Copy must describe what the code actually does. Do not promise features that do not exist (for example CSS template variables such as `{{output}}`, playback metadata, or a built-in script allow-list): earlier drafts did, and they were removed.

## Testing and checks

- Run `cargo test -p ha-core` after touching `ha-core`. Add or update a test when you change a rule.
- Run `cargo check -p ha-desktop` after touching `src-tauri` or the command surface.
- For UI changes, verify in a browser preview: serve `ui/` statically and open `index.html` / `preferences.html`. When `window.__TAURI__` is absent, `ui/js/mock.js` answers every command. Look at light, dark, Hebrew (RTL) and narrow widths before calling it done.
- Cross-compiling from Linux to Windows/macOS is not supported in CI-less environments because the TLS crate needs a native C toolchain; the release workflow builds on real Windows, macOS and Ubuntu runners.

## Release process

- Update the version in `Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and add an entry to `docs/Changelog.md`.
- Push a tag `vX.Y.Z`. `.github/workflows/release.yml` runs the core tests, builds bundles plus the signed updater packages and `latest.json` on Windows, macOS (arm64 on `macos-latest`, Intel x64 on `macos-15-intel`) and Ubuntu 22.04 with `tauri-apps/tauri-action`, and attaches them to a draft GitHub release. The same job builds the Arch package with `packaging/arch/build-pkg.sh` and uploads it with `gh release upload` (tags only). Custom installer art lives in `src-tauri/installer/` (DMG background, NSIS header/sidebar). A final `checksums` job (needs `build`, tags only) downloads every asset of the release, writes `SHA256SUMS` (SHA-256 of each file, `sha256sum` format) and uploads it to the release. Publish the draft after checking the assets: the in-app updater only sees published releases.
- Signing needs two repository secrets: `TAURI_SIGNING_PRIVATE_KEY` and, if the key has a password, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The matching public key is `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. A local copy of the generated key lives in `.secrets/` (gitignored; never commit it, never paste it in a chat or an issue).
- Icons come from `ui/assets/logo.svg`; never edit `src-tauri/icons/*` by hand.

## Known pitfalls

- `AppState` holds `RwLock`/`Mutex` values; a poisoned lock is recovered with `unwrap_or_else(|e| e.into_inner())` throughout the code. Keep that style.
- `save_settings` normalises URLs, syncs the top-level `haUrl`/`remoteUrl`/`useRemote`/`smartConnectEnabled` with the active server, and forces a navigation + Smart Connect re-evaluation when the active server changes. Do not bypass it from the UI.
- On close, the dashboard window hides to the tray unless `AppState.quitting` is set. Setup exits the app when closed without a configured URL.
- The media keys are registered as global shortcuts (`MediaPlayPause`, `MediaTrackNext`, `MediaTrackPrevious`) and call `media_player` services with the token. `globalShortcut` controls only the toggle shortcut; the media keys are always registered.
- Automatic updates run through `tauri-plugin-updater`. `update::check` stores its result in `AppState.update` (also returned in `Bootstrap.update`), `update::install` downloads, verifies the signature and calls `app.restart()`, so it never returns. The startup check runs 12 s after launch when the `autoUpdate` setting is on; the tray item and Preferences → Advanced use the same functions. The manifest endpoint is `https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest/download/latest.json`.
- `ui/js/mock.js` is a preview-only stub. It must never be imported by Rust or relied on for behaviour.
