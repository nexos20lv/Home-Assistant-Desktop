//! Shared application state.

use ha_core::logs::LogBuffer;
use ha_core::queue::DeliveryQueue;
use ha_core::smart_connect::SmartConnect;
use ha_core::Target;
use ha_core::Settings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Mutex, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Connection status shown in Preferences and reflected in the window title.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NetStatus {
    pub target: Target,
    pub updated_at: i64,
    /// The Home Assistant WebSocket accepted the access token.
    pub authenticated: bool,
    pub active_url: String,
    pub server_name: String,
}

impl NetStatus {
    pub fn offline(server_name: String) -> Self {
        Self {
            target: Target::Offline,
            updated_at: 0,
            authenticated: false,
            active_url: String::new(),
            server_name,
        }
    }
}

pub struct AppPaths {
    pub settings: PathBuf,
    pub legacy: PathBuf,
    pub token_fallback: PathBuf,
    pub themes_dir: PathBuf,
}

pub struct AppState {
    pub settings: RwLock<Settings>,
    pub token: RwLock<Option<String>>,
    pub logs: LogBuffer,
    pub http: ha_core::ha::Client,
    pub smart: Mutex<SmartConnect>,
    pub status: RwLock<NetStatus>,
    /// Incremented whenever loops must reload settings (save, server switch, token change).
    pub revision: watch::Sender<u64>,
    pub queue: Mutex<DeliveryQueue>,
    pub last_report: Mutex<Option<Instant>>,
    pub last_sensor_error: Mutex<Option<Instant>>,
    pub last_ws_error: Mutex<Option<Instant>>,
    pub quitting: AtomicBool,
    pub services_started: AtomicBool,
    pub window_save_gen: AtomicU64,
    pub paths: AppPaths,
    pub version: String,
    pub pending_deep_link: Mutex<Option<String>>,
    /// Result of the last update check (see `update.rs`).
    pub update: Mutex<crate::update::UpdateCheck>,
    /// Cooldowns for entity state-change notifications.
    pub notify_cooldowns: Mutex<ha_core::notify::Cooldowns>,
    /// Persistent notifications already seen (prevents duplicates on reconnect).
    pub persistent_seen: Mutex<ha_core::notify::SeenNotifications>,
    /// Recent desktop notifications listed in the tray menu.
    pub notifications: Mutex<std::collections::VecDeque<crate::notifications::RecentNotification>>,
}

impl AppState {
    pub fn new(settings: Settings, token: Option<String>, logs: LogBuffer, paths: AppPaths, version: String) -> Self {
        let server_name = settings
            .active_server()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let (revision, _) = watch::channel(0u64);
        let update = Mutex::new(crate::update::UpdateCheck::idle(&version));
        Self {
            settings: RwLock::new(settings),
            token: RwLock::new(token),
            logs,
            http: ha_core::ha::build_client(),
            smart: Mutex::new(SmartConnect::default()),
            status: RwLock::new(NetStatus::offline(server_name)),
            revision,
            queue: Mutex::new(DeliveryQueue::default()),
            last_report: Mutex::new(None),
            last_sensor_error: Mutex::new(None),
            last_ws_error: Mutex::new(None),
            quitting: AtomicBool::new(false),
            services_started: AtomicBool::new(false),
            window_save_gen: AtomicU64::new(0),
            paths,
            version,
            pending_deep_link: Mutex::new(None),
            update,
            notify_cooldowns: Mutex::new(ha_core::notify::Cooldowns::default()),
            persistent_seen: Mutex::new(ha_core::notify::SeenNotifications::default()),
            notifications: Mutex::new(std::collections::VecDeque::new()),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn token(&self) -> Option<String> {
        self.token
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .filter(|t| !t.trim().is_empty())
    }

    pub fn bump_revision(&self) {
        self.revision.send_modify(|value| *value = value.wrapping_add(1));
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    pub fn persist(&self) -> Result<(), String> {
        let settings = self.settings();
        ha_core::config::save_settings(&self.paths.settings, &settings)
    }

    pub fn status(&self) -> NetStatus {
        self.status.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_status(&self, status: NetStatus) {
        *self.status.write().unwrap_or_else(|e| e.into_inner()) = status;
    }
}
