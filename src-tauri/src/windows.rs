//! Window creation, navigation rules and live updates of the dashboard window.

use crate::state::{AppState, NetStatus};
use ha_core::urls::{is_external_url_allowed, origin_of, startup_url};
use ha_core::{Settings, Target};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Theme, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const INIT_JS: &str = r#"(function(){var css=__CSS__;function apply(){try{var el=document.getElementById('had-custom-css');if(!el){el=document.createElement('style');el.id='had-custom-css';(document.head||document.documentElement).appendChild(el);}el.textContent=css;}catch(e){}}if(document.readyState==='loading'){document.addEventListener('DOMContentLoaded',apply);}else{apply();}setTimeout(apply,1500);})();"#;

const EVAL_JS: &str = r#"(function(){try{var el=document.getElementById('had-custom-css');if(!el){el=document.createElement('style');el.id='had-custom-css';(document.head||document.documentElement).appendChild(el);}el.textContent=__CSS__;}catch(e){}})();"#;

/// Controller navigation script (`ui/js/gamepad.js`), embedded in the binary.
const GAMEPAD_JS: &str = include_str!("../../ui/js/gamepad.js");

const GAMEPAD_TOGGLE_JS: &str =
    r#"window.dispatchEvent(new CustomEvent('had-gamepad',{detail:{enabled:__ENABLED__}}));"#;

fn css_json(css: &str) -> String {
    serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string())
}

pub fn init_script(settings: &Settings) -> String {
    format!(
        "{}\nwindow.__HAD_GAMEPAD__ = {{ enabled: {} }};\n{}",
        INIT_JS.replace("__CSS__", &css_json(&settings.custom_css)),
        settings.gamepad_navigation,
        GAMEPAD_JS
    )
}

pub fn theme_of(name: &str) -> Option<Theme> {
    match name {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

pub fn target_label(target: Target) -> &'static str {
    match target {
        Target::Local => "Local",
        Target::Remote => "Remote",
        Target::Offline => "Offline",
    }
}

pub fn main_title(settings: &Settings, status: &NetStatus) -> String {
    let server = settings
        .active_server()
        .map(|s| s.name.clone())
        .filter(|name| !name.is_empty());
    match server {
        Some(name) => format!(
            "Home Assistant Desktop — {} · {}",
            name,
            target_label(status.target)
        ),
        None => "Home Assistant Desktop".to_string(),
    }
}

fn allowed_origins(settings: &Settings) -> Vec<String> {
    let mut origins = Vec::new();
    let mut push = |url: &str| {
        if let Some(origin) = origin_of(url) {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    };
    push(&settings.ha_url);
    push(&settings.remote_url);
    for server in &settings.servers {
        push(&server.local_url);
        push(&server.remote_url);
    }
    origins
}

fn is_allowed_origin(settings: &Settings, url: &Url) -> bool {
    let origin = url.origin().ascii_serialization();
    allowed_origins(settings).iter().any(|o| *o == origin)
}

/// Open a link in the default browser. Only http, https and mailto are accepted.
pub fn open_external(app: &AppHandle, raw: &str) {
    if !is_external_url_allowed(raw) {
        return;
    }
    if let Err(error) = app.opener().open_url(raw.to_string(), None::<&str>) {
        let state = app.state::<AppState>();
        state
            .logs
            .warn("Could not open link in the browser", Some(format!("{raw}: {error}")));
    }
}

fn guard_navigation(app: &AppHandle, url: &Url) -> bool {
    let settings = app.state::<AppState>().settings();
    match url.scheme() {
        "about" | "blob" | "data" => true,
        "http" | "https" => {
            if is_allowed_origin(&settings, url) {
                true
            } else {
                open_external(app, url.as_str());
                false
            }
        }
        _ => {
            open_external(app, url.as_str());
            false
        }
    }
}

pub fn open_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    let state = app.state::<AppState>();
    let settings = state.settings();
    let status = state.status();
    let base = if !status.active_url.is_empty() {
        status.active_url.clone()
    } else {
        settings.preferred_url()
    };
    if base.is_empty() {
        return open_setup_window(app);
    }
    let target = startup_url(&base, &settings.startup_path);
    let Ok(parsed) = Url::parse(&target) else {
        return open_setup_window(app);
    };

    let app_nav = app.clone();
    let app_new = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(parsed))
        .title(main_title(&settings, &status))
        .inner_size(settings.window.width, settings.window.height)
        .min_inner_size(900.0, 600.0)
        .initialization_script(init_script(&settings))
        .zoom_hotkeys_enabled(true)
        .on_navigation(move |url| guard_navigation(&app_nav, url))
        .on_new_window(move |url, _features| {
            let settings = app_new.state::<AppState>().settings();
            let web = matches!(url.scheme(), "http" | "https");
            if web && is_allowed_origin(&settings, &url) {
                NewWindowResponse::Allow
            } else {
                open_external(&app_new, url.as_str());
                NewWindowResponse::Deny
            }
        });
    if let (Some(x), Some(y)) = (settings.window.x, settings.window.y) {
        builder = builder.position(x, y);
    }
    if settings.window.maximized {
        builder = builder.maximized(true);
    }
    let window = builder.build()?;
    let _ = window.set_zoom(settings.display_scale as f64 / 100.0);
    let _ = window.set_theme(theme_of(&settings.theme));
    Ok(())
}

pub fn open_setup_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let theme = app.state::<AppState>().settings().theme;
    let window = WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("index.html".into()))
        .title("Set up Home Assistant Desktop")
        .inner_size(940.0, 640.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .build()?;
    let _ = window.set_theme(theme_of(&theme));
    Ok(())
}

pub fn open_preferences_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("preferences") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let theme = app.state::<AppState>().settings().theme;
    let window = WebviewWindowBuilder::new(app, "preferences", WebviewUrl::App("preferences.html".into()))
        .title("Preferences — Home Assistant Desktop")
        .inner_size(1060.0, 720.0)
        .min_inner_size(880.0, 600.0)
        .center()
        .build()?;
    let _ = window.set_theme(theme_of(&theme));
    Ok(())
}

pub fn toggle_pip(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("pip") {
        let _ = window.close();
        return Ok(());
    }
    let state = app.state::<AppState>();
    let settings = state.settings();
    let status = state.status();
    let base = if !status.active_url.is_empty() {
        status.active_url.clone()
    } else {
        settings.preferred_url()
    };
    if base.is_empty() {
        return Ok(());
    }
    let current = app
        .get_webview_window("main")
        .and_then(|window| window.url().ok())
        .filter(|url| matches!(url.scheme(), "http" | "https") && is_allowed_origin(&settings, url))
        .map(|url| url.to_string())
        .unwrap_or(base);
    let Ok(parsed) = Url::parse(&current) else {
        return Ok(());
    };
    let app_nav = app.clone();
    let app_new = app.clone();
    let window = WebviewWindowBuilder::new(app, "pip", WebviewUrl::External(parsed))
        .title("Picture-in-Picture")
        .inner_size(420.0, 260.0)
        .always_on_top(true)
        .initialization_script(init_script(&settings))
        .on_navigation(move |url| guard_navigation(&app_nav, url))
        .on_new_window(move |url, _features| {
            open_external(&app_new, url.as_str());
            NewWindowResponse::Deny
        })
        .build()?;
    let _ = window.set_zoom(settings.display_scale as f64 / 100.0);
    Ok(())
}

pub fn navigate_main(app: &AppHandle, url: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(parsed) = Url::parse(url) else {
        return;
    };
    if let Err(error) = window.navigate(parsed) {
        app.state::<AppState>()
            .logs
            .warn("Could not navigate the dashboard", Some(error.to_string()));
    }
}

pub fn reload_main(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let status = state.status();
    let base = if !status.active_url.is_empty() {
        status.active_url
    } else {
        settings.preferred_url()
    };
    if !base.is_empty() {
        navigate_main(app, &settings.startup_url(&base));
    }
}

pub fn apply_settings_to_main(
    app: &AppHandle,
    settings: &Settings,
    css_changed: bool,
    zoom_changed: bool,
    gamepad_changed: bool,
) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if zoom_changed {
        let _ = window.set_zoom(settings.display_scale as f64 / 100.0);
    }
    if css_changed {
        let script = EVAL_JS.replace("__CSS__", &css_json(&settings.custom_css));
        let _ = window.eval(&script);
    }
    if gamepad_changed {
        let script = GAMEPAD_TOGGLE_JS.replace("__ENABLED__", &settings.gamepad_navigation.to_string());
        let _ = window.eval(&script);
    }
    let _ = window.set_theme(theme_of(&settings.theme));
}

pub fn update_titles(app: &AppHandle, status: &NetStatus) {
    let settings = app.state::<AppState>().settings();
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&main_title(&settings, status));
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(format!(
            "Home Assistant Desktop — {}",
            target_label(status.target)
        )));
    }
}

/// Persist the main window geometry 600 ms after the last move or resize.
pub fn schedule_window_state_save(app: &AppHandle) {
    let generation = {
        let state = app.state::<AppState>();
        state.window_save_gen.fetch_add(1, Ordering::SeqCst) + 1
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let state = app.state::<AppState>();
        if state.window_save_gen.load(Ordering::SeqCst) != generation {
            return;
        }
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let maximized = window.is_maximized().unwrap_or(false);
        let mut settings = state.settings();
        settings.window.maximized = maximized;
        if !maximized {
            if let (Ok(size), Ok(position), Ok(scale)) = (
                window.inner_size(),
                window.outer_position(),
                window.scale_factor(),
            ) {
                let scale = if scale > 0.0 { scale } else { 1.0 };
                settings.window.width = size.width as f64 / scale;
                settings.window.height = size.height as f64 / scale;
                settings.window.x = Some(position.x as f64 / scale);
                settings.window.y = Some(position.y as f64 / scale);
            }
        }
        *state.settings.write().unwrap_or_else(|e| e.into_inner()) = settings;
        if let Err(error) = state.persist() {
            state.logs.warn("Could not save window position", Some(error));
        }
    });
}

/// Save the window geometry right away (used before hiding to the tray).
pub fn save_window_state_now(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let maximized = window.is_maximized().unwrap_or(false);
    let mut settings = state.settings();
    settings.window.maximized = maximized;
    if !maximized {
        if let (Ok(size), Ok(position), Ok(scale)) = (
            window.inner_size(),
            window.outer_position(),
            window.scale_factor(),
        ) {
            let scale = if scale > 0.0 { scale } else { 1.0 };
            settings.window.width = size.width as f64 / scale;
            settings.window.height = size.height as f64 / scale;
            settings.window.x = Some(position.x as f64 / scale);
            settings.window.y = Some(position.y as f64 / scale);
        }
    }
    *state.settings.write().unwrap_or_else(|e| e.into_inner()) = settings;
    let _ = state.persist();
}

/// Apply the theme choice to every open app window.
pub fn apply_theme(app: &AppHandle, theme: &str) {
    for label in ["main", "preferences", "setup", "pip"] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.set_theme(theme_of(theme));
        }
    }
}
