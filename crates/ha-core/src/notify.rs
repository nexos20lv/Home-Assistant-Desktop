//! Turns Home Assistant WebSocket events into desktop notifications.
//!
//! Pure decision logic: which entity state changes and which persistent
//! notifications deserve a desktop notification, how the watched entity list
//! is cleaned, and the duplicate filter. The Tauri layer only displays the
//! result (system notification + tray entry).

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Maximum number of watched entities kept in the settings.
pub const MAX_ENTITIES: usize = 20;
/// Minimum delay between two notifications for the same entity.
pub const STATE_COOLDOWN: Duration = Duration::from_secs(5);

/// A notification ready to be shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopNotification {
    /// Stable key used for throttling and deduplication.
    pub key: String,
    pub title: String,
    pub body: String,
    pub entity_id: Option<String>,
}

/// True for a Home Assistant entity id such as `binary_sensor.front_door`.
pub fn is_valid_entity_id(raw: &str) -> bool {
    let Some((domain, object)) = raw.split_once('.') else {
        return false;
    };
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    valid(domain) && valid(object)
}

/// Split user input on commas, semicolons and whitespace, keep valid entity
/// ids, lowercase them, drop duplicates and limit the list to `MAX_ENTITIES`.
pub fn parse_entity_list(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut entities = Vec::new();
    for part in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let entity = part.trim().to_ascii_lowercase();
        if entity.is_empty() || !is_valid_entity_id(&entity) {
            continue;
        }
        if seen.insert(entity.clone()) {
            entities.push(entity);
            if entities.len() >= MAX_ENTITIES {
                break;
            }
        }
    }
    entities
}

/// Canonical text stored in the settings for a list of entity ids.
pub fn format_entity_list(entities: &[String]) -> String {
    entities.join(", ")
}

/// A persistent notification as returned by `persistent_notification/get`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersistentNote {
    pub id: String,
    pub title: String,
    pub message: String,
    pub created_at: String,
}

impl PersistentNote {
    /// Identity of one notification; a new notification with the same id gets
    /// a new `created_at`.
    pub fn key(&self) -> String {
        format!("{}|{}", self.id, self.created_at)
    }
}

/// Read the answer of `persistent_notification/get`.
pub fn parse_persistent_notifications(result: &Value) -> Vec<PersistentNote> {
    let Some(items) = result.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = item
                .get("notification_id")
                .and_then(Value::as_str)?
                .trim()
                .to_string();
            if id.is_empty() {
                return None;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let message = item
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let created_at = item
                .get("created_at")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some(PersistentNote {
                title: if title.is_empty() {
                    "Home Assistant".to_string()
                } else {
                    title
                },
                message,
                id,
                created_at,
            })
        })
        .collect()
}

/// Remember which persistent notifications were already seen. The first
/// update after start (or reset) only records the current list, so pending
/// notifications are not replayed as new ones.
#[derive(Default)]
pub struct SeenNotifications {
    keys: HashSet<String>,
    seeded: bool,
}

impl SeenNotifications {
    pub fn update(&mut self, current: &[PersistentNote]) -> Vec<PersistentNote> {
        let fresh = if self.seeded {
            current
                .iter()
                .filter(|note| !self.keys.contains(&note.key()))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        self.seeded = true;
        self.keys = current.iter().map(PersistentNote::key).collect();
        fresh
    }

    pub fn reset(&mut self) {
        self.keys.clear();
        self.seeded = false;
    }
}

/// Notification for a new persistent notification.
pub fn persistent_notification(note: &PersistentNote) -> DesktopNotification {
    DesktopNotification {
        key: format!("persistent:{}", note.key()),
        title: note.title.clone(),
        body: note.message.clone(),
        entity_id: None,
    }
}

/// Notification for a `state_changed` event, when the entity is watched and
/// its state really changed.
pub fn state_change_notification(
    event_data: &Value,
    watched: &[String],
) -> Option<DesktopNotification> {
    let entity_id = event_data
        .get("entity_id")
        .and_then(Value::as_str)?
        .trim()
        .to_ascii_lowercase();
    if !watched.iter().any(|entity| entity == &entity_id) {
        return None;
    }
    let old_state = event_data.get("old_state")?;
    let new_state = event_data.get("new_state")?;
    if old_state.is_null() || new_state.is_null() {
        return None;
    }
    let old = old_state.get("state").and_then(Value::as_str).unwrap_or("");
    let new = new_state.get("state").and_then(Value::as_str).unwrap_or("");
    if old == new {
        return None;
    }
    let attributes = new_state.get("attributes");
    let friendly_name = attributes
        .and_then(|a| a.get("friendly_name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let unit = attributes
        .and_then(|a| a.get("unit_of_measurement"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let body = if unit.is_empty() {
        format!("{old} → {new}")
    } else {
        format!("{old} → {new} {unit}")
    };
    Some(DesktopNotification {
        key: format!("state:{entity_id}"),
        title: friendly_name
            .map(str::to_string)
            .unwrap_or_else(|| entity_id.clone()),
        body,
        entity_id: Some(entity_id),
    })
}

/// Per-key cooldown for entity state changes, so a sensor that changes every
/// second does not flood the desktop.
#[derive(Default)]
pub struct Cooldowns {
    last: HashMap<String, Instant>,
}

impl Cooldowns {
    pub fn allow(&mut self, key: &str, now: Instant, cooldown: Duration) -> bool {
        let allowed = self
            .last
            .get(key)
            .map(|previous| now.saturating_duration_since(*previous) >= cooldown)
            .unwrap_or(true);
        if allowed {
            self.last.insert(key.to_string(), now);
        }
        allowed
    }

    pub fn clear(&mut self) {
        self.last.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_entity_ids() {
        assert!(is_valid_entity_id("binary_sensor.front_door"));
        assert!(is_valid_entity_id("alarm_control_panel.home"));
        assert!(is_valid_entity_id("sensor.temperature_1"));
        assert!(!is_valid_entity_id("binary_sensor"));
        assert!(!is_valid_entity_id("binary_sensor.door.2"));
        assert!(!is_valid_entity_id("binary_sensor.front-door"));
        assert!(!is_valid_entity_id("Binary_Sensor.Door"));
        assert!(!is_valid_entity_id(".door"));
        assert!(!is_valid_entity_id(""));
    }

    #[test]
    fn cleans_a_typed_entity_list() {
        let list = parse_entity_list(
            " Binary_Sensor.Front_Door,\n alarm_control_panel.home; binary_sensor.front_door  not-an-entity light.kitchen ",
        );
        assert_eq!(
            list,
            vec![
                "binary_sensor.front_door",
                "alarm_control_panel.home",
                "light.kitchen"
            ]
        );
        assert_eq!(
            format_entity_list(&list),
            "binary_sensor.front_door, alarm_control_panel.home, light.kitchen"
        );
        assert!(parse_entity_list("").is_empty());
        assert!(parse_entity_list(",,;").is_empty());
    }

    #[test]
    fn caps_the_entity_list() {
        let raw = (0..30)
            .map(|i| format!("light.lamp_{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let list = parse_entity_list(&raw);
        assert_eq!(list.len(), MAX_ENTITIES);
        assert_eq!(list[0], "light.lamp_0");
    }

    #[test]
    fn builds_a_notification_for_a_watched_state_change() {
        let event = json!({
            "entity_id": "binary_sensor.front_door",
            "old_state": { "state": "off", "attributes": { "friendly_name": "Front door" } },
            "new_state": { "state": "on", "attributes": { "friendly_name": "Front door" } }
        });
        let watched = parse_entity_list("binary_sensor.front_door");
        let note = state_change_notification(&event, &watched).unwrap();
        assert_eq!(note.title, "Front door");
        assert_eq!(note.body, "off → on");
        assert_eq!(note.entity_id.as_deref(), Some("binary_sensor.front_door"));
        assert_eq!(note.key, "state:binary_sensor.front_door");

        let temperature = json!({
            "entity_id": "sensor.living_room_temperature",
            "old_state": { "state": "21" },
            "new_state": {
                "state": "22",
                "attributes": { "unit_of_measurement": "°C" }
            }
        });
        let note = state_change_notification(&temperature, &["sensor.living_room_temperature".to_string()]).unwrap();
        assert_eq!(note.title, "sensor.living_room_temperature");
        assert_eq!(note.body, "21 → 22 °C");
    }

    #[test]
    fn ignores_uninteresting_state_changes() {
        let watched = parse_entity_list("binary_sensor.front_door");
        // Entity not watched.
        let other = json!({
            "entity_id": "light.kitchen",
            "old_state": { "state": "off" },
            "new_state": { "state": "on" }
        });
        assert!(state_change_notification(&other, &watched).is_none());
        // New entity: no old state.
        let added = json!({
            "entity_id": "binary_sensor.front_door",
            "old_state": null,
            "new_state": { "state": "on" }
        });
        assert!(state_change_notification(&added, &watched).is_none());
        // Removed entity.
        let removed = json!({
            "entity_id": "binary_sensor.front_door",
            "old_state": { "state": "on" },
            "new_state": null
        });
        assert!(state_change_notification(&removed, &watched).is_none());
        // Attribute change only: same state.
        let same = json!({
            "entity_id": "binary_sensor.front_door",
            "old_state": { "state": "on", "attributes": { "x": 1 } },
            "new_state": { "state": "on", "attributes": { "x": 2 } }
        });
        assert!(state_change_notification(&same, &watched).is_none());
        // Nothing watched.
        assert!(state_change_notification(
            &json!({
                "entity_id": "binary_sensor.front_door",
                "old_state": { "state": "off" },
                "new_state": { "state": "on" }
            }),
            &[]
        )
        .is_none());
    }

    #[test]
    fn reads_persistent_notifications_and_dedupes_them() {
        let result = json!([
            { "notification_id": "door_open", "title": "Front door", "message": "The front door is open", "created_at": "2026-12-31T10:00:00+00:00" },
            { "notification_id": "empty_title", "message": "No title", "created_at": "2026-12-31T10:01:00+00:00" },
            { "title": "Missing id" }
        ]);
        let notes = parse_persistent_notifications(&result);
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].id, "door_open");
        assert_eq!(notes[0].title, "Front door");
        assert_eq!(notes[1].title, "Home Assistant");

        let mut seen = SeenNotifications::default();
        // First call seeds: existing notifications are not new.
        assert!(seen.update(&notes).is_empty());
        // Same list again: nothing new.
        assert!(seen.update(&notes).is_empty());
        // A new notification appears.
        let mut next = notes.clone();
        next.push(PersistentNote {
            id: "alarm".into(),
            title: "Alarm".into(),
            message: "Triggered".into(),
            created_at: "2026-12-31T10:05:00+00:00".into(),
        });
        let fresh = seen.update(&next);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].id, "alarm");
        assert_eq!(
            persistent_notification(&fresh[0]).body,
            "Triggered"
        );
        // Dismissed notifications are forgotten, a new one with the same id
        // and a new created_at is new again.
        let recreated = vec![PersistentNote {
            id: "door_open".into(),
            title: "Front door".into(),
            message: "Still open".into(),
            created_at: "2026-12-31T10:06:00+00:00".into(),
        }];
        let fresh = seen.update(&recreated);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].message, "Still open");

        // After a reset the next call seeds again.
        seen.reset();
        assert!(seen.update(&recreated).is_empty());

        assert!(parse_persistent_notifications(&json!(null)).is_empty());
    }

    #[test]
    fn throttles_notifications_per_key() {
        let mut cooldowns = Cooldowns::default();
        let start = Instant::now();
        assert!(cooldowns.allow("state:sensor.a", start, STATE_COOLDOWN));
        assert!(!cooldowns.allow("state:sensor.a", start + Duration::from_secs(2), STATE_COOLDOWN));
        // Another key is independent.
        assert!(cooldowns.allow("state:sensor.b", start + Duration::from_secs(2), STATE_COOLDOWN));
        // After the cooldown the key is allowed again.
        assert!(cooldowns.allow("state:sensor.a", start + Duration::from_secs(5), STATE_COOLDOWN));
        cooldowns.clear();
        assert!(cooldowns.allow("state:sensor.a", start + Duration::from_secs(5), STATE_COOLDOWN));
    }
}
