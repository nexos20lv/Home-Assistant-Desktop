//! System tray icon and menu.

use crate::state::AppState;
use crate::windows;
use std::sync::atomic::Ordering;
use tauri::menu::{CheckMenuItem, Menu, MenuBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

pub const TRAY_ID: &str = "main-tray";
pub const SUPPORT_URL: &str = "https://buymeacoffee.com/nexos20";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("Home Assistant Desktop")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Rebuild the tray menu (after a server or settings change).
pub fn refresh(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = app.state::<AppState>();
    let settings = state.settings();

    let servers = if settings.servers.is_empty() {
        None
    } else {
        let mut submenu = SubmenuBuilder::new(app, "Servers");
        for server in &settings.servers {
            let label = if server.name.is_empty() {
                server.local_url.clone()
            } else {
                server.name.clone()
            };
            let item = CheckMenuItem::with_id(
                app,
                format!("server:{}", server.id),
                label,
                true,
                server.id == settings.active_server_id,
                None::<&str>,
            )?;
            submenu = submenu.item(&item);
        }
        Some(submenu.build()?)
    };

    let notifications = {
        let recent = crate::notifications::recent(app);
        if recent.is_empty() {
            None
        } else {
            let mut submenu = SubmenuBuilder::new(app, format!("Notifications ({})", recent.len()));
            for (index, item) in recent.iter().enumerate() {
                let mut label = item.title.clone();
                if !item.body.is_empty() {
                    label.push_str(" — ");
                    label.push_str(&item.body);
                }
                submenu = submenu.text(format!("notification:{index}"), truncate_label(&label));
            }
            submenu = submenu
                .separator()
                .text("clear-notifications", "Clear notifications");
            Some(submenu.build()?)
        }
    };

    let mut menu = MenuBuilder::new(app)
        .text("show", "Open Home Assistant")
        .text("preferences", "Preferences…")
        .text("reload", "Reload dashboard")
        .text("pip", "Picture-in-Picture")
        .separator();
    if let Some(servers) = &servers {
        menu = menu.item(servers).separator();
    }
    if let Some(notifications) = &notifications {
        menu = menu.item(notifications).separator();
    }
    let menu = menu
        .text("check", "Check connection now")
        .text("update", "Check for updates…")
        .text("support", "Support the project")
        .text("reset", "Reset configuration…")
        .separator()
        .text("quit", "Quit Home Assistant Desktop")
        .build()?;
    Ok(menu)
}

fn truncate_label(text: &str) -> String {
    let single = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() <= 64 {
        return single;
    }
    let mut short: String = single.chars().take(63).collect();
    short.push('…');
    short
}

fn on_menu(app: &AppHandle, id: &str) {
    if let Some(server_id) = id.strip_prefix("server:") {
        let app = app.clone();
        let server_id = server_id.to_string();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = crate::commands::switch_server_impl(&app, &server_id).await {
                app.state::<AppState>()
                    .logs
                    .warn("Could not switch server", Some(error));
            }
        });
        return;
    }
    if id.starts_with("notification:") {
        crate::show_main(app);
        return;
    }
    if id == "clear-notifications" {
        crate::notifications::clear(app);
        return;
    }
    match id {
        "show" => crate::show_main(app),
        "preferences" => {
            if let Err(error) = windows::open_preferences_window(app) {
                app.state::<AppState>()
                    .logs
                    .warn("Could not open Preferences", Some(error.to_string()));
            }
        }
        "reload" => windows::reload_main(app),
        "pip" => {
            if let Err(error) = windows::toggle_pip(app) {
                app.state::<AppState>()
                    .logs
                    .warn("Could not toggle Picture-in-Picture", Some(error.to_string()));
            }
        }
        "check" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                crate::tasks::evaluate_smart_connect(&app, false).await;
            });
        }
        "update" => crate::update::spawn_manual_check(app),
        "support" => windows::open_external(app, SUPPORT_URL),
        "reset" => confirm_reset(app.clone()),
        "quit" => {
            app.state::<AppState>().quitting.store(true, Ordering::SeqCst);
            app.exit(0);
        }
        _ => {}
    }
}

fn confirm_reset(app: AppHandle) {
    app.dialog()
        .message("This removes the saved URLs, server profiles and access token, then opens the setup wizard again.")
        .title("Reset configuration?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Cancel".into(),
            "Reset".into(),
        ))
        .show(move |confirmed| {
            if confirmed {
                crate::reset_config(&app);
            }
        });
}
