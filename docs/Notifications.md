# Desktop Notifications

Home Assistant Desktop can show a system notification and add an entry to the tray menu when Home Assistant sends events. Notifications use the same WebSocket connection as the connection status (see [Sensors](Sensors#connection-status-websocket)); no extra integration or automation is needed.

---

## What triggers a notification

Two sources, each with its own switch in **Preferences → Sensors → Notifications**:

| Source | Setting | Default | Trigger |
| --- | --- | --- | --- |
| Home Assistant notifications | `notifyPersistent` | on | A new **persistent notification** appears in Home Assistant (for example an automation that calls `persistent_notification.create`, or the alert integration) |
| Entity state changes | `notifyEntities` | empty | One of the listed entities changes state |

**Desktop notifications** (`desktopNotifications`) is the master switch: when it is off, nothing is subscribed and no notification is shown.

The token is required, as for sensors: without a token the WebSocket cannot authenticate.

---

## Watched entities

Type entity ids in **Entity state changes**, separated by commas or new lines:

```
binary_sensor.front_door, alarm_control_panel.home
sensor.living_room_temperature
```

- Only valid entity ids are kept (`domain.object_id`, lowercase letters, digits and underscore). Other text is ignored.
- Duplicates are removed; at most 20 entities are kept.
- A notification appears when the state value changes (for example `off → on` or `21 → 22 °C`). Attribute-only changes, a new entity and a removed entity do not notify.
- The title is the entity's `friendly_name` when it has one, otherwise the entity id. The body is `<old state> → <new state>` with the unit when the entity has one.
- At most one notification per entity every 5 seconds, so a noisy sensor does not flood the desktop.

Changes to the list apply immediately (the WebSocket stays connected); turning notifications on or off also applies within a few seconds.

---

## Persistent notifications

The app subscribes to `persistent_notifications_updated` and reads the list with `persistent_notification/get`.

- Notifications that already exist when the app starts, connects or reconnects are **not** shown; only new ones are.
- A notification that is dismissed in Home Assistant and created again with the same id is shown again.
- The title is the notification title (or `Home Assistant` when empty) and the body is its message.

---

## Where notifications appear

- **System notification** through the operating system: the Windows notification centre, the macOS notification centre or the desktop notification daemon on Linux (`libnotify` compatible; GNOME, KDE, Xfce, …).
- **Tray menu**: while notifications exist, a **Notifications (N)** submenu lists the last 10 (newest first, `title — body`, shortened to 64 characters). Click an entry to open the dashboard window. **Clear notifications** empties the list. The list is kept in memory and is lost when the app quits.
- Turning **Do Not Disturb / Focus** on at the operating system level may hide the system toast; the tray entry is still added.

If the operating system refuses the system notification, the app logs `Could not show a desktop notification` in **Preferences → Advanced** and keeps the tray entry.

---

## Privacy

- Notifications only contain what Home Assistant sends: the notification title and message, and the entity name with its old and new state. They are not written to the log file and are not sent anywhere else.
- The access token stays in the keychain and is never shown.

---

## Requirements per system

| System | Notes |
| --- | --- |
| Windows 10 / 11 | Uses the Windows toast notifications. Do Not Disturb hides them. |
| macOS | Uses the notification centre. Allow notifications for **Home Assistant Desktop** in System Settings → Notifications if they do not appear. |
| Linux | Needs a notification daemon that implements `org.freedesktop.Notifications` (present on desktop environments with `libnotify`). |
