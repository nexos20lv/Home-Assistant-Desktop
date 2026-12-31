# Smart Connect

Smart Connect keeps the dashboard on the best address for Home Assistant. At home it uses the **local URL**; when the local URL stops answering it falls back to the **remote URL**; when nothing answers it shows **Offline**.

## How a check works

A check runs:

- when the app starts (after setup, or right after saving new URLs or a token);
- every **5 minutes** (300 s) in the background;
- when you press **Check now** in **Preferences → Connection** or **Check connection now** in the tray menu;
- immediately after you save a setting that affects the connection (URLs, *Prefer remote*, *Smart Connect*, token, server).

Each check sends `GET <url>/api/` to the candidate addresses. An address counts as **reachable** when the server answers with any HTTP status from 200 to 499. A `401` or `403` answer still means the server is reachable: Home Assistant is up but asks for authentication, which is reported separately as *API not authenticated*. Timeouts, DNS errors, refused connections and TLS certificate errors make the address unreachable.

## Decision rules

Let *smart* be the **Smart Connect** switch and *force remote* the **Prefer the remote address** switch of the active server.

| Situation | Result |
| --- | --- |
| *Prefer the remote address* is on and a remote URL is set | **Remote** (the local URL is not even tested) |
| *Smart Connect* is off | **Local** if a local URL is set, otherwise **Remote** if a remote URL is set, otherwise **Offline** |
| *Smart Connect* is on, local URL answers | **Local** (local is always preferred) |
| *Smart Connect* is on, local URL does not answer, remote URL answers | **Remote** |
| *Smart Connect* is on, no address answers | **Offline** |

When only one URL is configured, Smart Connect simply reports whether that URL answers: **Local** (or **Remote**) when it does, **Offline** when it does not.

## Anti-flapping cooldown

Network changes can make the local address appear and disappear for a few seconds. To avoid reloading the dashboard in a loop:

- the **first** decision after start-up or after a settings change is applied immediately;
- after any switch, further switches between **Local** and **Remote** are blocked for **120 seconds**; the app keeps the current target until the cooldown ends;
- transitions to or from **Offline** are always applied immediately, because there is nothing to reload when nothing answers;
- saving a connection setting or switching server resets the state machine, so the next decision is immediate again.

## What happens on a switch

When the effective target changes (or when the active server changes), the dashboard window navigates to the startup page of the new address: `<address>` plus your **Startup page** (for example `/lovelace/home`; empty means the root). A small page is not restored across the switch: you land on the startup page.

The status is shown in several places:

| Place | What it shows |
| --- | --- |
| Dashboard window title | `Home Assistant Desktop — <server> · Local` (or `Remote`, `Offline`) |
| Tray tooltip | `Home Assistant Desktop — <status>` |
| Preferences → Connection card | Target badge, API badge, active address, last check time, number of queued reports |
| Preferences → sidebar | Coloured dot and `<server> · <status>` |

The target badge uses green for **Local**, amber for **Remote** and red for **Offline**.

## WebSocket status

When an access token is saved, the app keeps a WebSocket session open to `<active address>/api/websocket` (retrying after 8 s on failure):

- a successful `auth_ok` marks the API as authenticated — the Connection card shows **API connected**;
- an invalid token marks it **API not authenticated** and writes a warning to the log once a minute at most;
- a lost connection clears the authenticated flag; if the target was **Offline**, an authenticated WebSocket triggers a new Smart Connect check right away.

The **API** badge is independent from the target badge. With no token saved, the card shows **No token** and only HTTP checks run. Since a `401` answer counts as reachable, a server with an expired token still shows **Local** or **Remote**, together with **API not authenticated** — the dashboard page itself will ask you to log in again.

## Queued reports while offline

When a sensor report cannot be delivered because of a network error, it is queued in memory instead of being lost. The queue holds up to **1000** reports (the oldest is dropped first), keeps the latest state per entity, and retries with exponential backoff starting at 5 seconds and capped at 5 minutes. The queue is flushed every 10 seconds, using the active address of the moment. Reports that Home Assistant rejects with `401`/`403` are dropped rather than retried (a wrong token will not fix itself). The queue is not written to disk and is lost when the app quits.

The number of waiting reports appears on the Connection card (*N queued events*) and is included in the information returned to the Preferences window.

## Typical setups

**Home and away with Nabu Casa**

- Local URL: `http://homeassistant.local:8123`
- Remote URL: `https://your-home.ui.nabu.casa`
- Smart Connect: on, Prefer the remote address: off.

At home the dashboard uses the local address (fast, works without internet). Away, the local check fails and the app switches to the remote address.

**VPN or WireGuard that stays connected**

- Keep Smart Connect on and set the local URL to the address reachable through the VPN if it stays up everywhere; otherwise set **Prefer the remote address** to always use the remote URL.

**Local only**

- Only the local URL is set. Smart Connect is harmless: when the server is unreachable the status shows **Offline** and recovers as soon as it answers again.

**Remote only**

- Only the remote URL is set. **Local** never appears; the target is **Remote** when the address answers.

## Limitations

- Reachability is an HTTP check on `/api/`; it does not use ping or mDNS. If your router does not resolve `homeassistant.local`, use the IP address instead.
- A captive portal that answers any HTTP request counts as reachable.
- The check interval (5 minutes), the cooldown (120 s) and the 200–499 status rule are fixed; they are not configurable.
