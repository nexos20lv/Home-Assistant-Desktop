//! Desktop notifications from Home Assistant.
//!
//! `show` displays a system notification and adds the item to the recent list
//! shown in the tray menu. Home Assistant events are turned into notifications
//! in `ha_core::notify` and forwarded here from the WebSocket loop.

use crate::state::{now_ms, AppState};
use ha_core::notify::DesktopNotification;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Number of recent notifications kept for the tray menu.
pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentNotification {
    pub title: String,
    pub body: String,
    pub entity_id: Option<String>,
    pub timestamp: i64,
}

/// Display a desktop notification and keep it in the recent list.
pub fn show(app: &AppHandle, notification: DesktopNotification) {
    let state = app.state::<AppState>();
    if !state.settings().desktop_notifications {
        return;
    }
    {
        let mut recent = state
            .notifications
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        recent.push_front(RecentNotification {
            title: notification.title.clone(),
            body: notification.body.clone(),
            entity_id: notification.entity_id.clone(),
            timestamp: now_ms(),
        });
        while recent.len() > MAX_RECENT {
            recent.pop_back();
        }
    }
    if let Err(error) = app
        .notification()
        .builder()
        .title(&notification.title)
        .body(&notification.body)
        .show()
    {
        state
            .logs
            .warn("Could not show a desktop notification", Some(error.to_string()));
    }
    let _ = crate::tray::refresh(app);
    let _ = app.emit("notifications-changed", ());
}

/// Recent notifications, newest first.
pub fn recent(app: &AppHandle) -> Vec<RecentNotification> {
    app.state::<AppState>()
        .notifications
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}

/// Remove every recent notification (tray menu action).
pub fn clear(app: &AppHandle) {
    app.state::<AppState>()
        .notifications
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    let _ = crate::tray::refresh(app);
    let _ = app.emit("notifications-changed", ());
}
