//! Home Assistant WebSocket session.
//!
//! The socket gives real-time connection status and, when the options are on,
//! event subscriptions used by desktop notifications: `state_changed` and
//! `persistent_notifications_updated` (followed by `persistent_notification/get`
//! to read the current list). Everything else uses the REST API.

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const PING_INTERVAL: Duration = Duration::from_secs(25);
const IDLE_TIMEOUT: Duration = Duration::from_secs(45);

/// Message ids of the commands sent by `ws_session` after authentication.
pub const ID_PERSISTENT_SUBSCRIBE: u64 = 1;
pub const ID_PERSISTENT_GET: u64 = 2;
pub const ID_STATE_CHANGED: u64 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WsEvent {
    Connected,
    Authenticated,
    AuthInvalid,
    Disconnected(String),
    /// A Home Assistant event (`type: "event"`). `event_type` is the value of
    /// `event.event_type` (for example `state_changed`).
    Event {
        event_type: Option<String>,
        data: Value,
    },
    /// A successful answer to one of the commands sent by the session.
    Result {
        id: u64,
        result: Value,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WsSessionEnd {
    AuthInvalid,
    Closed,
    Error(String),
}

/// Subscriptions opened by the session once the token is accepted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WsOptions {
    /// Subscribe to `state_changed` (id `ID_STATE_CHANGED`).
    pub state_changed: bool,
    /// Subscribe to `persistent_notifications_updated` and fetch the list with
    /// `persistent_notification/get` (ids `ID_PERSISTENT_SUBSCRIBE` and
    /// `ID_PERSISTENT_GET`); the list is fetched again after every update event.
    pub persistent_notifications: bool,
}

/// Run one WebSocket session until it closes, fails, or the token is rejected.
///
/// Calls `on_event` for each lifecycle step and for the subscribed events and
/// command results. The caller is responsible for reconnecting with a delay.
pub async fn ws_session<F: FnMut(WsEvent)>(
    ws_url: &str,
    token: &str,
    options: WsOptions,
    mut on_event: F,
) -> WsSessionEnd {
    let (ws, _) = match tokio_tungstenite::connect_async(ws_url).await {
        Ok(pair) => pair,
        Err(error) => {
            let reason = error.to_string();
            on_event(WsEvent::Disconnected(reason.clone()));
            return WsSessionEnd::Error(reason);
        }
    };
    on_event(WsEvent::Connected);
    let (mut sink, mut stream) = ws.split();
    let mut authenticated = false;
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.tick().await;

    loop {
        tokio::select! {
            _ = tokio::time::sleep(IDLE_TIMEOUT) => {
                let _ = sink.close().await;
                on_event(WsEvent::Disconnected("timeout".to_string()));
                return WsSessionEnd::Closed;
            }
            _ = ping.tick(), if authenticated => {
                if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                    on_event(WsEvent::Disconnected("socket closed".to_string()));
                    return WsSessionEnd::Closed;
                }
            }
            incoming = stream.next() => {
                let message = match incoming {
                    Some(Ok(message)) => message,
                    Some(Err(error)) => {
                        let reason = error.to_string();
                        on_event(WsEvent::Disconnected(reason.clone()));
                        return WsSessionEnd::Error(reason);
                    }
                    None => {
                        on_event(WsEvent::Disconnected("socket closed".to_string()));
                        return WsSessionEnd::Closed;
                    }
                };
                match message {
                    Message::Text(text) => {
                        let Ok(parsed) = serde_json::from_str::<Value>(&text) else { continue };
                        match parsed.get("type").and_then(Value::as_str) {
                            Some("auth_required") if !authenticated => {
                                let auth = json!({ "type": "auth", "access_token": token });
                                if sink.send(Message::Text(auth.to_string().into())).await.is_err() {
                                    on_event(WsEvent::Disconnected("socket closed".to_string()));
                                    return WsSessionEnd::Closed;
                                }
                            }
                            Some("auth_ok") if !authenticated => {
                                authenticated = true;
                                on_event(WsEvent::Authenticated);
                                let mut commands: Vec<Value> = Vec::new();
                                if options.persistent_notifications {
                                    commands.push(json!({
                                        "id": ID_PERSISTENT_SUBSCRIBE,
                                        "type": "subscribe_events",
                                        "event_type": "persistent_notifications_updated"
                                    }));
                                    commands.push(json!({
                                        "id": ID_PERSISTENT_GET,
                                        "type": "persistent_notification/get"
                                    }));
                                }
                                if options.state_changed {
                                    commands.push(json!({
                                        "id": ID_STATE_CHANGED,
                                        "type": "subscribe_events",
                                        "event_type": "state_changed"
                                    }));
                                }
                                for command in commands {
                                    if sink.send(Message::Text(command.to_string().into())).await.is_err() {
                                        on_event(WsEvent::Disconnected("socket closed".to_string()));
                                        return WsSessionEnd::Closed;
                                    }
                                }
                            }
                            Some("auth_invalid") if !authenticated => {
                                on_event(WsEvent::AuthInvalid);
                                let _ = sink.close().await;
                                return WsSessionEnd::AuthInvalid;
                            }
                            Some("event") if authenticated => {
                                if let Some(event) = parsed.get("event") {
                                    let event_type = event
                                        .get("event_type")
                                        .and_then(Value::as_str)
                                        .map(str::to_string);
                                    let data = event.get("data").cloned().unwrap_or(Value::Null);
                                    // Persistent notifications changed: fetch the new list.
                                    if event_type.as_deref() == Some("persistent_notifications_updated")
                                        && options.persistent_notifications
                                    {
                                        let command = json!({
                                            "id": ID_PERSISTENT_GET,
                                            "type": "persistent_notification/get"
                                        });
                                        if sink.send(Message::Text(command.to_string().into())).await.is_err() {
                                            on_event(WsEvent::Disconnected("socket closed".to_string()));
                                            return WsSessionEnd::Closed;
                                        }
                                    }
                                    on_event(WsEvent::Event { event_type, data });
                                }
                            }
                            Some("result") if authenticated => {
                                if parsed.get("success").and_then(Value::as_bool) == Some(true) {
                                    if let Some(id) = parsed.get("id").and_then(Value::as_u64) {
                                        let result = parsed.get("result").cloned().unwrap_or(Value::Null);
                                        on_event(WsEvent::Result { id, result });
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    Message::Ping(payload) => {
                        let _ = sink.send(Message::Pong(payload)).await;
                    }
                    Message::Close(_) => {
                        on_event(WsEvent::Disconnected("socket closed".to_string()));
                        return WsSessionEnd::Closed;
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    async fn mock_ha(valid_token: &'static str, close_after_auth: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            ws.send(Message::Text(
                r#"{"type":"auth_required","ha_version":"2026.12.0"}"#.into(),
            ))
            .await
            .unwrap();
            while let Some(Ok(Message::Text(text))) = ws.next().await {
                let value: Value = serde_json::from_str(&text).unwrap();
                if value.get("type").and_then(Value::as_str) == Some("auth") {
                    if value.get("access_token").and_then(Value::as_str) == Some(valid_token) {
                        ws.send(Message::Text(r#"{"type":"auth_ok","ha_version":"2026.12.0"}"#.into()))
                            .await
                            .unwrap();
                        if close_after_auth {
                            let _ = ws.close(None).await;
                            break;
                        }
                    } else {
                        ws.send(Message::Text(r#"{"type":"auth_invalid","message":"Invalid access token"}"#.into()))
                            .await
                            .unwrap();
                        break;
                    }
                }
            }
        });
        format!("ws://{addr}/api/websocket")
    }

    #[tokio::test]
    async fn authenticates_with_a_valid_token() {
        let url = mock_ha("good-token", true).await;
        let mut events = Vec::new();
        let end = ws_session(&url, "good-token", WsOptions::default(), |event| events.push(event)).await;
        assert_eq!(events, vec![WsEvent::Connected, WsEvent::Authenticated, WsEvent::Disconnected("socket closed".into())]);
        assert_eq!(end, WsSessionEnd::Closed);
    }

    #[tokio::test]
    async fn reports_an_invalid_token() {
        let url = mock_ha("good-token", true).await;
        let mut events = Vec::new();
        let end = ws_session(&url, "wrong-token", WsOptions::default(), |event| events.push(event)).await;
        assert_eq!(events, vec![WsEvent::Connected, WsEvent::AuthInvalid]);
        assert_eq!(end, WsSessionEnd::AuthInvalid);
    }

    #[tokio::test]
    async fn reports_an_unreachable_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let mut events = Vec::new();
        let end = ws_session(
            &format!("ws://{addr}/api/websocket"),
            "token",
            WsOptions::default(),
            |e| events.push(e),
        )
        .await;
        assert!(matches!(end, WsSessionEnd::Error(_)));
        assert!(matches!(events.as_slice(), [WsEvent::Disconnected(_)]));
    }

    #[tokio::test]
    async fn subscribes_and_forwards_events_and_results() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let received: std::sync::Arc<std::sync::Mutex<Vec<Value>>> = Default::default();
        let server_received = received.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            ws.send(Message::Text(r#"{"type":"auth_required"}"#.into())).await.unwrap();
            // auth message, answered with auth_ok.
            let Some(Ok(Message::Text(text))) = ws.next().await else { return };
            server_received.lock().unwrap().push(serde_json::from_str(&text).unwrap());
            ws.send(Message::Text(r#"{"type":"auth_ok"}"#.into())).await.unwrap();
            // Then the three commands sent by the session after authentication.
            for _ in 0..3 {
                let Some(Ok(Message::Text(text))) = ws.next().await else { break };
                server_received.lock().unwrap().push(serde_json::from_str(&text).unwrap());
            }
            // Answer the persistent list request, then send an update event.
            ws.send(Message::Text(
                json!({
                    "id": ID_PERSISTENT_GET,
                    "type": "result",
                    "success": true,
                    "result": [{ "notification_id": "a", "title": "A", "message": "m" }]
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
            ws.send(Message::Text(
                json!({
                    "type": "event",
                    "event": {
                        "event_type": "state_changed",
                        "data": { "entity_id": "light.kitchen", "old_state": { "state": "on" }, "new_state": { "state": "off" } }
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
            ws.send(Message::Text(
                json!({
                    "type": "event",
                    "event": { "event_type": "persistent_notifications_updated", "data": {} }
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
            // The session must ask for the list again after that event.
            if let Some(Ok(Message::Text(text))) = ws.next().await {
                server_received.lock().unwrap().push(serde_json::from_str(&text).unwrap());
            }
            // A failed result is ignored.
            ws.send(Message::Text(
                json!({ "id": 99, "type": "result", "success": false, "error": { "code": "x" } })
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
            let _ = ws.close(None).await;
        });
        let url = format!("ws://{addr}/api/websocket");
        let options = WsOptions {
            state_changed: true,
            persistent_notifications: true,
        };
        let mut events = Vec::new();
        let end = ws_session(&url, "token", options, |event| events.push(event)).await;
        assert_eq!(end, WsSessionEnd::Closed);

        let sent = received.lock().unwrap().clone();
        assert_eq!(sent[0]["type"], "auth");
        assert_eq!(sent[1]["type"], "subscribe_events");
        assert_eq!(sent[1]["event_type"], "persistent_notifications_updated");
        assert_eq!(sent[1]["id"], ID_PERSISTENT_SUBSCRIBE);
        assert_eq!(sent[2]["type"], "persistent_notification/get");
        assert_eq!(sent[2]["id"], ID_PERSISTENT_GET);
        assert_eq!(sent[3]["type"], "subscribe_events");
        assert_eq!(sent[3]["event_type"], "state_changed");
        assert_eq!(sent[3]["id"], ID_STATE_CHANGED);
        // The fourth message is the new list request after the update event.
        assert_eq!(sent[4]["type"], "persistent_notification/get");
        assert_eq!(sent[4]["id"], ID_PERSISTENT_GET);

        let results: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                WsEvent::Result { id, result } => Some((*id, result.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, ID_PERSISTENT_GET);
        assert_eq!(results[0].1[0]["notification_id"], "a");

        let state_events: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                WsEvent::Event { event_type, data } if event_type.as_deref() == Some("state_changed") => {
                    Some(data.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(state_events.len(), 1);
        assert_eq!(state_events[0]["entity_id"], "light.kitchen");

        assert!(events.iter().any(|event| matches!(
            event,
            WsEvent::Event { event_type, .. } if event_type.as_deref() == Some("persistent_notifications_updated")
        )));
    }
}
