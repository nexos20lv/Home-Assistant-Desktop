//! Home Assistant WebSocket session (authentication handshake only).
//!
//! The socket gives real-time connection status. It does not subscribe to
//! events; the REST API is used for everything else.

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const PING_INTERVAL: Duration = Duration::from_secs(25);
const IDLE_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WsEvent {
    Connected,
    Authenticated,
    AuthInvalid,
    Disconnected(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WsSessionEnd {
    AuthInvalid,
    Closed,
    Error(String),
}

/// Run one WebSocket session until it closes, fails, or the token is rejected.
///
/// Calls `on_event` for each lifecycle step. The caller is responsible for
/// reconnecting with a delay.
pub async fn ws_session<F: FnMut(WsEvent)>(ws_url: &str, token: &str, mut on_event: F) -> WsSessionEnd {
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
                                let auth = serde_json::json!({ "type": "auth", "access_token": token });
                                if sink.send(Message::Text(auth.to_string().into())).await.is_err() {
                                    on_event(WsEvent::Disconnected("socket closed".to_string()));
                                    return WsSessionEnd::Closed;
                                }
                            }
                            Some("auth_ok") if !authenticated => {
                                authenticated = true;
                                on_event(WsEvent::Authenticated);
                            }
                            Some("auth_invalid") if !authenticated => {
                                on_event(WsEvent::AuthInvalid);
                                let _ = sink.close().await;
                                return WsSessionEnd::AuthInvalid;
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
        let end = ws_session(&url, "good-token", |event| events.push(event)).await;
        assert_eq!(events, vec![WsEvent::Connected, WsEvent::Authenticated, WsEvent::Disconnected("socket closed".into())]);
        assert_eq!(end, WsSessionEnd::Closed);
    }

    #[tokio::test]
    async fn reports_an_invalid_token() {
        let url = mock_ha("good-token", true).await;
        let mut events = Vec::new();
        let end = ws_session(&url, "wrong-token", |event| events.push(event)).await;
        assert_eq!(events, vec![WsEvent::Connected, WsEvent::AuthInvalid]);
        assert_eq!(end, WsSessionEnd::AuthInvalid);
    }

    #[tokio::test]
    async fn reports_an_unreachable_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let mut events = Vec::new();
        let end = ws_session(&format!("ws://{addr}/api/websocket"), "token", |e| events.push(e)).await;
        assert!(matches!(end, WsSessionEnd::Error(_)));
        assert!(matches!(events.as_slice(), [WsEvent::Disconnected(_)]));
    }
}
