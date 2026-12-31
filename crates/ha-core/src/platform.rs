//! Operating system collectors used by the sensor loop.
//!
//! CPU, memory, uptime, battery and idle time work on Windows, macOS and
//! Linux. Active app, Do Not Disturb and microphone/camera detection depend on
//! OS APIs: Windows has all of them, macOS has the active app, and Linux uses
//! X11 / Hyprland tools, GNOME settings, gdbus idle time and /proc plus pactl
//! for microphone and camera use.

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
    #[cfg(target_os = "linux")]
    {
        linux::idle_seconds()
    }
    #[cfg(not(target_os = "linux"))]
    {
        user_idle::UserIdle::get_time()
            .map(|idle| idle.as_seconds())
            .unwrap_or(0)
    }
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

#[cfg(target_os = "linux")]
pub fn active_app() -> Option<String> {
    linux::active_app()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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

#[cfg(target_os = "linux")]
pub fn media_in_use() -> (bool, bool) {
    linux::media_in_use()
}

#[cfg(not(any(windows, target_os = "linux")))]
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

#[cfg(target_os = "linux")]
pub fn dnd_active() -> bool {
    linux::dnd_active()
}

#[cfg(not(any(windows, target_os = "linux")))]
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

/// Linux collectors.
///
/// - Idle time: `user-idle` (X11), then Mutter's `IdleMonitor.GetIdletime` via
///   `gdbus` (GNOME on Wayland and X11), then the `org.freedesktop.ScreenSaver`
///   interface (KDE and others).
/// - Active app: `xprop` (`_NET_ACTIVE_WINDOW`, `_NET_WM_PID`) and
///   `/proc/<pid>/comm`; on Hyprland `hyprctl activewindow -j` is tried first.
/// - Microphone: a PulseAudio / PipeWire-Pulse recording stream through
///   `pactl`, or a process that opened a capture device under `/dev/snd/pcm`.
/// - Camera: a process that opened a `/dev/video*` device.
/// - Do Not Disturb: `gsettings get org.gnome.desktop.notifications
///   show-banners` on GNOME (false = Do Not Disturb).
#[cfg(target_os = "linux")]
mod linux {
    fn run(program: &str, args: &[&str]) -> Option<String> {
        let output = std::process::Command::new(program).args(args).output().ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    /// First integer of a gdbus answer such as `(uint64 12345,)`.
    pub fn parse_dbus_number(raw: &str) -> Option<u64> {
        // Drop the D-Bus type names first: "(uint64 12345,)" must give 12345,
        // not the "64" of "uint64".
        let cleaned = raw
            .replace("uint64", " ")
            .replace("uint32", " ")
            .replace("uint16", " ")
            .replace("uint8", " ")
            .replace("int64", " ")
            .replace("int32", " ");
        let digits: String = cleaned
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            None
        } else {
            digits.parse().ok()
        }
    }

    /// Window id in `xprop -root -notype _NET_ACTIVE_WINDOW` output
    /// (`_NET_ACTIVE_WINDOW: window id # 0x3a00007, 0`). Zero means none.
    pub fn parse_window_id(raw: &str) -> Option<String> {
        let start = raw.find("0x")?;
        let hex: String = raw[start..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == 'x' || *c == 'X')
            .collect();
        let value = u64::from_str_radix(
            hex.trim_start_matches("0x").trim_start_matches("0X"),
            16,
        )
        .ok()?;
        if value == 0 {
            None
        } else {
            Some(hex)
        }
    }

    /// Process id in `xprop -notype _NET_WM_PID` (`_NET_WM_PID = 12345`).
    pub fn parse_pid(raw: &str) -> Option<u32> {
        let digits: String = raw
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse::<u32>().ok().filter(|pid| *pid > 0)
    }

    /// Application class in `hyprctl activewindow -j` output.
    pub fn parse_hyprland_class(raw: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let class = value
            .get("class")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("initialClass").and_then(|v| v.as_str()))?
            .trim();
        if class.is_empty() {
            None
        } else {
            Some(class.to_string())
        }
    }

    fn process_name(pid: u32) -> Option<String> {
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        let name = comm.trim();
        if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        }
    }

    fn x11_active_app() -> Option<String> {
        let root = run("xprop", &["-root", "-notype", "_NET_ACTIVE_WINDOW"])?;
        let window = parse_window_id(&root)?;
        let pid_raw = run("xprop", &["-id", &window, "-notype", "_NET_WM_PID"])?;
        let pid = parse_pid(&pid_raw)?;
        process_name(pid)
    }

    fn hyprland_active_app() -> Option<String> {
        let json = run("hyprctl", &["activewindow", "-j"])?;
        parse_hyprland_class(&json)
    }

    pub fn active_app() -> Option<String> {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            return hyprland_active_app().or_else(x11_active_app);
        }
        x11_active_app()
    }

    pub fn idle_seconds() -> u64 {
        if let Ok(idle) = user_idle::UserIdle::get_time() {
            if idle.as_seconds() > 0 {
                return idle.as_seconds();
            }
        }
        // GNOME / Mutter (Wayland and X11): IdleMonitor.GetIdletime in milliseconds.
        if let Some(out) = run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.gnome.Mutter.IdleMonitor",
                "--object-path",
                "/org/gnome/Mutter/IdleMonitor/Core",
                "--method",
                "org.gnome.Mutter.IdleMonitor.GetIdletime",
            ],
        ) {
            if let Some(ms) = parse_dbus_number(&out) {
                if ms > 0 {
                    return ms / 1000;
                }
            }
        }
        // KDE and other desktops that implement org.freedesktop.ScreenSaver.
        if let Some(out) = run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.freedesktop.ScreenSaver",
                "--object-path",
                "/org/freedesktop/ScreenSaver",
                "--method",
                "org.freedesktop.ScreenSaver.GetSessionIdleTime",
            ],
        ) {
            if let Some(secs) = parse_dbus_number(&out) {
                return secs;
            }
        }
        0
    }

    pub fn dnd_active() -> bool {
        // GNOME / Ubuntu: show-banners = false means Do Not Disturb is on.
        match run(
            "gsettings",
            &["get", "org.gnome.desktop.notifications", "show-banners"],
        ) {
            Some(out) => out.trim() == "false",
            None => false,
        }
    }

    /// True when the device path matches the wanted kind: `/dev/snd/pcmC1D0c`
    /// is a capture (microphone) device, `pcmC1D0p` is playback.
    pub fn media_path_matches(target: &str, prefix: &str, capture_only: bool) -> bool {
        if !target.starts_with(prefix) {
            return false;
        }
        !capture_only || target.ends_with('c')
    }

    fn proc_fds_using(prefix: &str, capture_only: bool) -> bool {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return false;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            for fd in fds.flatten() {
                if let Ok(target) = std::fs::read_link(fd.path()) {
                    if media_path_matches(&target.to_string_lossy(), prefix, capture_only) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn media_in_use() -> (bool, bool) {
        // PulseAudio / PipeWire-Pulse clients that record a source.
        let pulse_recording = matches!(
            run("pactl", &["list", "short", "source-outputs"]),
            Some(out) if !out.trim().is_empty()
        );
        let mic = pulse_recording || proc_fds_using("/dev/snd/pcm", true);
        let camera = proc_fds_using("/dev/video", false);
        (mic, camera)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_dbus_numbers() {
            assert_eq!(parse_dbus_number("(uint64 12345,)"), Some(12345));
            assert_eq!(parse_dbus_number("(uint32 0,)"), Some(0));
            assert_eq!(parse_dbus_number("error"), None);
        }

        #[test]
        fn parses_xprop_window_and_pid() {
            assert_eq!(
                parse_window_id("_NET_ACTIVE_WINDOW: window id # 0x3a00007, 0"),
                Some("0x3a00007".to_string())
            );
            assert_eq!(parse_window_id("_NET_ACTIVE_WINDOW: window id # 0x0, 0"), None);
            assert_eq!(parse_pid("_NET_WM_PID = 12345"), Some(12345));
            assert_eq!(parse_pid("12345"), Some(12345));
            assert_eq!(parse_pid("_NET_WM_PID = 0"), None);
            assert_eq!(parse_pid("no pid"), None);
        }

        #[test]
        fn parses_hyprland_active_window() {
            assert_eq!(
                parse_hyprland_class(r#"{"address":"0x1","class":"firefox","title":"Home"}"#),
                Some("firefox".to_string())
            );
            assert_eq!(
                parse_hyprland_class(r#"{"initialClass":"kitty"}"#),
                Some("kitty".to_string())
            );
            assert_eq!(parse_hyprland_class(r#"{"class":""}"#), None);
            assert_eq!(parse_hyprland_class("not json"), None);
        }

        #[test]
        fn matches_media_device_paths() {
            assert!(media_path_matches("/dev/snd/pcmC1D0c", "/dev/snd/pcm", true));
            assert!(!media_path_matches("/dev/snd/pcmC1D0p", "/dev/snd/pcm", true));
            assert!(media_path_matches("/dev/snd/pcmC1D0p", "/dev/snd/pcm", false));
            assert!(media_path_matches("/dev/video0", "/dev/video", false));
            assert!(!media_path_matches("/dev/snd/controlC0", "/dev/snd/pcm", true));
        }
    }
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
