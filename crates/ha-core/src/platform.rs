//! Operating system collectors used by the sensor loop.
//!
//! CPU, memory, uptime, battery and idle time work on Windows, macOS and
//! Linux. Active app, Do Not Disturb and microphone/camera detection depend on
//! OS APIs: Windows has all of them, macOS has the active app, Linux reports
//! defaults.

use std::time::Duration;

use crate::sensors::{BatteryInfo, Snapshot};

/// CPU / memory sampler. Keeps sysinfo state between calls so the CPU
/// percentage is a delta between two samples.
pub struct Metrics {
    system: Option<sysinfo::System>,
    primed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MetricSample {
    pub cpu_percent: u8,
    pub mem_percent: u8,
    pub total_mem_bytes: u64,
    pub used_mem_bytes: u64,
    pub uptime_secs: u64,
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            system: sysinfo::System::new().ok(),
            primed: false,
        }
    }

    /// Blocking call. The first sample waits one sysinfo interval so the CPU
    /// percentage is meaningful instead of 0.
    pub fn sample(&mut self) -> MetricSample {
        let Some(system) = self.system.as_mut() else {
            return MetricSample {
                uptime_secs: sysinfo::System::uptime().unwrap_or(0),
                ..MetricSample::default()
            };
        };
        if !self.primed {
            let _ = system.refresh_cpu_usage();
            let _ = system.refresh_memory();
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            self.primed = true;
        }
        let _ = system.refresh_cpu_usage();
        let _ = system.refresh_memory();

        let cpu = system.global_cpu_usage().round().clamp(0.0, 100.0) as u8;
        let total = system.total_memory();
        let used = system.used_memory();
        let mem = if total > 0 {
            ((used as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
        } else {
            0
        };
        MetricSample {
            cpu_percent: cpu,
            mem_percent: mem,
            total_mem_bytes: total,
            used_mem_bytes: used,
            uptime_secs: sysinfo::System::uptime().unwrap_or(0),
        }
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

pub fn hostname() -> String {
    sysinfo::System::host_name()
        .ok()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Seconds since the last user input. Returns 0 when unavailable.
pub fn idle_seconds() -> u64 {
    user_idle::UserIdle::get_time()
        .map(|idle| idle.as_seconds())
        .unwrap_or(0)
}

/// Battery level and state, or `None` on desktops without a battery.
pub fn battery_info() -> Option<BatteryInfo> {
    let manager = battery::Manager::new().ok()?;
    let mut batteries = manager.batteries().ok()?;
    let battery = batteries.next()?.ok()?;
    let percent = (battery.state_of_charge().value * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    let status = match battery.state() {
        battery::State::Charging => "charging",
        battery::State::Discharging => "discharging",
        battery::State::Full => "full",
        _ => "unknown",
    };
    Some(BatteryInfo {
        percent,
        status: status.to_string(),
    })
}

/// Foreground application name (Windows and macOS only).
#[cfg(windows)]
pub fn active_app() -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut process_id: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut process_id);
        if process_id == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if handle.is_null() {
            return None;
        }
        let mut buffer = vec![0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let path = OsString::from_wide(&buffer[..len as usize]);
        let name = std::path::Path::new(&path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .filter(|stem| !stem.is_empty())?;
        Some(name)
    }
}

/// Foreground application name (Windows and macOS only).
#[cfg(target_os = "macos")]
pub fn active_app() -> Option<String> {
    let output = std::process::Command::new("osascript")
        .args([
            "-e",
            "tell application \"System Events\" to get name of first process whose frontmost is true",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn active_app() -> Option<String> {
    None
}

/// Windows: registry read (no PowerShell, no console window).
#[cfg(windows)]
fn consent_store_in_use(subkey: &str) -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    fn value_in_use(key: &RegKey) -> bool {
        if let Ok(value) = key.get_value::<u64, _>("LastUsedTimeStop") {
            return value == 0;
        }
        if let Ok(value) = key.get_value::<u32, _>("LastUsedTimeStop") {
            return value == 0;
        }
        false
    }

    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(subkey) else {
        return false;
    };
    if value_in_use(&root) {
        return true;
    }
    for name in root.enum_keys().flatten() {
        let Ok(child) = root.open_subkey(&name) else { continue };
        if value_in_use(&child) {
            return true;
        }
        for nested in child.enum_keys().flatten() {
            if let Ok(grandchild) = child.open_subkey(&nested) {
                if value_in_use(&grandchild) {
                    return true;
                }
            }
        }
    }
    false
}

/// Microphone and camera in use. Windows only; other platforms return false.
#[cfg(windows)]
pub fn media_in_use() -> (bool, bool) {
    let base = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
    let camera = consent_store_in_use(&format!("{base}\\webcam"));
    let mic = consent_store_in_use(&format!("{base}\\microphone"));
    (mic, camera)
}

#[cfg(not(windows))]
pub fn media_in_use() -> (bool, bool) {
    (false, false)
}

/// Do Not Disturb / Focus Assist active. Windows only.
///
/// Asks Windows for the current notification state (`SHQueryUserNotificationState`)
/// instead of reading the master notifications switch: the registry value
/// `NOC_GLOBAL_SETTING_TOASTS_ENABLED` is absent on current Windows 11, while
/// Do Not Disturb there reports `QUNS_QUIET_TIME`. Full-screen apps and
/// presentation mode are not treated as Do Not Disturb.
#[cfg(windows)]
pub fn dnd_active() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_QUIET_TIME};
    let mut state: i32 = 0;
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    hr >= 0 && state == QUNS_QUIET_TIME
}

#[cfg(not(windows))]
pub fn dnd_active() -> bool {
    false
}

/// Collect a full snapshot. Blocking: call it from a worker thread.
pub fn collect_snapshot(metrics: &mut Metrics) -> Snapshot {
    let sample = metrics.sample();
    let (mic, camera) = media_in_use();
    Snapshot {
        hostname: hostname(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        cpu_percent: sample.cpu_percent,
        mem_percent: sample.mem_percent,
        total_mem_bytes: sample.total_mem_bytes,
        used_mem_bytes: sample.used_mem_bytes,
        uptime_secs: sample.uptime_secs,
        idle_secs: idle_seconds(),
        active_app: active_app(),
        dnd: dnd_active(),
        mic,
        camera,
        battery: battery_info(),
    }
}

/// Short pause used before retrying a failed network call.
pub fn retry_delay(attempt: u32) -> Duration {
    crate::queue::backoff(attempt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_sample_returns_valid_percentages() {
        let mut metrics = Metrics::new();
        let sample = metrics.sample();
        assert!(sample.cpu_percent <= 100);
        assert!(sample.mem_percent <= 100);
        assert!(sample.total_mem_bytes > 0);
        assert!(sample.used_mem_bytes <= sample.total_mem_bytes);
        let second = metrics.sample();
        assert!(second.cpu_percent <= 100);
    }

    #[test]
    fn collects_a_complete_snapshot() {
        let mut metrics = Metrics::new();
        let snapshot = collect_snapshot(&mut metrics);
        assert!(!snapshot.hostname.is_empty());
        assert_eq!(snapshot.platform, std::env::consts::OS);
        assert!(snapshot.total_mem_bytes > 0);
    }
}
