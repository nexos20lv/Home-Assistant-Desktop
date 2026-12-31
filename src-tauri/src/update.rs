//! Automatic updates through the Tauri updater plugin.
//!
//! The update manifest (`latest.json`) and the signed bundles are published on
//! the GitHub release page by the release workflow. At startup, when the
//! "Automatic updates" setting is on, the app checks for a new version and
//! asks the user before installing it. The same check is available on demand
//! from Preferences → Advanced and from the tray menu.

use crate::state::{now_ms, AppState};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// Delay before the silent startup check, so the dashboard opens first.
const STARTUP_DELAY: std::time::Duration = std::time::Duration::from_secs(12);

/// Message shown when the app runs from a Linux package (deb, rpm, pacman).
pub const PACKAGE_MANAGED_MSG: &str =
    "Updates for this installation are provided by your package manager (apt, dnf or pacman). Download the new package from the Releases page.";

/// Whether the built-in updater can replace this installation itself.
///
/// On Linux only AppImage copies can update themselves; `.deb`, `.rpm` and
/// Arch packages are replaced by the package manager.
pub fn self_update_supported() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty())
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

/// Last known result of an update check (also sent to the Preferences window).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub available: bool,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub current_version: String,
    pub last_checked: Option<i64>,
    pub error: Option<String>,
}

impl UpdateCheck {
    pub fn idle(current_version: &str) -> Self {
        Self {
            available: false,
            version: None,
            notes: None,
            current_version: current_version.to_string(),
            last_checked: None,
            error: None,
        }
    }
}

fn store(app: &AppHandle, check: &UpdateCheck) {
    let state = app.state::<AppState>();
    *state.update.lock().unwrap_or_else(|e| e.into_inner()) = check.clone();
}

/// Ask the update endpoint whether a newer version exists.
///
/// `manual` adds an info log when everything is up to date. Errors are never
/// fatal: they are returned in `error` and logged.
pub async fn check(app: &AppHandle, manual: bool) -> UpdateCheck {
    let state = app.state::<AppState>();
    let current = state.version.clone();
    if !self_update_supported() {
        if manual {
            state
                .logs
                .info("Update check skipped: package-managed installation", None);
        }
        let result = UpdateCheck {
            available: false,
            version: None,
            notes: None,
            current_version: current.clone(),
            last_checked: Some(now_ms()),
            error: Some(PACKAGE_MANAGED_MSG.to_string()),
        };
        store(app, &result);
        return result;
    }
    let outcome = async {
        let updater = app.updater().map_err(|e| e.to_string())?;
        let found = updater.check().await.map_err(|e| e.to_string())?;
        Ok::<Option<tauri_plugin_updater::Update>, String>(found)
    }
    .await;

    let result = match outcome {
        Ok(Some(update)) => {
            state.logs.info(
                format!("Update available: v{}", update.version),
                Some(format!("current version v{current}")),
            );
            UpdateCheck {
                available: true,
                version: Some(update.version.clone()),
                notes: update.body.clone().filter(|notes| !notes.trim().is_empty()),
                current_version: current.clone(),
                last_checked: Some(now_ms()),
                error: None,
            }
        }
        Ok(None) => {
            if manual {
                state.logs.info("No update available", Some(format!("current version v{current}")));
            }
            UpdateCheck {
                available: false,
                version: None,
                notes: None,
                current_version: current.clone(),
                last_checked: Some(now_ms()),
                error: None,
            }
        }
        Err(error) => {
            state.logs.warn("Update check failed", Some(error.clone()));
            UpdateCheck {
                available: false,
                version: None,
                notes: None,
                current_version: current.clone(),
                last_checked: Some(now_ms()),
                error: Some(error),
            }
        }
    };
    store(app, &result);
    result
}

/// Download, verify and install the pending update, then restart the app.
///
/// On Windows the installer closes the app itself; on macOS and Linux the
/// restart launched here starts the new version.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "noUpdate".to_string())?;
    let version = update.version.clone();
    state
        .logs
        .info(format!("Downloading update v{version}"), None);
    update
        .download_and_install(
            |_chunk, _total| {},
            || {
                // Download finished, installation starts now.
            },
        )
        .await
        .map_err(|e| {
            state
                .logs
                .warn(format!("Update v{version} failed"), Some(e.to_string()));
            e.to_string()
        })?;
    state.logs.info("Update installed, restarting", None);
    app.restart()
}

/// Ask the user whether to install an available update.
pub fn prompt_install(app: AppHandle, info: UpdateCheck) {
    let version = info.version.clone().unwrap_or_default();
    let mut message = format!(
        "Home Assistant Desktop {version} is available. You have version {}.",
        info.current_version
    );
    if let Some(notes) = info.notes.as_deref() {
        message.push_str("\n\n");
        message.push_str(notes.trim());
    }
    let dialog_app = app.clone();
    app.dialog()
        .message(message)
        .title("Update available")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Later".into(),
            "Install and restart".into(),
        ))
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            let app = dialog_app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = install(&app).await {
                    let state = app.state::<AppState>();
                    state.logs.warn("Update installation failed", Some(error.clone()));
                    let dialog_app = app.clone();
                    app.dialog()
                        .message(format!("The update could not be installed.\n\n{error}"))
                        .title("Update failed")
                        .kind(MessageDialogKind::Error)
                        .buttons(MessageDialogButtons::Ok)
                        .show(move |_| {
                            let _ = &dialog_app;
                        });
                }
            });
        });
}

/// Silent startup check, enabled by the "Automatic updates" setting.
pub fn spawn_startup_check(app: &AppHandle) {
    if !self_update_supported() || !app.state::<AppState>().settings().auto_update {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        if !app.state::<AppState>().settings().auto_update {
            return;
        }
        let result = check(&app, false).await;
        if result.available {
            prompt_install(app, result);
        }
    });
}

/// Manual check from the tray menu: reports the result in a dialog.
pub fn spawn_manual_check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = check(&app, true).await;
        if result.error.as_deref() == Some(PACKAGE_MANAGED_MSG) {
            app.dialog()
                .message(PACKAGE_MANAGED_MSG)
                .title("Updates")
                .kind(MessageDialogKind::Info)
                .buttons(MessageDialogButtons::Ok)
                .show(|_| {});
            return;
        }
        if result.available {
            prompt_install(app, result);
            return;
        }
        if let Some(error) = result.error.clone() {
            app.dialog()
                .message(format!("Could not check for updates.\n\n{error}"))
                .title("Updates")
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::Ok)
                .show(|_| {});
            return;
        }
        app.dialog()
            .message(format!(
                "Home Assistant Desktop is up to date (v{}).",
                result.current_version
            ))
            .title("Updates")
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::Ok)
            .show(|_| {});
    });
}
