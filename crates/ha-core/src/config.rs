//! Persistent settings, server profiles and migration from the Electron version.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

use crate::urls::{normalize_url, startup_url};

pub const DEFAULT_DISPLAY_SCALE: u16 = 100;
pub const MIN_DISPLAY_SCALE: u16 = 50;
pub const MAX_DISPLAY_SCALE: u16 = 200;
pub const SUPPORTED_LANGUAGES: [&str; 8] = ["en", "fr", "es", "de", "it", "pt", "nl", "he"];
pub const DEFAULT_MEDIA_ENTITY: &str = "media_player.all";
pub const SENSOR_INTERVALS: [u64; 3] = [1, 5, 15];
pub const THEME_CHOICES: [&str; 3] = ["system", "light", "dark"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerProfile {
    pub id: String,
    pub name: String,
    pub local_url: String,
    pub remote_url: String,
    pub use_remote: bool,
    pub smart_connect: bool,
}

impl Default for ServerProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            local_url: String::new(),
            remote_url: String::new(),
            use_remote: false,
            smart_connect: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowState {
    pub width: f64,
    pub height: f64,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1200.0,
            height: 800.0,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub ha_url: String,
    pub remote_url: String,
    pub use_remote: bool,
    pub smart_connect_enabled: bool,
    pub startup_path: String,
    pub servers: Vec<ServerProfile>,
    pub active_server_id: String,
    pub display_scale: u16,
    pub custom_css: String,
    pub startup_scripts: String,
    pub startup_scripts_safe_mode: bool,
    pub report_media: bool,
    pub report_dnd: bool,
    pub report_mic: bool,
    pub report_camera: bool,
    pub report_active_app: bool,
    pub sensor_interval_minutes: u64,
    pub power_saver_mode: bool,
    pub auto_launch: bool,
    pub auto_update: bool,
    /// Desktop notifications: system toast + entry in the tray menu.
    pub desktop_notifications: bool,
    /// Notify when Home Assistant creates a persistent notification.
    pub notify_persistent: bool,
    /// Comma-separated entity ids whose state changes trigger a notification.
    pub notify_entities: String,
    /// Controller (gamepad) navigation in the dashboard window.
    pub gamepad_navigation: bool,
    pub global_shortcut: bool,
    pub media_player_entity: String,
    pub theme: String,
    /// Empty means "follow the system language".
    pub language: String,
    pub window: WindowState,
    pub install_id: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ha_url: String::new(),
            remote_url: String::new(),
            use_remote: false,
            smart_connect_enabled: true,
            startup_path: String::new(),
            servers: Vec::new(),
            active_server_id: String::new(),
            display_scale: DEFAULT_DISPLAY_SCALE,
            custom_css: String::new(),
            startup_scripts: String::new(),
            startup_scripts_safe_mode: true,
            report_media: true,
            report_dnd: true,
            report_mic: true,
            report_camera: true,
            report_active_app: true,
            sensor_interval_minutes: 1,
            power_saver_mode: false,
            auto_launch: false,
            auto_update: true,
            desktop_notifications: true,
            notify_persistent: true,
            notify_entities: String::new(),
            gamepad_navigation: true,
            global_shortcut: false,
            media_player_entity: DEFAULT_MEDIA_ENTITY.to_string(),
            theme: "system".to_string(),
            language: String::new(),
            window: WindowState::default(),
            install_id: String::new(),
        }
    }
}

impl Settings {
    /// True when the app has enough information to open the dashboard.
    pub fn is_configured(&self) -> bool {
        !self.ha_url.is_empty() || !self.remote_url.is_empty()
    }

    pub fn active_server(&self) -> Option<&ServerProfile> {
        self.servers
            .iter()
            .find(|s| s.id == self.active_server_id)
            .or_else(|| self.servers.first())
    }

    /// Copy the active server profile into the top-level URL fields.
    pub fn sync_active_server(&mut self) {
        if let Some(server) = self.active_server().cloned() {
            self.active_server_id = server.id;
            self.ha_url = server.local_url.clone();
            self.remote_url = server.remote_url.clone();
            self.use_remote = server.use_remote;
            self.smart_connect_enabled = server.smart_connect;
        }
    }

    /// Copy the top-level URL fields into the active server profile.
    pub fn sync_into_active_server(&mut self) {
        let active_id = self.active_server_id.clone();
        let index = self
            .servers
            .iter()
            .position(|s| s.id == active_id)
            .unwrap_or(0);
        if let Some(server) = self.servers.get_mut(index) {
            server.local_url = normalize_url(&self.ha_url);
            server.remote_url = normalize_url(&self.remote_url);
            server.use_remote = self.use_remote;
            server.smart_connect = self.smart_connect_enabled;
        }
    }

    /// Make `id` the active server. Returns false when the id is unknown.
    pub fn switch_server(&mut self, id: &str) -> bool {
        let Some(server) = self.servers.iter().find(|s| s.id == id).cloned() else {
            return false;
        };
        self.active_server_id = server.id;
        self.sync_active_server();
        true
    }

    /// URL currently preferred without any network check.
    pub fn preferred_url(&self) -> String {
        if self.use_remote && !self.remote_url.is_empty() {
            self.remote_url.clone()
        } else if !self.ha_url.is_empty() {
            self.ha_url.clone()
        } else {
            self.remote_url.clone()
        }
    }

    /// URL to open in the dashboard window, including the startup path.
    pub fn startup_url(&self, base: &str) -> String {
        startup_url(base, &self.startup_path)
    }

    /// Clean up values coming from disk or from the UI.
    pub fn normalize(&mut self) {
        self.ha_url = normalize_url(&self.ha_url);
        self.remote_url = normalize_url(&self.remote_url);
        self.startup_path = normalize_startup_path(&self.startup_path);
        self.display_scale = self
            .display_scale
            .clamp(MIN_DISPLAY_SCALE, MAX_DISPLAY_SCALE);
        if !SENSOR_INTERVALS.contains(&self.sensor_interval_minutes) {
            self.sensor_interval_minutes = 1;
        }
        let language = self.language.trim().to_ascii_lowercase();
        self.language = if language.is_empty() || SUPPORTED_LANGUAGES.contains(&language.as_str()) {
            language
        } else {
            "en".to_string()
        };
        let theme = self.theme.trim().to_ascii_lowercase();
        self.theme = if THEME_CHOICES.contains(&theme.as_str()) {
            theme
        } else {
            "system".to_string()
        };
        self.notify_entities = crate::notify::format_entity_list(&crate::notify::parse_entity_list(
            &self.notify_entities,
        ));
        self.media_player_entity = self.media_player_entity.trim().to_string();
        if self.media_player_entity.is_empty() {
            self.media_player_entity = DEFAULT_MEDIA_ENTITY.to_string();
        }

        // Normalize server profiles and guarantee unique ids.
        let mut seen = HashSet::new();
        for (index, server) in self.servers.iter_mut().enumerate() {
            server.name = server.name.trim().to_string();
            server.local_url = normalize_url(&server.local_url);
            server.remote_url = normalize_url(&server.remote_url);
            if server.id.trim().is_empty() || !seen.insert(server.id.clone()) {
                let mut candidate = format!("s{}", index + 1);
                while !seen.insert(candidate.clone()) {
                    candidate.push('x');
                }
                server.id = candidate;
            }
            if server.name.is_empty() {
                server.name = if server.local_url.is_empty() {
                    format!("Server {}", index + 1)
                } else {
                    hostname_of(&server.local_url)
                };
            }
        }
        self.servers
            .retain(|s| !s.local_url.is_empty() || !s.remote_url.is_empty());

        // Single-server data becomes a "Home" profile.
        if self.servers.is_empty() && (!self.ha_url.is_empty() || !self.remote_url.is_empty()) {
            self.servers.push(ServerProfile {
                id: "1".to_string(),
                name: "Home".to_string(),
                local_url: self.ha_url.clone(),
                remote_url: self.remote_url.clone(),
                use_remote: self.use_remote,
                smart_connect: self.smart_connect_enabled,
            });
            self.active_server_id = "1".to_string();
        }

        if !self.servers.is_empty() {
            let active_exists = self
                .servers
                .iter()
                .any(|s| s.id == self.active_server_id);
            if !active_exists {
                let matched = self
                    .servers
                    .iter()
                    .find(|s| !self.ha_url.is_empty() && s.local_url == self.ha_url)
                    .map(|s| s.id.clone());
                self.active_server_id = matched.unwrap_or_else(|| self.servers[0].id.clone());
            }
            self.sync_active_server();
        } else {
            self.active_server_id.clear();
        }

        if !self.window.width.is_finite() || self.window.width < 480.0 {
            self.window.width = 1200.0;
        }
        if !self.window.height.is_finite() || self.window.height < 360.0 {
            self.window.height = 800.0;
        }
        if self.install_id.trim().is_empty() {
            self.install_id = uuid::Uuid::new_v4().to_string();
        }
    }

    /// Import settings written by the Electron version (`electron-store`).
    pub fn from_legacy_json(value: &serde_json::Value) -> Self {
        let mut settings = Settings::default();
        let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let flag = |key: &str, default: bool| value.get(key).and_then(|v| v.as_bool()).unwrap_or(default);

        settings.ha_url = text("haUrl").unwrap_or_default();
        settings.remote_url = text("remoteUrl").unwrap_or_default();
        settings.use_remote = flag("useRemote", false);
        settings.smart_connect_enabled = flag("smartConnectEnabled", true);
        settings.startup_path = text("startupPath").unwrap_or_default();
        settings.custom_css = text("customCSS").unwrap_or_default();
        settings.startup_scripts = text("startupScripts").unwrap_or_default();
        settings.startup_scripts_safe_mode = flag("startupScriptsSafeMode", true);
        settings.report_media = flag("reportMedia", true);
        settings.report_dnd = flag("reportDnd", true);
        settings.report_mic = flag("reportMic", true);
        settings.report_camera = flag("reportCamera", true);
        settings.report_active_app = flag("reportActiveApp", true);
        settings.power_saver_mode = flag("powerSaverMode", false);
        settings.auto_launch = flag("autoLaunch", false);
        settings.auto_update = flag("autoUpdate", true);
        settings.gamepad_navigation = flag("gamepadNavigation", true);
        settings.global_shortcut = flag("globalShortcut", false);
        settings.media_player_entity = text("mediaPlayerEntity").unwrap_or_default();
        settings.display_scale = value
            .get("displayScale")
            .and_then(|v| v.as_u64())
            .map(|v| v as u16)
            .unwrap_or(DEFAULT_DISPLAY_SCALE);
        settings.sensor_interval_minutes = value
            .get("sensorIntervalMinutes")
            .and_then(|v| v.as_u64())
            .unwrap_or(1);
        settings.theme = match text("shellTheme").as_deref() {
            Some("light") => "light".to_string(),
            Some("dark") | Some("oled") | Some("frosted") => "dark".to_string(),
            _ => "system".to_string(),
        };
        settings.language = text("app-language").unwrap_or_default();
        if let Some(bounds) = value.get("windowBounds") {
            if let Some(width) = bounds.get("width").and_then(|v| v.as_f64()) {
                settings.window.width = width;
            }
            if let Some(height) = bounds.get("height").and_then(|v| v.as_f64()) {
                settings.window.height = height;
            }
            settings.window.x = bounds.get("x").and_then(|v| v.as_f64());
            settings.window.y = bounds.get("y").and_then(|v| v.as_f64());
        }
        settings.window.maximized = flag("windowMaximized", false);

        if let Some(servers) = value.get("servers").and_then(|v| v.as_array()) {
            for entry in servers {
                settings.servers.push(ServerProfile {
                    id: entry.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: entry.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    local_url: entry.get("localUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    remote_url: entry.get("remoteUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    use_remote: entry.get("useRemote").and_then(|v| v.as_bool()).unwrap_or(false),
                    smart_connect: entry.get("smartConnect").and_then(|v| v.as_bool()).unwrap_or(true),
                });
            }
        }
        settings.active_server_id = text("activeServerId").unwrap_or_default();
        settings.normalize();
        settings
    }

    /// Token stored in plain text by the Electron version, if any.
    pub fn legacy_token(value: &serde_json::Value) -> Option<String> {
        value
            .get("apiToken")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    }
}

fn normalize_startup_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn hostname_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "Home".to_string())
}

/// Load `settings.json`. Missing file returns `Ok(None)`.
pub fn load_settings(path: &Path) -> Result<Option<Settings>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut settings: Settings =
                serde_json::from_str(&text).map_err(|e| format!("invalid settings file: {e}"))?;
            settings.normalize();
            Ok(Some(settings))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read settings: {e}")),
    }
}

/// Save `settings.json` atomically (write a temp file, then rename).
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create config folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("cannot write settings: {e}"))?;
    if std::fs::rename(&tmp, path).is_err() {
        // Windows refuses to rename over an existing file.
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path).map_err(|e| format!("cannot replace settings: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_match_the_documented_behavior() {
        let s = Settings::default();
        assert!(s.smart_connect_enabled);
        assert_eq!(s.display_scale, 100);
        assert_eq!(s.sensor_interval_minutes, 1);
        assert_eq!(s.media_player_entity, "media_player.all");
        assert!(s.startup_scripts_safe_mode);
        assert!(s.auto_update);
        assert!(s.desktop_notifications);
        assert!(s.notify_persistent);
        assert!(s.notify_entities.is_empty());
        assert!(s.gamepad_navigation);
        assert!(!s.is_configured());
    }

    #[test]
    fn normalizes_and_clamps_values() {
        let mut s = Settings {
            ha_url: " 192.168.1.5:8123/ ".into(),
            remote_url: "HTTPS://abc.ui.nabu.casa/".into(),
            display_scale: 900,
            sensor_interval_minutes: 7,
            theme: "neon".into(),
            language: "xx".into(),
            install_id: String::new(),
            notify_entities: " Binary_Sensor.Door , bad , binary_sensor.door ".into(),
            ..Settings::default()
        };
        s.normalize();
        assert_eq!(s.notify_entities, "binary_sensor.door");
        assert_eq!(s.ha_url, "http://192.168.1.5:8123");
        assert_eq!(s.remote_url, "HTTPS://abc.ui.nabu.casa");
        assert_eq!(s.display_scale, MAX_DISPLAY_SCALE);
        assert_eq!(s.sensor_interval_minutes, 1);
        assert_eq!(s.theme, "system");
        assert_eq!(s.language, "en");
        assert!(!s.install_id.is_empty());
        assert!(s.is_configured());

        let mut low = Settings {
            display_scale: 10,
            install_id: "fixed".into(),
            ..Settings::default()
        };
        low.normalize();
        assert_eq!(low.display_scale, MIN_DISPLAY_SCALE);
        assert_eq!(low.install_id, "fixed");
    }

    #[test]
    fn single_server_becomes_home_profile() {
        let mut s = Settings {
            ha_url: "http://ha.local:8123".into(),
            remote_url: "https://ha.example.com".into(),
            install_id: "id".into(),
            ..Settings::default()
        };
        s.normalize();
        assert_eq!(s.servers.len(), 1);
        assert_eq!(s.servers[0].name, "Home");
        assert_eq!(s.active_server_id, s.servers[0].id);
        assert_eq!(s.servers[0].local_url, "http://ha.local:8123");
    }

    #[test]
    fn switching_servers_updates_top_level_fields() {
        let mut s = Settings {
            servers: vec![
                ServerProfile {
                    id: "a".into(),
                    name: "Home".into(),
                    local_url: "http://home.local:8123".into(),
                    remote_url: String::new(),
                    use_remote: false,
                    smart_connect: true,
                },
                ServerProfile {
                    id: "b".into(),
                    name: "Office".into(),
                    local_url: "http://office.local:8123".into(),
                    remote_url: "https://office.example.com".into(),
                    use_remote: true,
                    smart_connect: false,
                },
            ],
            active_server_id: "a".into(),
            install_id: "id".into(),
            ..Settings::default()
        };
        s.normalize();
        assert_eq!(s.ha_url, "http://home.local:8123");
        assert!(s.switch_server("b"));
        assert_eq!(s.ha_url, "http://office.local:8123");
        assert_eq!(s.remote_url, "https://office.example.com");
        assert!(s.use_remote);
        assert!(!s.smart_connect_enabled);
        assert!(!s.switch_server("missing"));
    }

    #[test]
    fn top_level_edits_can_be_pushed_into_the_active_server() {
        let mut s = Settings {
            servers: vec![ServerProfile {
                id: "1".into(),
                name: "Home".into(),
                local_url: "http://old.local:8123".into(),
                remote_url: String::new(),
                use_remote: false,
                smart_connect: true,
            }],
            active_server_id: "1".into(),
            install_id: "id".into(),
            ..Settings::default()
        };
        s.normalize();
        s.ha_url = "new.local:8123".into();
        s.use_remote = true;
        s.smart_connect_enabled = false;
        s.sync_into_active_server();
        s.normalize();
        assert_eq!(s.ha_url, "http://new.local:8123");
        assert_eq!(s.servers[0].local_url, "http://new.local:8123");
        assert!(s.use_remote);
        assert!(!s.smart_connect_enabled);
    }

    #[test]
    fn imports_electron_settings() {
        let legacy = json!({
            "haUrl": "http://192.168.1.10:8123/",
            "remoteUrl": "https://me.ui.nabu.casa",
            "smartConnectEnabled": false,
            "autoUpdate": false,
            "gamepadNavigation": false,
            "startupPath": "lovelace/home",
            "displayScale": 90,
            "shellTheme": "frosted",
            "app-language": "fr",
            "mediaPlayerEntity": "media_player.living_room",
            "sensorIntervalMinutes": 5,
            "reportMic": false,
            "windowBounds": { "width": 1500, "height": 950, "x": 10, "y": 20 },
            "windowMaximized": true,
            "servers": [
                { "id": "1", "name": "Home", "localUrl": "http://192.168.1.10:8123/", "remoteUrl": "https://me.ui.nabu.casa", "useRemote": false, "smartConnect": false }
            ],
            "activeServerId": "1",
            "apiToken": "secret-token"
        });
        let s = Settings::from_legacy_json(&legacy);
        assert_eq!(s.ha_url, "http://192.168.1.10:8123");
        assert_eq!(s.startup_path, "/lovelace/home");
        assert_eq!(s.display_scale, 90);
        assert_eq!(s.theme, "dark");
        assert!(!s.auto_update);
        assert!(!s.gamepad_navigation);
        assert_eq!(s.language, "fr");
        assert_eq!(s.media_player_entity, "media_player.living_room");
        assert_eq!(s.sensor_interval_minutes, 5);
        assert!(!s.report_mic);
        assert_eq!(s.window.width, 1500.0);
        assert_eq!(s.window.x, Some(10.0));
        assert!(s.window.maximized);
        assert_eq!(s.servers.len(), 1);
        assert_eq!(s.active_server_id, "1");
        assert_eq!(Settings::legacy_token(&legacy).as_deref(), Some("secret-token"));
    }

    #[test]
    fn saves_and_loads_settings_round_trip() {
        let dir = std::env::temp_dir().join(format!("ha-core-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");
        let mut s = Settings {
            ha_url: "http://ha.local:8123".into(),
            install_id: "fixed".into(),
            ..Settings::default()
        };
        s.normalize();
        save_settings(&path, &s).unwrap();
        let loaded = load_settings(&path).unwrap().unwrap();
        assert_eq!(loaded, s);
        // Saving twice replaces the file.
        let mut changed = loaded.clone();
        changed.display_scale = 110;
        save_settings(&path, &changed).unwrap();
        assert_eq!(load_settings(&path).unwrap().unwrap().display_scale, 110);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(load_settings(&path).unwrap().is_none());
    }

    #[test]
    fn startup_url_uses_the_active_base() {
        let mut s = Settings {
            startup_path: "lovelace/energy".into(),
            install_id: "id".into(),
            ..Settings::default()
        };
        s.normalize();
        assert_eq!(
            s.startup_url("https://ha.example.com/"),
            "https://ha.example.com/lovelace/energy"
        );
    }
}
