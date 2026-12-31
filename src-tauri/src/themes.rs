//! Built-in and user CSS themes for the Home Assistant dashboard.

use ha_core::logs::LogBuffer;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePreset {
    pub id: String,
    pub name: String,
    pub content: String,
    pub custom: bool,
}

const BUILTIN: &[(&str, &str, &str)] = &[
    (
        "modern-inter",
        "Modern Inter Typography",
        include_str!("../../themes/modern-inter.css"),
    ),
    (
        "oled-black",
        "OLED Pure Black",
        include_str!("../../themes/oled-black.css"),
    ),
    (
        "kiosk-minimal",
        "Kiosk Minimal",
        include_str!("../../themes/kiosk-minimal.css"),
    ),
    (
        "frosted-glass",
        "Frosted Glass",
        include_str!("../../themes/frosted-glass.css"),
    ),
    (
        "cyberpunk-neon",
        "Cyberpunk Neon",
        include_str!("../../themes/cyberpunk-neon.css"),
    ),
];

/// Read the title from a leading `/* Theme: Name */` comment.
fn theme_title(content: &str, fallback: &str) -> String {
    for line in content.lines().take(10) {
        let clean = line
            .trim()
            .trim_start_matches("/*")
            .trim_end_matches("*/")
            .trim();
        let lower = clean.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("theme:") {
            let offset = clean.len() - rest.len();
            let title = clean[offset..].trim();
            if !title.is_empty() {
                return title.to_string();
            }
        }
    }
    fallback.to_string()
}

pub fn list(themes_dir: &Path, logs: &LogBuffer) -> Vec<ThemePreset> {
    let mut themes: Vec<ThemePreset> = BUILTIN
        .iter()
        .map(|(id, name, content)| ThemePreset {
            id: (*id).to_string(),
            name: (*name).to_string(),
            content: (*content).to_string(),
            custom: false,
        })
        .collect();

    let Ok(entries) = std::fs::read_dir(themes_dir) else {
        return themes;
    };
    let mut custom = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_css = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("css"))
            .unwrap_or(false);
        if !is_css {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) => {
                logs.warn(
                    "Could not read theme file",
                    Some(format!("{file_name}: {error}")),
                );
                continue;
            }
        };
        let fallback = file_name.trim_end_matches(".css").replace(['-', '_'], " ");
        custom.push(ThemePreset {
            id: format!("user:{file_name}"),
            name: theme_title(&content, &fallback),
            content,
            custom: true,
        });
    }
    custom.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    themes.extend(custom);
    themes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_theme_title_comments() {
        assert_eq!(theme_title("/* Theme: My Neon */\nbody{}", "fallback"), "My Neon");
        assert_eq!(theme_title("/*\n  theme: Kiosk Mode\n*/", "fallback"), "Kiosk Mode");
        assert_eq!(theme_title("body{}", "my theme"), "my theme");
    }

    #[test]
    fn lists_builtin_and_user_themes() {
        let dir = std::env::temp_dir().join(format!("ha-themes-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("mine.css"), "/* Theme: Mine */\nbody{}").unwrap();
        std::fs::write(dir.join("notes.txt"), "ignored").unwrap();
        let logs = LogBuffer::default();
        let themes = list(&dir, &logs);
        assert!(themes.iter().any(|t| t.id == "modern-inter" && !t.custom));
        let custom = themes.iter().find(|t| t.id == "user:mine.css").unwrap();
        assert_eq!(custom.name, "Mine");
        assert!(custom.custom);
        assert!(!themes.iter().any(|t| t.id.contains("notes")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
