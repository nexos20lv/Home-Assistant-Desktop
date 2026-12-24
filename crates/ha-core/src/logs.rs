//! In-memory log ring buffer shown in Preferences → Advanced.

use chrono::{Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;

pub const LOG_CAPACITY: usize = 300;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

pub struct LogBuffer {
    entries: Mutex<VecDeque<LogEntry>>,
    capacity: usize,
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::new(LOG_CAPACITY)
    }
}

impl LogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Mutex::new(VecDeque::with_capacity(capacity.min(1024))),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&self, level: &str, message: impl Into<String>, details: Option<String>) {
        let entry = LogEntry {
            timestamp: Local::now().to_rfc3339_opts(SecondsFormat::Secs, false),
            level: level.to_string(),
            message: message.into(),
            details: details.filter(|d| !d.is_empty()),
        };
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() == self.capacity {
            guard.pop_front();
        }
        guard.push_back(entry);
    }

    pub fn info(&self, message: impl Into<String>, details: Option<String>) {
        self.push("info", message, details);
    }

    pub fn warn(&self, message: impl Into<String>, details: Option<String>) {
        self.push("warn", message, details);
    }

    pub fn error(&self, message: impl Into<String>, details: Option<String>) {
        self.push("error", message, details);
    }

    /// Oldest first.
    pub fn entries(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    /// Newest first, as shown in the UI.
    pub fn recent(&self) -> Vec<LogEntry> {
        let mut list = self.entries();
        list.reverse();
        list
    }

    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Plain-text export, one line per entry, oldest first.
    pub fn export_text(&self) -> String {
        self.entries()
            .into_iter()
            .map(|entry| {
                let mut line = format!("{} [{}] {}", entry.timestamp, entry.level.to_uppercase(), entry.message);
                if let Some(details) = entry.details {
                    line.push_str(" | ");
                    line.push_str(&details.replace(['\r', '\n'], " "));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_entries() {
        let buffer = LogBuffer::new(3);
        for i in 1..=5 {
            buffer.info(format!("message {i}"), None);
        }
        let entries = buffer.entries();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].message, "message 3");
        assert_eq!(entries[2].message, "message 5");
        assert_eq!(buffer.recent()[0].message, "message 5");
    }

    #[test]
    fn formats_exports() {
        let buffer = LogBuffer::new(5);
        buffer.warn("Smart Connect switched", Some("remote".into()));
        buffer.error("Sensor delivery failed", None);
        let text = buffer.export_text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("[WARN] Smart Connect switched | remote"));
        assert!(lines[1].contains("[ERROR] Sensor delivery failed"));
    }

    #[test]
    fn clears_entries() {
        let buffer = LogBuffer::new(5);
        buffer.info("a", None);
        buffer.clear();
        assert!(buffer.entries().is_empty());
    }
}
