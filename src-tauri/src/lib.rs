//! Home Assistant Desktop — Tauri application.
//!
//! The dashboard is shown in a native system webview (WebView2, WKWebView or
//! WebKitGTK). All application logic lives in Rust (`ha-core` + this crate).

pub mod commands;
pub mod notifications;
pub mod state;
pub mod tasks;
pub mod themes;
pub mod tray;
pub mod update;
pub mod windows;

use ha_core::config::{load_settings, save_settings, Settings};
use ha_core::logs::LogBuffer;
use ha_core::paths as app_paths;
use ha_core::scripts::{is_command_safe, parse_startup_scripts};
use ha_core::secrets;
use state::{AppPaths, AppState, NetStatus};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const TOGGLE_SHORTCUT: &str = "CommandOrControl+Alt+H";
const MEDIA_SHORTCUTS: [(&str, &str); 3] = [
    ("MediaPlayPause", "media_play_pause"),
    ("MediaTrackNext", "media_next_track"),
    ("MediaTrackPrevious", "media_previous_track"),
];

fn load_initial_settings(paths: &AppPaths, logs: &LogBuffer) -> (Settings, Option<String>) {
    match load_settings(&paths.settings) {
        Ok(Some(settings)) => {
            logs.info("Settings loaded", None);
            (settings, None)
        }
        Ok(None) => match std::fs::read_to_string(&paths.legacy) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(value) => {
                    let settings = Settings::from_legacy_json(&value);
                    let token = Settings::legacy_token(&value);
                    if save_settings(&paths.settings, &settings).is_ok() {
                        logs.info("Imported settings from the previous version", None);
                    }
                    (settings, token)
                }
                Err(error) => {
                    logs.warn("Ignoring unreadable legacy settings", Some(error.to_string()));
                    (Settings::default(), None)
                }
            },
            Err(_) => (Settings::default(), None),
        },
        Err(error) => {
            logs.error("Could not read settings, starting fresh", Some(error));
            (Settings::default(), None)
        }
    }
}

/// Show and focus the main window, or open it (or the setup wizard).
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else if let Err(error) = windows::open_main_window(app) {
        app.state::<AppState>()
            .logs
            .warn("Could not open the dashboard window", Some(error.to_string()));
    }
}

/// Hide the main window when visible, otherwise show it.
pub fn toggle_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = window.hide();
        } else {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    } else {
        show_main(app);
    }
}

fn on_global_shortcut(app: &AppHandle, shortcut: &Shortcut) {
    if let Ok(toggle) = TOGGLE_SHORTCUT.parse::<Shortcut>() {
        if toggle == *shortcut {
            toggle_window(app);
            return;
        }
    }
    for (name, service) in MEDIA_SHORTCUTS {
        if let Ok(parsed) = name.parse::<Shortcut>() {
            if parsed == *shortcut {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { send_media_key(&app, service).await });
                return;
            }
        }
    }
}

async fn send_media_key(app: &AppHandle, service: &str) {
    let state = app.state::<AppState>();
    let base = tasks::active_base(&state);
    let Some(token) = state.token() else {
        state.logs.info("Media key ignored: no access token configured", None);
        return;
    };
    if base.is_empty() {
        return;
    }
    let entity = state.settings().media_player_entity;
    let payload = serde_json::json!({ "entity_id": entity });
    if let Err(error) =
        ha_core::ha::call_service(&state.http, &base, &token, "media_player", service, &payload).await
    {
        state.logs.warn(
            format!("Media key call failed ({service})"),
            Some(error.describe()),
        );
    }
}

/// Register (or re-register) the optional toggle shortcut and the media keys.
pub fn sync_shortcuts(app: &AppHandle) {
    let state = app.state::<AppState>();
    let enabled = state.settings().global_shortcut;
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    if enabled {
        match TOGGLE_SHORTCUT.parse::<Shortcut>() {
            Ok(shortcut) => {
                if let Err(error) = manager.register(shortcut) {
                    state.logs.warn(
                        "Global shortcut Ctrl+Alt+H is unavailable",
                        Some(error.to_string()),
                    );
                }
            }
            Err(error) => state
                .logs
                .warn("Invalid global shortcut", Some(error.to_string())),
        }
    }
    for (name, label) in [
        ("MediaPlayPause", "play/pause"),
        ("MediaTrackNext", "next track"),
        ("MediaTrackPrevious", "previous track"),
    ] {
        if let Ok(shortcut) = name.parse::<Shortcut>() {
            if let Err(error) = manager.register(shortcut) {
                state
                    .logs
                    .info(format!("Media key {label} is unavailable"), Some(error.to_string()));
            }
        }
    }
}

/// Enable or disable launch at login so it matches the setting.
pub fn sync_autostart(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt as AutostartExt;
    let state = app.state::<AppState>();
    let wanted = state.settings().auto_launch;
    let manager = app.autolaunch();
    let current = manager.is_enabled().unwrap_or(false);
    if wanted == current {
        return;
    }
    let result = if wanted { manager.enable() } else { manager.disable() };
    if let Err(error) = result {
        state.logs.warn(
            "Could not update launch at startup",
            Some(error.to_string()),
        );
    }
}

/// Open a `ha-desktop://` link on the active server.
pub fn handle_uri(app: &AppHandle, raw: &str) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if !settings.is_configured() {
        *state.pending_deep_link.lock().unwrap_or_else(|e| e.into_inner()) = Some(raw.to_string());
        return;
    }
    let status = state.status();
    let base = if !status.active_url.is_empty() {
        status.active_url
    } else {
        settings.preferred_url()
    };
    match ha_core::urls::deep_link_target(raw, &base) {
        Some(target) => {
            if app.get_webview_window("main").is_some() {
                windows::navigate_main(app, &target);
                show_main(app);
            } else if let Err(error) = windows::open_main_window(app) {
                state.logs.warn("Could not open the dashboard window", Some(error.to_string()));
                return;
            } else {
                windows::navigate_main(app, &target);
            }
            state.logs.info("Opened deep link", Some(target));
        }
        None => state.logs.warn("Rejected deep link", Some(raw.to_string())),
    }
}

fn spawn_script(command: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let child = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", command])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?
    };
    #[cfg(not(windows))]
    let child = std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .spawn()?;
    std::thread::spawn(move || {
        let mut child = child;
        let _ = child.wait();
    });
    Ok(())
}

fn execute_scripts(logs: &LogBuffer, lines: &[String]) {
    for line in lines {
        match spawn_script(line) {
            Ok(()) => logs.info("Started startup script", Some(line.clone())),
            Err(error) => logs.warn(
                "Could not start startup script",
                Some(format!("{line}: {error}")),
            ),
        }
    }
}

/// Run the startup scripts, asking for confirmation in Safe Mode.
pub fn run_startup_scripts(app: AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let lines = parse_startup_scripts(&settings.startup_scripts);
    if lines.is_empty() {
        return;
    }
    if settings.startup_scripts_safe_mode {
        let mut runnable = Vec::new();
        for line in lines {
            if is_command_safe(&line) {
                runnable.push(line);
            } else {
                state.logs.warn("Blocked unsafe startup script", Some(line));
            }
        }
        if runnable.is_empty() {
            return;
        }
        let detail = runnable.join("\n");
        let dialog_app = app.clone();
        app.dialog()
            .message(format!("These commands will run now:\n\n{detail}"))
            .title("Run startup scripts?")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Skip".into(),
                "Run scripts".into(),
            ))
            .show(move |confirmed| {
                if confirmed {
                    let state = dialog_app.state::<AppState>();
                    execute_scripts(&state.logs, &runnable);
                } else {
                    dialog_app
                        .state::<AppState>()
                        .logs
                        .info("Startup scripts skipped by user", None);
                }
            });
    } else {
        execute_scripts(&state.logs, &lines);
    }
}

/// Remove the saved configuration and reopen the setup wizard.
pub fn reset_config(app: &AppHandle) {
    let state = app.state::<AppState>();
    let _ = secrets::clear(&state.paths.token_fallback);
    if let Err(error) = std::fs::remove_file(&state.paths.settings) {
        if error.kind() != std::io::ErrorKind::NotFound {
            state
                .logs
                .warn("Could not remove the settings file", Some(error.to_string()));
        }
    }
    *state.token.write().unwrap_or_else(|e| e.into_inner()) = None;
    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = Settings::default();
    state.smart.lock().unwrap_or_else(|e| e.into_inner()).reset();
    *state.notifications.lock().unwrap_or_else(|e| e.into_inner()) = std::collections::VecDeque::new();
    state.notify_cooldowns.lock().unwrap_or_else(|e| e.into_inner()).clear();
    state.persistent_seen.lock().unwrap_or_else(|e| e.into_inner()).reset();
    state.set_status(NetStatus::offline(String::new()));
    *state.last_report.lock().unwrap_or_else(|e| e.into_inner()) = None;
    state.queue.lock().unwrap_or_else(|e| e.into_inner()).take_due(
        std::time::Instant::now() + std::time::Duration::from_secs(86_400),
    );
    for label in ["main", "pip", "preferences"] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.destroy();
        }
    }
    let _ = tray::refresh(app);
    let _ = windows::open_setup_window(app);
    state.logs.info("Configuration reset", None);
    state.bump_revision();
}

pub fn run() {
    let paths = AppPaths {
        settings: app_paths::settings_path(),
        legacy: app_paths::legacy_config_path(),
        token_fallback: app_paths::token_fallback_path(),
        themes_dir: app_paths::themes_dir(),
    };
    let logs = LogBuffer::default();
    let (settings, legacy_token) = load_initial_settings(&paths, &logs);
    let mut token = secrets::load(&paths.token_fallback);
    if let Some(legacy) = legacy_token {
        if token.is_none() {
            match secrets::store(&legacy, &paths.token_fallback) {
                Ok(in_keychain) => {
                    if !in_keychain {
                        logs.warn(
                            "OS keychain unavailable; token saved to a local file",
                            None,
                        );
                    }
                }
                Err(error) => logs.warn("Could not migrate the access token", Some(error)),
            }
            token = Some(legacy);
        }
    }
    let state = AppState::new(
        settings,
        token,
        logs,
        paths,
        env!("CARGO_PKG_VERSION").to_string(),
    );

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            for arg in &args {
                if arg.starts_with("ha-desktop://") {
                    handle_uri(app, arg);
                }
            }
            if args.iter().any(|arg| arg == "--quit") {
                app.state::<AppState>().quitting.store(true, Ordering::SeqCst);
                app.exit(0);
                return;
            }
            show_main(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        on_global_shortcut(app, shortcut);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::test_connection,
            commands::complete_setup,
            commands::save_settings,
            commands::switch_server,
            commands::save_servers,
            commands::check_now,
            commands::get_logs,
            commands::clear_logs,
            commands::export_logs,
            commands::get_themes,
            commands::open_themes_folder,
            commands::open_external,
            commands::open_preferences,
            commands::reload_main,
            commands::toggle_pip,
            commands::check_update,
            commands::install_update,
            commands::disconnect,
            commands::quit_app,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            sync_shortcuts(&handle);
            sync_autostart(&handle);

            let deep_link = app.deep_link();
            if let Err(error) = deep_link.register("ha-desktop") {
                app.state::<AppState>()
                    .logs
                    .warn("Could not register ha-desktop:// links", Some(error.to_string()));
            }
            {
                let handle = handle.clone();
                deep_link.on_open_url(move |event| {
                    for url in event.urls() {
                        handle_uri(&handle, url.as_str());
                    }
                });
            }

            let configured = app.state::<AppState>().settings().is_configured();
            if configured {
                windows::open_main_window(&handle)?;
                tasks::start_services(&handle);
            } else {
                windows::open_setup_window(&handle)?;
            }
            update::spawn_startup_check(&handle);

            if let Ok(Some(urls)) = deep_link.get_current() {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    for url in urls {
                        handle_uri(&handle, url.as_str());
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label();
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    if label == "main" {
                        let state = window.state::<AppState>();
                        if !state.quitting.load(Ordering::SeqCst) {
                            api.prevent_close();
                            windows::save_window_state_now(window.app_handle());
                            let _ = window.hide();
                        }
                    } else if label == "setup" {
                        let state = window.state::<AppState>();
                        if !state.settings().is_configured() {
                            state.quitting.store(true, Ordering::SeqCst);
                            window.app_handle().exit(0);
                        }
                    }
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) if label == "main" => {
                    windows::schedule_window_state_save(window.app_handle());
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Home Assistant Desktop");

    app.run(|app, event| match event {
        RunEvent::ExitRequested { .. } => {
            windows::save_window_state_now(app);
        }
        RunEvent::Exit => {
            windows::save_window_state_now(app);
        }
        _ => {}
    });
}
