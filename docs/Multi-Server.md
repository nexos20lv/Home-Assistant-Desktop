# Multi-Server

Home Assistant Desktop can keep several Home Assistant servers — a home instance, a family member's house, an office instance, a test instance — as **server profiles** and switch between them without retyping URLs or tokens.

## Profiles

Every profile stores:

| Field | Key | Description |
| --- | --- | --- |
| Name | `name` | Label shown in Preferences and in the tray menu |
| Local URL | `localUrl` | Address used first on your local network |
| Remote URL | `remoteUrl` | Address used away from home |
| Prefer remote | `useRemote` | Always use the remote address for this server |
| Smart Connect | `smartConnect` | Automatic local/remote switching for this server |

All profiles share the same **access token**, the same sensors, appearance and system settings, and the same dashboard window. Each server keeps its own Home Assistant login in the webview storage, keyed by address, so switching back does not log you out.

## Adding and editing profiles

Open **Preferences → Servers**.

- **Add a server** appends a new card named *New server*. Give it a name and at least one URL.
- The round button on the left of a card (or **Use this server** on an inactive card) makes that server the **active** one.
- **Trash** removes a profile. The last remaining profile cannot be removed.
- All edits — names, URLs, switches, additions, removals and the active choice — are saved with the single **Save changes** button. **Discard** restores the saved state.

A profile with neither a local URL nor a remote URL is removed when you save. If a name is left empty, the app uses the local host name or `Server N`. URL fields are normalised the same way as in the Connection section (`http://` added when missing, trailing slashes removed) and the two-letter server id is generated if it is missing or duplicated.

## What "active server" means

One profile is active at a time; its id is stored as `activeServerId`. The top-level fields `haUrl`, `remoteUrl`, `useRemote` and `smartConnectEnabled` always mirror the active profile:

- editing the local or remote URL in **Connection**, or the *Smart Connect* / *Prefer the remote address* switches there, changes the active profile when you save;
- activating another profile in **Servers** immediately copies its URLs and switches into the Connection fields (as pending changes, until you save);
- the Connection status card, the window title, the tray tooltip and the tray's **Servers** submenu all follow the active server.

When you save and the active server changed, the app resets Smart Connect, rebuilds the tray menu, logs `Switched to server "<name>"` and loads the startup page of the new server.

## A single-server configuration

If you only use one server, you do not have to think about profiles. On setup, and when settings are imported from version 1, the app creates one profile named **Home** with id `1` holding your URLs. A file with `haUrl`/`remoteUrl` but no `servers` array is repaired the same way on load.

## Switching from the tray

The tray menu contains a **Servers** submenu with a checkable item per profile (profiles without a name are shown with their local URL). Clicking a profile switches to it immediately, with no Preferences window needed: settings are persisted, Smart Connect is reset and the dashboard navigates to that server's startup page.

## Switching while offline

A server can be selected even when it is unreachable. The app then shows **Offline** in the window title and tray tooltip and keeps retrying the Smart Connect checks every 5 minutes and whenever the network comes back through the WebSocket; the first check after a server switch is always applied immediately.

## Tips

- Give profiles short, distinct names: the name is used in the window title (`Home Assistant Desktop — Office · Local`) and in the tray menu.
- If two profiles point to the same Home Assistant instance through different addresses, keep them as separate profiles (for example *Home — direct* and *Home — VPN*) — the tray submenu then becomes a quick way to force one route.
- Sensor entities are named after the computer, not after the server. Each server receives the same `sensor.<hostname>_desktop_*` entities, with the same `unique_id`s (derived from `installId`), so entities are updated in place rather than duplicated.
- The delivery queue retries pending sensor reports against the active server. Reports that were queued for a server you are leaving are sent to the new active server; clear the queue by letting it flush or by using a token that the server accepts.
