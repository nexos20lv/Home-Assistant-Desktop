# Triage of open issues and pull requests for 2.0.0

Snapshot of the repository opened items (2026-12-31) and how they relate to the 2.0.0 rewrite.

| Item | Type | Verdict in 2.0.0 | Action |
| --- | --- | --- | --- |
| #17 Security hardening (run-script IPC, widget isolation, origins, innerHTML) | PR (Electron) | Superseded | Close, with comment |
| #16 Sensor loop doubled on early return | PR (Electron) | Superseded | Close, with comment |
| #15 Windows sensors: real values with one PowerShell run | PR (Electron) | Carried into 2.0: active app, mic/camera and battery already in `platform.rs`, DND now uses `SHQueryUserNotificationState` | Close, comment: shipped in 2.0 |
| #14 Windows & handheld fixes | PR (Electron) | Superseded | Close, with comment |
| #13 Controller (gamepad) navigation | PR (Electron) | Implemented in 2.0 (`ui/js/gamepad.js`, injected by `windows.rs`, toggle in Preferences → System) | Close, comment: shipped in 2.0 |
| #19 Black screen flash on app open | Issue | Retest on 2.0.0 | Comment, keep open until tested |
| #18 App icon option | Issue | Native title bar now; no icon option | Comment, close or convert to feature request |
| #12 App crash when minimized (Electron GPU/RAM) | Issue | Electron-specific | Comment, close pending retest on 2.0.0 |

## Why (checked against the 2.0.0 code)

- **#17** — `src-tauri/capabilities/default.json` gives IPC only to the `setup` and `preferences` windows; the main window has no IPC access. There is no script-execution command (20 commands, see `docs/Development.md`). Dynamic values in the UI are escaped (`esc()`), navigation is same-origin with other http/https links sent to the default browser, and deep links are validated against the active server origin (`crates/ha-core/src/urls.rs`). The Quick Controls widget and its preload do not exist any more.
- **#16** — `src-tauri/src/tasks.rs` runs one task per job; loops wait on the revision signal and never reschedule themselves.
- **#15** — `crates/ha-core/src/platform.rs`: Windows active app uses `GetForegroundWindow` + `QueryFullProcessImageNameW`; mic/camera read the per-app `ConsentStore` registry keys (`LastUsedTimeStop`); battery state comes from the `battery` crate; `dnd_active()` now calls `SHQueryUserNotificationState` and treats `QUNS_QUIET_TIME` as Do Not Disturb. No PowerShell.
- **#14** — updater is the signed Tauri updater with `latest.json`; Quit exits the app; title bar is the native one (`Home Assistant Desktop — <server> · <Local|Remote|Offline>`); zoom uses the webview zoom; Disconnect asks for confirmation; media keys are global shortcuts. `src-tauri/src/windows.rs`, `src-tauri/src/lib.rs`.
- **#13** — Re-implemented in 2.0 without Electron: `ui/js/gamepad.js` is embedded in the binary and injected into the dashboard webview; it uses the browser Gamepad API, sends nothing over IPC or the network, and only acts while the window has focus. Button map: D-pad/left stick move, A select (hold = `hass-more-info`), X more-info, B close dialog / history back, Y Assist, LB/RB views, LT/RT page, right stick scroll, Menu sidebar, View full screen. Setting `gamepadNavigation` (default on), toggle in Preferences → System.
- **#19** — The main window now loads the Home Assistant URL directly in a native window; the Electron shell page and custom title bar are gone. Not reproducible here; needs a test on real Windows 11.
- **#18** — The app icon is generated from `ui/assets/logo.svg` (blue rounded square, white house) and the top bar is the native window title bar. There is no setting for a custom icon.
- **#12** — The report describes the bundled Chromium GPU process; 2.0 uses WebView2 on Windows.

## Follow-ups for 2.0 (from this triage)

- Done in this round: DND via `SHQueryUserNotificationState` (#15) and controller navigation (#13, Rust/Tauri version).
- Still open, for a real Windows 11 machine with a 2.0.0 build: retest #19 (black flash) and #12 (crash while minimized).
- Optional: a "custom app icon" option (from #18) if users ask for it.
- Check controller navigation with a real gamepad on a handheld (DND sensor and `platform.rs` need a Windows build to run).

---

## Ready-to-paste comments (English)

### Close pull request #17

> Thanks for this security review; the findings were useful. 2.0.0 is a complete rewrite in Rust + Tauri, and the Electron code this PR patches (Quick Controls widget, `run-script` IPC, custom title bar, renderer) no longer exists. The issues are addressed or no longer applicable: the main window has no IPC access (IPC is limited to the `setup` and `preferences` windows in `capabilities/default.json`), there is no script-execution command, dynamic values in the UI are HTML-escaped, navigation is same-origin (other http/https links open in the default browser), and deep-link targets are validated against the active server origin. Closing as obsolete. If you want to review the new code, it lives in `crates/ha-core`, `src-tauri` and `ui`.

### Close pull request #16

> Thanks for the analysis and the fix. 2.0.0 is a complete rewrite in Rust + Tauri; the Electron sensor loop is gone. A single sensor task now wakes on a settings-change signal and never reschedules itself twice, so the doubling bug cannot occur. Closing as obsolete.

### Close pull request #15

> Thanks for this work — it is in 2.0, in Rust. 2.0 is a rewrite in Rust + Tauri: the active app comes from `GetForegroundWindow` plus the process path, mic and camera come from the per-app `ConsentStore` registry keys (no PowerShell, no console window), battery state comes from the `battery` crate, and Do Not Disturb now uses your approach: `SHQueryUserNotificationState` with the quiet-time state instead of `NOC_GLOBAL_SETTING_TOASTS_ENABLED`. Closing this PR as superseded, and thanks for the detailed diagnosis.

### Close pull request #14

> Thanks for this batch of fixes. 2.0.0 is a complete rewrite in Rust + Tauri, so the Electron code patched here is gone; every item is addressed or replaced in the new app: the updater is the signed Tauri updater with its own manifest (no Squirrel `RELEASES`), Quit exits fully, the window title bar is native, zoom is applied through the webview, Disconnect asks for confirmation, and media keys go through global shortcuts. Closing as obsolete.

### Close pull request #13

> Thanks for this and for testing it on the ROG Ally X. Your button map is now part of 2.0: since 2.0 is a Rust + Tauri rewrite, the Electron shell this PR patched is gone, so I re-implemented controller navigation in the new app (`ui/js/gamepad.js`, injected into the dashboard window) with the mapping you proposed: D-pad or left stick moves the highlight, A selects (hold A = more info), X = more info, B closes a dialog or goes back, Y opens Assist, LB/RB switch views, LT/RT page, right stick scrolls, Menu toggles the sidebar, View toggles full screen. It is on by default and can be switched off in Preferences → System → Controller navigation. Closing this PR as superseded; thank you for the work and for the testing notes.

### Issue #19 (black screen flash on app open)

> Thanks for the report. Version 2.0.0 is a complete rewrite in Rust + Tauri (system webview instead of Electron) and the old renderer, custom title bar and shell page are gone. The dashboard now loads directly in a native window, so the black flash may no longer happen. Could you install 2.0.0 from the Releases page and check? If you still see a flash, tell me the exact moment (at launch before the page appears, or when the window shows up) and your GPU and driver version.

### Issue #18 (app icon)

> Thanks for the suggestion. In 2.0.0 the app uses a new icon (blue rounded square with a white house, generated from `ui/assets/logo.svg`) for the taskbar and window, and the custom top bar of 1.x is replaced by the native window title bar, so there is no separate icon on an upper bar any more. There is no setting to change the app icon today. I am closing this; if you still want a "custom app icon" option on 2.0.0, open a new feature request and I will look at it.

### Issue #12 (crash when minimized)

> Thanks for the details. This report is against the Electron version. In 2.0.0 the bundled Chromium is gone and the dashboard runs in the system webview (WebView2 on Windows), so the GPU process behaviour you saw there no longer applies. Could you try 2.0.0 from the Releases page? If the app still crashes or keeps using memory while minimized for a while, open a new report with the log exported from Preferences → Advanced → Logs → Export. Closing for now; comment here if it still happens on 2.0.0.


