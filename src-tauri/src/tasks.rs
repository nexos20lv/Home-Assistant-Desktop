//! Background tasks: Smart Connect monitor, WebSocket status, sensors and the
//! delivery queue. Each task is started once and reacts to setting changes
//! through the shared revision channel.

use crate::state::{now_ms, AppState, NetStatus};
use crate::windows;
use ha_core::ha::{check_connection, post_state, ApiError};
use ha_core::platform::{battery_info, collect_snapshot, idle_seconds, Metrics};
use ha_core::sensors::{build_reports, effective_interval};
use ha_core::smart_connect::desired_target;
use ha_core::urls::websocket_url;
use ha_core::ws::{ws_session, WsEvent, WsOptions, ID_PERSISTENT_GET};
use ha_core::Target;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

const SMART_CONNECT_INTERVAL: Duration = Duration::from_secs(300);
const WS_RECONNECT_DELAY: Duration = Duration::from_secs(8);
const SENSOR_WAKE_INTERVAL: Duration = Duration::from_secs(10);
const QUEUE_FLUSH_INTERVAL: Duration = Duration::from_secs(10);
const ERROR_LOG_THROTTLE: Duration = Duration::from_secs(15);

/// Base URL currently used for API calls.
pub fn active_base(state: &AppState) -> String {
    let status = state.status();
    if !status.active_url.is_empty() {
        status.active_url
    } else {
        state.settings().preferred_url()
    }
}

pub fn start_services(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.services_started.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(smart_connect_loop(app.clone()));
    tauri::async_runtime::spawn(ws_loop(app.clone()));
    tauri::async_runtime::spawn(sensor_loop(app.clone()));
    tauri::async_runtime::spawn(queue_loop(app.clone()));
    crate::run_startup_scripts(app.clone());
}

async fn wait_for_change(revision: &mut watch::Receiver<u64>, max_wait: Duration) {
    tokio::select! {
        _ = tokio::time::sleep(max_wait) => {}
        result = revision.changed() => { let _ = result; }
    }
}

fn log_sensor_error(state: &AppState, message: &str, details: Option<String>) {
    let now = Instant::now();
    let mut last = state
        .last_sensor_error
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let due = last
        .map(|t| now.saturating_duration_since(t) >= ERROR_LOG_THROTTLE)
        .unwrap_or(true);
    if due {
        *last = Some(now);
        drop(last);
        state.logs.warn(message, details);
    }
}

fn log_ws_error(state: &AppState, message: &str, details: Option<String>) {
    let now = Instant::now();
    let mut last = state.last_ws_error.lock().unwrap_or_else(|e| e.into_inner());
    let due = last
        .map(|t| now.saturating_duration_since(t) >= Duration::from_secs(60))
        .unwrap_or(true);
    if due {
        *last = Some(now);
        drop(last);
        state.logs.warn(message, details);
    }
}

/// Test the configured URLs, apply the Smart Connect decision and update the
/// status shown in the window title and in Preferences.
pub async fn evaluate_smart_connect(app: &AppHandle, force_navigate: bool) -> NetStatus {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let token = state.token().unwrap_or_default();
    let has_local = !settings.ha_url.is_empty();
    let has_remote = !settings.remote_url.is_empty();
    let force_remote = settings.use_remote && has_remote;
    let smart = settings.smart_connect_enabled;

    let (local_ok, remote_ok) = if smart && !force_remote {
        let local = async {
            if has_local {
                check_connection(&state.http, &settings.ha_url, &token).await.ok
            } else {
                false
            }
        };
        let remote = async {
            if has_remote {
                check_connection(&state.http, &settings.remote_url, &token).await.ok
            } else {
                false
            }
        };
        tokio::join!(local, remote)
    } else {
        (has_local, has_remote)
    };

    let desired = desired_target(force_remote, smart, has_local, has_remote, local_ok, remote_ok);
    let previous = {
        let mut smart_state = state.smart.lock().unwrap_or_else(|e| e.into_inner());
        let previous = smart_state.current();
        let effective = smart_state.decide(Instant::now(), desired);
        (previous, effective)
    };
    let (previous, effective) = previous;

    let base = match effective {
        Target::Local => settings.ha_url.clone(),
        Target::Remote => settings.remote_url.clone(),
        Target::Offline => String::new(),
    };
    let preferred = settings.preferred_url();
    let status = NetStatus {
        target: effective,
        updated_at: now_ms(),
        authenticated: state.status().authenticated,
        active_url: base.clone(),
        server_name: settings
            .active_server()
            .map(|s| s.name.clone())
            .unwrap_or_default(),
    };
    state.set_status(status.clone());
    windows::update_titles(app, &status);
    let _ = app.emit("status-changed", &status);

    let switched = previous.map(|p| p != effective).unwrap_or(false);
    let initial_needs_navigation = previous.is_none() && !base.is_empty() && base != preferred;
    if !base.is_empty() && (switched || initial_needs_navigation || force_navigate) {
        windows::navigate_main(app, &settings.startup_url(&base));
    }
    if switched {
        match effective {
            Target::Offline => state.logs.warn("Smart Connect: Home Assistant is unreachable", None),
            _ => state.logs.info(
                format!("Smart Connect switched to {}", effective.as_str()),
                Some(base.clone()),
            ),
        }
    }
    status
}

async fn smart_connect_loop(app: AppHandle) {
    let mut revision = app.state::<AppState>().subscribe();
    loop {
        evaluate_smart_connect(&app, false).await;
        wait_for_change(&mut revision, SMART_CONNECT_INTERVAL).await;
    }
}

/// Entity state change: notify when the entity is watched in Preferences.
fn handle_state_change(app: &AppHandle, data: &serde_json::Value) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if !settings.desktop_notifications {
        return;
    }
    let watched = ha_core::notify::parse_entity_list(&settings.notify_entities);
    if watched.is_empty() {
        return;
    }
    let Some(note) = ha_core::notify::state_change_notification(data, &watched) else {
        return;
    };
    let allowed = state
        .notify_cooldowns
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .allow(&note.key, Instant::now(), ha_core::notify::STATE_COOLDOWN);
    if allowed {
        crate::notifications::show(app, note);
    }
}

/// Answer of `persistent_notification/get`: notify new persistent notifications.
fn handle_persistent_notifications(app: &AppHandle, result: &serde_json::Value) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let notes = ha_core::notify::parse_persistent_notifications(result);
    let fresh = state
        .persistent_seen
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .update(&notes);
    if !settings.desktop_notifications || !settings.notify_persistent {
        return;
    }
    for note in fresh {
        crate::notifications::show(app, ha_core::notify::persistent_notification(&note));
    }
}

async fn ws_loop(app: AppHandle) {
    let mut revision = app.state::<AppState>().subscribe();
    loop {
        let (base, token) = {
            let state = app.state::<AppState>();
            (active_base(&state), state.token())
        };
        let Some(token) = token else {
            wait_for_change(&mut revision, Duration::from_secs(15)).await;
            continue;
        };
        let Some(ws_url) = websocket_url(&base) else {
            wait_for_change(&mut revision, Duration::from_secs(15)).await;
            continue;
        };

        let app_callback = app.clone();
        let options = WsOptions {
            state_changed: true,
            persistent_notifications: true,
        };
        ws_session(&ws_url, &token, options, move |event| {
            let state = app_callback.state::<AppState>();
            match event {
                WsEvent::Connected => {}
                WsEvent::Authenticated => {
                    let mut status = state.status();
                    let changed = !status.authenticated;
                    status.authenticated = true;
                    status.updated_at = now_ms();
                    state.set_status(status.clone());
                    if changed {
                        state.logs.info("Home Assistant WebSocket authenticated", None);
                        let _ = app_callback.emit("status-changed", &status);
                    }
                    if status.target == Target::Offline {
                        let handle = app_callback.clone();
                        tauri::async_runtime::spawn(async move {
                            evaluate_smart_connect(&handle, false).await;
                        });
                    }
                }
                WsEvent::AuthInvalid => {
                    let mut status = state.status();
                    if status.authenticated {
                        status.authenticated = false;
                        status.updated_at = now_ms();
                        state.set_status(status.clone());
                        let _ = app_callback.emit("status-changed", &status);
                    }
                    log_ws_error(
                        &state,
                        "Home Assistant rejected the access token",
                        Some("Generate a new long-lived token in your Home Assistant profile".into()),
                    );
                }
                WsEvent::Event { event_type, data } => {
                    if event_type.as_deref() == Some("state_changed") {
                        handle_state_change(&app_callback, &data);
                    }
                }
                WsEvent::Result { id, result } => {
                    if id == ID_PERSISTENT_GET {
                        handle_persistent_notifications(&app_callback, &result);
                    }
                }
                WsEvent::Disconnected(reason) => {
                    let mut status = state.status();
                    if status.authenticated {
                        status.authenticated = false;
                        status.updated_at = now_ms();
                        state.set_status(status.clone());
                        let _ = app_callback.emit("status-changed", &status);
                    }
                    if reason != "timeout" && reason != "socket closed" {
                        log_ws_error(&state, "Home Assistant WebSocket disconnected", Some(reason));
                    }
                }
            }
        })
        .await;

        wait_for_change(&mut revision, WS_RECONNECT_DELAY).await;
    }
}

async fn sensor_loop(app: AppHandle) {
    let mut revision = app.state::<AppState>().subscribe();
    loop {
        let (settings, token, base) = {
            let state = app.state::<AppState>();
            (state.settings(), state.token(), active_base(&state))
        };
        if let (Some(token), false) = (token, base.is_empty()) {
            let idle = idle_seconds();
            let battery = battery_info();
            let on_battery = battery
                .as_ref()
                .map(|b| b.status != "charging" && b.status != "full")
                .unwrap_or(false);
            let charging = battery
                .as_ref()
                .map(|b| b.status == "charging")
                .unwrap_or(false);
            let interval = effective_interval(
                settings.sensor_interval_minutes,
                idle,
                on_battery,
                charging,
                settings.power_saver_mode,
            );
            let due = {
                let state = app.state::<AppState>();
                let last = *state.last_report.lock().unwrap_or_else(|e| e.into_inner());
                last.map(|t| t.elapsed() >= interval).unwrap_or(true)
            };
            if due {
                let snapshot = tokio::task::spawn_blocking(|| {
                    let mut metrics = Metrics::new();
                    collect_snapshot(&mut metrics)
                })
                .await
                .unwrap_or_default();
                let reports = build_reports(&snapshot, &settings);
                let state = app.state::<AppState>();
                let now = Instant::now();
                let mut unauthorized = false;
                for report in &reports {
                    match post_state(&state.http, &base, &token, &report.entity_id, &report.payload).await {
                        Ok(()) => {}
                        Err(ApiError::Unauthorized) => unauthorized = true,
                        Err(error) if error.is_retryable() => {
                            let mut queue = state.queue.lock().unwrap_or_else(|e| e.into_inner());
                            queue.push(
                                base.clone(),
                                token.clone(),
                                report.entity_id.clone(),
                                report.payload.clone(),
                                now,
                            );
                            drop(queue);
                            log_sensor_error(
                                &state,
                                "Sensor delivery failed, queued for retry",
                                Some(error.describe()),
                            );
                        }
                        Err(_) => {}
                    }
                }
                if unauthorized {
                    log_sensor_error(
                        &state,
                        "Home Assistant rejected the access token (HTTP 401)",
                        Some("Check the token in Preferences → Sensors".into()),
                    );
                }
                *state.last_report.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                let _ = app.emit("sensors-reported", reports.len());
            }
        }
        wait_for_change(&mut revision, SENSOR_WAKE_INTERVAL).await;
    }
}

async fn queue_loop(app: AppHandle) {
    let mut revision = app.state::<AppState>().subscribe();
    loop {
        wait_for_change(&mut revision, QUEUE_FLUSH_INTERVAL).await;
        let state = app.state::<AppState>();
        let due = {
            let mut queue = state.queue.lock().unwrap_or_else(|e| e.into_inner());
            queue.take_due(Instant::now())
        };
        if due.is_empty() {
            continue;
        }
        let Some(token) = state.token() else {
            let mut queue = state.queue.lock().unwrap_or_else(|e| e.into_inner());
            for item in due {
                queue.requeue(item, Instant::now());
            }
            continue;
        };
        for item in due {
            let base = active_base(&state);
            let base = if base.is_empty() { item.base_url.clone() } else { base };
            match post_state(&state.http, &base, &token, &item.entity_id, &item.payload).await {
                Ok(()) => {}
                Err(ApiError::Unauthorized) => {
                    log_sensor_error(
                        &state,
                        "Home Assistant rejected the access token (HTTP 401)",
                        Some("Queued sensor reports were dropped".into()),
                    );
                }
                Err(error) => {
                    log_sensor_error(
                        &state,
                        "Sensor delivery failed, queued for retry",
                        Some(error.describe()),
                    );
                    let mut queue = state.queue.lock().unwrap_or_else(|e| e.into_inner());
                    queue.requeue(item, Instant::now());
                }
            }
        }
    }
}
