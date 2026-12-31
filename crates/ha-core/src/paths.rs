//! Platform folders used by the app.

use std::path::PathBuf;

/// Name of the folder shared with the old Electron version.
pub const APP_FOLDER: &str = "home-assistant-desktop";

/// `~/.config/home-assistant-desktop` (Linux), `%APPDATA%\home-assistant-desktop`
/// (Windows), `~/Library/Application Support/home-assistant-desktop` (macOS).
pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_FOLDER)
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

/// Settings file written by the Electron version (read once, for migration).
pub fn legacy_config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// Plain-text token fallback, used only when the OS keychain is unavailable.
pub fn token_fallback_path() -> PathBuf {
    config_dir().join("token.dat")
}

/// Folder scanned for user CSS themes.
pub fn themes_dir() -> PathBuf {
    config_dir().join("themes")
}
