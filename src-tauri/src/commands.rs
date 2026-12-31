//! IPC commands called by the setup wizard and the preferences window.

use crate::state::{AppState, NetStatus};
use crate::themes::{self, ThemePreset};
use crate::update::UpdateCheck;
use crate::{tasks, tray, update, windows};
use ha_core::config::{ServerProfile, Settings};
use ha_core::ha::{check_connection, ConnectionResult};
use ha_core::logs::LogEntry;
use ha_core::secrets;
use ha_core::urls::{is_valid_http_url, normalize_url};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub config_dir: String,
    pub themes_dir: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub settings: Settings,
    pub token_set: bool,
    pub token_hint: Option<String>,
    pub net: NetStatus,
    pub logs: Vec<LogEntry>,
    pub themes: Vec<ThemePreset>,
    pub queue_len: usize,
    pub app: AppInfo,
    /// Last update check result (filled by `update::check`).
    pub update: UpdateCheck,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TokenAction {
    Keep,
    Set { token: String },
    Clear,
}

pub fn build_bootstrap(app: &AppHandle) -> Bootstrap {
    let state = app.state::<AppState>();
    let token = state.token();
    let token_hint = token.as_deref().and_then(secrets::hint);
    let queue_len = state
        .queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .len();
    let paths = &state.paths;
    let update = state.update.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Bootstrap {
        settings: state.settings(),
        token_set: token.is_some(),
        token_hint,
        net: state.status(),
        logs: state.logs.recent(),
        themes: themes::list(&paths.themes_dir, &state.logs),
        queue_len,
        app: AppInfo {
            version: state.version.clone(),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            config_dir: paths
                .settings
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            themes_dir: paths.themes_dir.display().to_string(),
        },
        update,
    }
}

fn store_token(state: &AppState, token: &str) -> Result<(), String> {
    let stored_in_keychain = secrets::store(token, &state.paths.token_fallback)?;
    if !stored_in_keychain {
        state.logs.warn(
            "OS keychain unavailable; token saved to a local file",
            Some(state.paths.token_fallback.display().to_string()),
        );
    }
    *state.token.write().unwrap_or_else(|e| e.into_inner()) = Some(token.to_string());
    Ok(())
}

#[tauri::command]
pub fn get_bootstrap(app: AppHandle) -> Bootstrap {
    build_bootstrap(&app)
}

/// Test an instance URL. `token: None` uses the saved token, `Some("")` sends
/// no token, `Some("...")` tests a token the user just typed.
#[tauri::command]
pub async fn test_connection(app: AppHandle, url: String, token: Option<String>) -> ConnectionResult {
    let state = app.state::<AppState>();
    let token = match token {
        Some(value) => value,
        None => state.token().unwrap_or_default(),
    };
    check_connection(&state.http, &url, &token).await
}

#[tauri::command]
pub async fn complete_setup(
    app: AppHandle,
    local_url: String,
    remote_url: String,
    token: Option<String>,
    language: Option<String>,
) -> Result<Bootstrap, String> {
    let state = app.state::<AppState>();
    let local = normalize_url(&local_url);
    let remote = normalize_url(&remote_url);
    if local.is_empty() && remote.is_empty() {
        return Err("missingUrl".into());
    }
    if (!local.is_empty() && !is_valid_http_url(&local)) || (!remote.is_empty() && !is_valid_http_url(&remote)) {
        return Err("invalidUrl".into());
    }

    let mut settings = state.settings();
    settings.ha_url = local;
    settings.remote_url = remote;
    settings.use_remote = false;
    settings.smart_connect_enabled = true;
    settings.servers.clear();
    settings.active_server_id.clear();
    if let Some(language) = language {
        settings.language = language;
    }
    settings.normalize();
    if let Some(token) = token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        store_token(&state, &token)?;
    }

    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = settings.clone();
    state.persist()?;
    state.smart.lock().unwrap_or_else(|e| e.into_inner()).reset();
    state.logs.info("Setup complete", Some(settings.ha_url.clone()));

    tray::refresh(&app).map_err(|e| e.to_string())?;
    crate::sync_autostart(&app);
    state.bump_revision();

    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.close();
    }
    windows::open_main_window(&app).map_err(|e| e.to_string())?;
    tasks::start_services(&app);
    tasks::evaluate_smart_connect(&app, false).await;

    let pending = state
        .pending_deep_link
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(link) = pending {
        crate::handle_uri(&app, &link);
    }
    Ok(build_bootstrap(&app))
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings, token_action: TokenAction) -> Result<Bootstrap, String> {
    let state = app.state::<AppState>();
    let previous = state.settings();
    let mut next = settings;

    // The top-level URL fields belong to the active server profile.
    if !next.servers.is_empty() {
        next.sync_into_active_server();
    }
    next.normalize();
    if next.install_id.trim().is_empty() {
        next.install_id = previous.install_id.clone();
    }
    if !next.is_configured() {
        return Err("missingUrl".into());
    }

    let server_switched = previous.active_server_id != next.active_server_id;
    let url_changed = previous.ha_url != next.ha_url
        || previous.remote_url != next.remote_url
        || previous.use_remote != next.use_remote
        || previous.smart_connect_enabled != next.smart_connect_enabled
        || server_switched;
    let css_changed = previous.custom_css != next.custom_css;
    let zoom_changed = previous.display_scale != next.display_scale;
    let gamepad_changed = previous.gamepad_navigation != next.gamepad_navigation;
    let shortcut_changed = previous.global_shortcut != next.global_shortcut;
    let autostart_changed = previous.auto_launch != next.auto_launch;

    match &token_action {
        TokenAction::Keep => {}
        TokenAction::Set { token } => {
            let token = token.trim();
            if !token.is_empty() {
                store_token(&state, token)?;
            }
        }
        TokenAction::Clear => {
            secrets::clear(&state.paths.token_fallback)?;
            *state.token.write().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
    let token_changed = !matches!(token_action, TokenAction::Keep);

    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = next.clone();
    state.persist()?;

    if autostart_changed {
        crate::sync_autostart(&app);
    }
    if shortcut_changed {
        crate::sync_shortcuts(&app);
    }
    if url_changed {
        state.smart.lock().unwrap_or_else(|e| e.into_inner()).reset();
        tray::refresh(&app).map_err(|e| e.to_string())?;
    }
    windows::apply_settings_to_main(&app, &next, css_changed, zoom_changed, gamepad_changed);
    crate::windows::apply_theme(&app, &next.theme);
    state.logs.info("Settings saved", None);
    state.bump_revision();

    if url_changed || token_changed {
        tasks::evaluate_smart_connect(&app, server_switched).await;
    }
    Ok(build_bootstrap(&app))
}

#[tauri::command]
pub async fn switch_server(app: AppHandle, id: String) -> Result<Bootstrap, String> {
    switch_server_impl(&app, &id).await?;
    Ok(build_bootstrap(&app))
}

pub async fn switch_server_impl(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut settings = state.settings();
    if !settings.switch_server(id) {
        return Err("unknownServer".into());
    }
    let name = settings
        .active_server()
        .map(|s| s.name.clone())
        .unwrap_or_default();
    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = settings.clone();
    state.persist()?;
    state.smart.lock().unwrap_or_else(|e| e.into_inner()).reset();
    tray::refresh(app).map_err(|e| e.to_string())?;
    state.logs.info(format!("Switched to server \"{name}\""), None);
    state.bump_revision();
    tasks::evaluate_smart_connect(app, true).await;
    Ok(())
}

#[tauri::command]
pub async fn save_servers(
    app: AppHandle,
    servers: Vec<ServerProfile>,
    active_server_id: String,
) -> Result<Bootstrap, String> {
    let state = app.state::<AppState>();
    let mut next = state.settings();
    next.servers = servers;
    next.active_server_id = active_server_id;
    next.normalize();
    if next.servers.is_empty() {
        return Err("atLeastOneServer".into());
    }
    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = next;
    state.persist()?;
    state.smart.lock().unwrap_or_else(|e| e.into_inner()).reset();
    tray::refresh(&app).map_err(|e| e.to_string())?;
    state.logs.info("Server profiles saved", None);
    state.bump_revision();
    tasks::evaluate_smart_connect(&app, true).await;
    Ok(build_bootstrap(&app))
}

#[tauri::command]
pub async fn check_now(app: AppHandle) -> NetStatus {
    tasks::evaluate_smart_connect(&app, false).await
}

#[tauri::command]
pub fn get_logs(app: AppHandle) -> Vec<LogEntry> {
    app.state::<AppState>().logs.recent()
}

#[tauri::command]
pub fn clear_logs(app: AppHandle) {
    let state = app.state::<AppState>();
    state.logs.clear();
    state.logs.info("Log cleared", None);
}

#[tauri::command]
pub async fn export_logs(app: AppHandle) -> Result<Option<String>, String> {
    let content = {
        let state = app.state::<AppState>();
        state.logs.export_text()
    };
    let file_name = format!(
        "ha-desktop-logs-{}.txt",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let dialog_app = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Export logs")
            .set_file_name(file_name)
            .add_filter("Text", &["txt"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, content).map_err(|e| format!("cannot write log file: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub fn get_themes(app: AppHandle) -> Vec<ThemePreset> {
    let state = app.state::<AppState>();
    themes::list(&state.paths.themes_dir, &state.logs)
}

#[tauri::command]
pub fn open_themes_folder(app: AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let dir = state.paths.themes_dir.clone();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create themes folder: {e}"))?;
    if let Err(error) = app.opener().open_path(dir.display().to_string(), None::<&str>) {
        state.logs.warn("Could not open the themes folder", Some(error.to_string()));
    }
    Ok(dir.display().to_string())
}

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) {
    windows::open_external(&app, &url);
}

#[tauri::command]
pub fn open_preferences(app: AppHandle) -> Result<(), String> {
    windows::open_preferences_window(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reload_main(app: AppHandle) {
    windows::reload_main(&app);
}

#[tauri::command]
pub fn toggle_pip(app: AppHandle) -> Result<(), String> {
    windows::toggle_pip(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateCheck {
    update::check(&app, true).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

#[tauri::command]
pub fn disconnect(app: AppHandle) {
    crate::reset_config(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.state::<AppState>().quitting.store(true, Ordering::SeqCst);
    app.exit(0);
}
