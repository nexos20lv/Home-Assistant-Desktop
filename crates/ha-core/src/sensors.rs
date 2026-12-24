//! Turns a desktop snapshot into Home Assistant entity updates.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

use crate::config::Settings;

/// A reading of the local computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub hostname: String,
    pub platform: String,
    pub arch: String,
    pub cpu_percent: u8,
    pub mem_percent: u8,
    pub total_mem_bytes: u64,
    pub used_mem_bytes: u64,
    pub uptime_secs: u64,
    pub idle_secs: u64,
    pub active_app: Option<String>,
    pub dnd: bool,
    pub mic: bool,
    pub camera: bool,
    pub battery: Option<BatteryInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BatteryInfo {
    pub percent: u8,
    /// charging, discharging, full or unknown
    pub status: String,
}

/// Activity below this threshold marks the desktop as "Active".
pub const IDLE_STATUS_SECS: u64 = 300;
/// Idle above this threshold slows sensor reports down.
pub const IDLE_INTERVAL_SECS: u64 = 900;
/// Longest interval used on battery in Power Saver mode.
pub const POWER_SAVER_INTERVAL_SECS: u64 = 900;

impl Snapshot {
    pub fn free_mem_bytes(&self) -> u64 {
        self.total_mem_bytes.saturating_sub(self.used_mem_bytes)
    }

    pub fn is_idle(&self) -> bool {
        self.idle_secs >= IDLE_STATUS_SECS
    }

    pub fn uptime_hours(&self) -> f64 {
        self.uptime_secs as f64 / 3600.0
    }

    pub fn is_on_battery(&self) -> bool {
        self.battery
            .as_ref()
            .map(|b| b.status != "charging" && b.status != "full")
            .unwrap_or(false)
    }

    pub fn is_charging(&self) -> bool {
        self.battery.as_ref().map(|b| b.status == "charging").unwrap_or(false)
    }
}

/// An entity update ready to be sent to `POST /api/states/<entity_id>`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportRequest {
    pub entity_id: String,
    pub payload: Value,
}

impl ReportRequest {
    fn new(object_id: &str, state: Value, attributes: Value) -> Self {
        Self {
            entity_id: object_id.to_string(),
            payload: json!({ "state": state, "attributes": attributes }),
        }
    }
}

/// Lowercase hostname limited to `a-z`, `0-9` and `_` for entity ids.
pub fn safe_hostname(hostname: &str) -> String {
    let cleaned: String = hostname
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "unknown_pc".to_string()
    } else {
        trimmed
    }
}

fn gb(bytes: u64) -> String {
    format!("{:.2}", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

/// Build every entity update for the given snapshot and settings.
pub fn build_reports(snapshot: &Snapshot, settings: &Settings) -> Vec<ReportRequest> {
    let host = if snapshot.hostname.trim().is_empty() {
        "Unknown PC".to_string()
    } else {
        snapshot.hostname.trim().to_string()
    };
    let prefix = safe_hostname(&host);
    let unique = settings.install_id.as_str();
    let mut reports = Vec::new();

    reports.push(ReportRequest::new(
        &format!("sensor.{prefix}_desktop_cpu_usage"),
        json!(snapshot.cpu_percent),
        json!({
            "friendly_name": format!("{host} CPU Usage"),
            "unit_of_measurement": "%",
            "icon": "mdi:cpu-64-bit",
            "unique_id": format!("{unique}_cpu"),
        }),
    ));

    reports.push(ReportRequest::new(
        &format!("sensor.{prefix}_desktop_memory_usage"),
        json!(snapshot.mem_percent),
        json!({
            "friendly_name": format!("{host} Memory Usage"),
            "unit_of_measurement": "%",
            "icon": "mdi:memory",
            "total_memory_gb": gb(snapshot.total_mem_bytes),
            "free_memory_gb": gb(snapshot.free_mem_bytes()),
            "unique_id": format!("{unique}_memory"),
        }),
    ));

    reports.push(ReportRequest::new(
        &format!("sensor.{prefix}_desktop_uptime"),
        json!(format!("{:.2}", snapshot.uptime_hours())),
        json!({
            "friendly_name": format!("{host} Uptime"),
            "unit_of_measurement": "h",
            "icon": "mdi:clock-outline",
            "unique_id": format!("{unique}_uptime"),
        }),
    ));

    let active_app = match (&snapshot.active_app, settings.report_active_app) {
        (Some(app), true) if !app.trim().is_empty() => app.trim().to_string(),
        (_, true) => "Unknown".to_string(),
        (_, false) => "hidden".to_string(),
    };
    reports.push(ReportRequest::new(
        &format!("sensor.{prefix}_desktop_status"),
        json!(if snapshot.is_idle() { "Idle" } else { "Active" }),
        json!({
            "friendly_name": format!("{host} Status"),
            "hostname": host,
            "platform": snapshot.platform,
            "arch": snapshot.arch,
            "uptime_hours": format!("{:.2}", snapshot.uptime_hours()),
            "is_idle": snapshot.is_idle(),
            "active_app": active_app,
            "dnd_mode": snapshot.dnd,
            "icon": "mdi:desktop-tower",
            "unique_id": format!("{unique}_status"),
        }),
    ));

    if settings.report_active_app {
        reports.push(ReportRequest::new(
            &format!("sensor.{prefix}_desktop_active_app"),
            json!(active_app),
            json!({
                "friendly_name": format!("{host} Active App"),
                "icon": "mdi:application",
                "unique_id": format!("{unique}_active_app"),
            }),
        ));
    }

    if settings.report_media {
        let mic = settings.report_mic && snapshot.mic;
        let camera = settings.report_camera && snapshot.camera;
        let in_use = mic || camera;
        let icon = if camera {
            "mdi:camera"
        } else if mic {
            "mdi:microphone"
        } else {
            "mdi:camera-off"
        };
        reports.push(ReportRequest::new(
            &format!("sensor.{prefix}_desktop_media_status"),
            json!(if in_use { "In Use" } else { "Idle" }),
            json!({
                "friendly_name": format!("{host} Media Activity"),
                "camera_active": camera,
                "microphone_active": mic,
                "icon": icon,
                "unique_id": format!("{unique}_media"),
            }),
        ));

        if settings.report_mic {
            reports.push(ReportRequest::new(
                &format!("binary_sensor.{prefix}_desktop_microphone"),
                json!(if mic { "on" } else { "off" }),
                json!({
                    "friendly_name": format!("{host} Microphone"),
                    "icon": "mdi:microphone",
                    "unique_id": format!("{unique}_mic"),
                }),
            ));
        }
        if settings.report_camera {
            reports.push(ReportRequest::new(
                &format!("binary_sensor.{prefix}_desktop_camera"),
                json!(if camera { "on" } else { "off" }),
                json!({
                    "friendly_name": format!("{host} Camera"),
                    "icon": "mdi:camera",
                    "unique_id": format!("{unique}_camera"),
                }),
            ));
        }
    }

    if settings.report_dnd {
        reports.push(ReportRequest::new(
            &format!("binary_sensor.{prefix}_desktop_dnd"),
            json!(if snapshot.dnd { "on" } else { "off" }),
            json!({
                "friendly_name": format!("{host} Do Not Disturb"),
                "icon": "mdi:minus-circle",
                "unique_id": format!("{unique}_dnd"),
            }),
        ));
    }

    if let Some(battery) = &snapshot.battery {
        let icon = match battery.status.as_str() {
            "charging" => "mdi:battery-charging",
            "full" => "mdi:battery",
            _ => "mdi:battery",
        };
        reports.push(ReportRequest::new(
            &format!("sensor.{prefix}_desktop_battery"),
            json!(battery.percent),
            json!({
                "friendly_name": format!("{host} Battery"),
                "unit_of_measurement": "%",
                "icon": icon,
                "status": battery.status,
                "unique_id": format!("{unique}_battery"),
            }),
        ));
    }

    reports
}

/// Time between two sensor reports.
///
/// Idle systems report at most every 5 minutes. With Power Saver on, a laptop
/// on battery reports at most every 15 minutes.
pub fn effective_interval(
    base_minutes: u64,
    idle_secs: u64,
    on_battery: bool,
    charging: bool,
    power_saver: bool,
) -> Duration {
    let mut secs = base_minutes.max(1) * 60;
    if idle_secs >= IDLE_INTERVAL_SECS {
        secs = secs.max(300);
    }
    if power_saver && on_battery && !charging {
        secs = secs.max(POWER_SAVER_INTERVAL_SECS);
    }
    Duration::from_secs(secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> Snapshot {
        Snapshot {
            hostname: "My-PC".into(),
            platform: "linux".into(),
            arch: "x86_64".into(),
            cpu_percent: 37,
            mem_percent: 52,
            total_mem_bytes: 16 * 1024 * 1024 * 1024,
            used_mem_bytes: 8 * 1024 * 1024 * 1024,
            uptime_secs: 7200,
            idle_secs: 10,
            active_app: Some("Firefox".into()),
            dnd: false,
            mic: true,
            camera: false,
            battery: Some(BatteryInfo {
                percent: 80,
                status: "charging".into(),
            }),
        }
    }

    fn sample_settings() -> Settings {
        let mut s = Settings {
            install_id: "install-1".into(),
            ..Settings::default()
        };
        s.normalize();
        // normalize() creates a server only when a URL exists; force one here
        // so the settings stay deterministic.
        s.servers.clear();
        s.ha_url.clear();
        s.active_server_id.clear();
        s
    }

    fn find<'a>(reports: &'a [ReportRequest], entity: &str) -> &'a ReportRequest {
        reports
            .iter()
            .find(|r| r.entity_id == entity)
            .unwrap_or_else(|| panic!("missing {entity}"))
    }

    #[test]
    fn sanitizes_hostnames() {
        assert_eq!(safe_hostname("My-PC.local"), "my_pc_local");
        assert_eq!(safe_hostname("  DESKTOP_01 "), "desktop_01");
        assert_eq!(safe_hostname("---"), "unknown_pc");
        assert_eq!(safe_hostname(""), "unknown_pc");
    }

    #[test]
    fn builds_the_documented_entities() {
        let reports = build_reports(&sample_snapshot(), &sample_settings());
        let memory = find(&reports, "sensor.my_pc_desktop_memory_usage");
        assert_eq!(memory.payload["state"], 52);
        assert_eq!(memory.payload["attributes"]["total_memory_gb"], "16.00");
        assert_eq!(memory.payload["attributes"]["free_memory_gb"], "8.00");
        assert_eq!(memory.payload["attributes"]["unique_id"], "install-1_memory");

        let cpu = find(&reports, "sensor.my_pc_desktop_cpu_usage");
        assert_eq!(cpu.payload["state"], 37);
        assert_eq!(cpu.payload["attributes"]["unit_of_measurement"], "%");

        let status = find(&reports, "sensor.my_pc_desktop_status");
        assert_eq!(status.payload["state"], "Active");
        assert_eq!(status.payload["attributes"]["active_app"], "Firefox");
        assert_eq!(status.payload["attributes"]["hostname"], "My-PC");

        let uptime = find(&reports, "sensor.my_pc_desktop_uptime");
        assert_eq!(uptime.payload["state"], "2.00");

        let active_app = find(&reports, "sensor.my_pc_desktop_active_app");
        assert_eq!(active_app.payload["state"], "Firefox");

        let media = find(&reports, "sensor.my_pc_desktop_media_status");
        assert_eq!(media.payload["state"], "In Use");
        assert_eq!(media.payload["attributes"]["microphone_active"], true);
        assert_eq!(media.payload["attributes"]["camera_active"], false);
        assert_eq!(media.payload["attributes"]["icon"], "mdi:microphone");

        let mic = find(&reports, "binary_sensor.my_pc_desktop_microphone");
        assert_eq!(mic.payload["state"], "on");
        let camera = find(&reports, "binary_sensor.my_pc_desktop_camera");
        assert_eq!(camera.payload["state"], "off");
        let dnd = find(&reports, "binary_sensor.my_pc_desktop_dnd");
        assert_eq!(dnd.payload["state"], "off");

        let battery = find(&reports, "sensor.my_pc_desktop_battery");
        assert_eq!(battery.payload["state"], 80);
        assert_eq!(battery.payload["attributes"]["status"], "charging");
        assert_eq!(battery.payload["attributes"]["icon"], "mdi:battery-charging");
    }

    #[test]
    fn respects_disabled_reporters() {
        let mut settings = sample_settings();
        settings.report_media = false;
        settings.report_active_app = false;
        settings.report_dnd = false;
        let reports = build_reports(&sample_snapshot(), &settings);
        assert!(reports.iter().all(|r| !r.entity_id.contains("media")));
        assert!(reports.iter().all(|r| !r.entity_id.contains("microphone")));
        assert!(reports.iter().all(|r| !r.entity_id.contains("camera")));
        assert!(reports.iter().all(|r| !r.entity_id.contains("dnd")));
        assert!(reports.iter().all(|r| !r.entity_id.contains("active_app")));
        let status = find(&reports, "sensor.my_pc_desktop_status");
        assert_eq!(status.payload["attributes"]["active_app"], "hidden");
    }

    #[test]
    fn reports_idle_status_and_skips_battery_when_missing() {
        let mut snapshot = sample_snapshot();
        snapshot.idle_secs = 600;
        snapshot.battery = None;
        let reports = build_reports(&snapshot, &sample_settings());
        assert_eq!(find(&reports, "sensor.my_pc_desktop_status").payload["state"], "Idle");
        assert!(reports.iter().all(|r| !r.entity_id.contains("battery")));
    }

    #[test]
    fn computes_effective_intervals() {
        assert_eq!(effective_interval(1, 0, false, false, false), Duration::from_secs(60));
        assert_eq!(effective_interval(1, 1000, false, false, false), Duration::from_secs(300));
        assert_eq!(effective_interval(5, 1000, false, false, false), Duration::from_secs(300));
        assert_eq!(effective_interval(15, 1000, false, false, false), Duration::from_secs(900));
        assert_eq!(effective_interval(1, 0, true, false, true), Duration::from_secs(900));
        assert_eq!(effective_interval(1, 0, true, true, true), Duration::from_secs(60));
        assert_eq!(effective_interval(1, 0, true, false, false), Duration::from_secs(60));
    }
}
