//! Minimal Home Assistant REST client.

pub use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

use crate::urls::{is_valid_http_url, normalize_url};

pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(7);
const API_TIMEOUT: Duration = Duration::from_secs(10);

/// Result of a reachability test against `GET /api/`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionResult {
    /// An HTTP answer was received with a status below 500.
    pub ok: bool,
    /// The instance answered 401 or 403.
    pub auth_required: bool,
    pub code: Option<u16>,
    /// Stable error key: timeout, tls, dns, refused, invalidUrl, network.
    pub error: Option<String>,
}

impl ConnectionResult {
    fn failure(error: &str) -> Self {
        Self {
            ok: false,
            auth_required: false,
            code: None,
            error: Some(error.to_string()),
        }
    }
}

/// Error returned when calling the Home Assistant API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    Unauthorized,
    Http(u16),
    Network(String),
}

impl ApiError {
    /// 401/403 will not fix itself; everything else is worth retrying.
    pub fn is_retryable(&self) -> bool {
        !matches!(self, ApiError::Unauthorized)
    }

    pub fn describe(&self) -> String {
        match self {
            ApiError::Unauthorized => "unauthorized (check the access token)".to_string(),
            ApiError::Http(code) => format!("HTTP {code}"),
            ApiError::Network(reason) => reason.clone(),
        }
    }
}

pub fn build_client() -> Client {
    Client::builder()
        .user_agent(crate::user_agent())
        .pool_max_idle_per_host(4)
        .build()
        .expect("failed to build the HTTP client")
}

fn classify(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return "timeout".to_string();
    }
    let mut text = error.to_string().to_lowercase();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text.push(' ');
        text.push_str(&cause.to_string().to_lowercase());
        source = cause.source();
    }
    if ["certificate", "tls", "ssl", "handshake"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        "tls".to_string()
    } else if ["dns", "lookup", "name or service", "resolve", "no such host"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        "dns".to_string()
    } else if error.is_connect() {
        "refused".to_string()
    } else {
        "network".to_string()
    }
}

/// Check that a Home Assistant instance answers on `/api/`.
pub async fn check_connection(client: &Client, base_url: &str, token: &str) -> ConnectionResult {
    check_connection_with_timeout(client, base_url, token, CONNECTION_TIMEOUT).await
}

pub async fn check_connection_with_timeout(
    client: &Client,
    base_url: &str,
    token: &str,
    timeout: Duration,
) -> ConnectionResult {
    let base = normalize_url(base_url);
    if !is_valid_http_url(&base) {
        return ConnectionResult::failure("invalidUrl");
    }
    let url = format!("{base}/api/");
    let mut request = client.get(&url).timeout(timeout);
    if !token.is_empty() {
        request = request.bearer_auth(token);
    }
    match request.send().await {
        Ok(response) => {
            let code = response.status().as_u16();
            let auth_required = code == 401 || code == 403;
            // Read the body so the connection can be reused.
            let _ = response.bytes().await;
            ConnectionResult {
                ok: (200..500).contains(&code),
                auth_required,
                code: Some(code),
                error: None,
            }
        }
        Err(error) => ConnectionResult::failure(&classify(&error)),
    }
}

async fn post_json(
    client: &Client,
    url: &str,
    token: &str,
    payload: &Value,
) -> Result<(), ApiError> {
    if token.is_empty() {
        return Err(ApiError::Unauthorized);
    }
    match client
        .post(url)
        .bearer_auth(token)
        .json(payload)
        .timeout(API_TIMEOUT)
        .send()
        .await
    {
        Ok(response) => {
            let code = response.status().as_u16();
            let _ = response.bytes().await;
            if (200..300).contains(&code) {
                Ok(())
            } else if code == 401 || code == 403 {
                Err(ApiError::Unauthorized)
            } else {
                Err(ApiError::Http(code))
            }
        }
        Err(error) => Err(ApiError::Network(classify(&error))),
    }
}

/// Create or update an entity state through `POST /api/states/<entity_id>`.
pub async fn post_state(
    client: &Client,
    base_url: &str,
    token: &str,
    entity_id: &str,
    payload: &Value,
) -> Result<(), ApiError> {
    let base = normalize_url(base_url);
    if !is_valid_http_url(&base) {
        return Err(ApiError::Network("invalid instance URL".to_string()));
    }
    let url = format!("{base}/api/states/{entity_id}");
    post_json(client, &url, token, payload).await
}

/// Call a service such as `media_player` / `media_play_pause`.
pub async fn call_service(
    client: &Client,
    base_url: &str,
    token: &str,
    domain: &str,
    service: &str,
    payload: &Value,
) -> Result<(), ApiError> {
    let base = normalize_url(base_url);
    if !is_valid_http_url(&base) {
        return Err(ApiError::Network("invalid instance URL".to_string()));
    }
    let url = format!("{base}/api/services/{domain}/{service}");
    post_json(client, &url, token, payload).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn one_shot_server(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn check_connection_accepts_auth_challenge() {
        let base = one_shot_server("401 Unauthorized", "{\"message\":\"Unauthorized\"}").await;
        let result = check_connection(&build_client(), &base, "bad-token").await;
        assert!(result.ok);
        assert!(result.auth_required);
        assert_eq!(result.code, Some(401));
        assert_eq!(result.error, None);
    }

    #[tokio::test]
    async fn check_connection_reports_invalid_url() {
        let result = check_connection(&build_client(), "not a url", "").await;
        assert!(!result.ok);
        assert_eq!(result.error.as_deref(), Some("invalidUrl"));
    }

    #[tokio::test]
    async fn check_connection_reports_refused() {
        // Bind then drop the listener to get a free but closed port.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let result =
            check_connection_with_timeout(&build_client(), &format!("http://{addr}"), "", Duration::from_secs(2))
                .await;
        assert!(!result.ok);
        assert_eq!(result.error.as_deref(), Some("refused"));
    }

    #[tokio::test]
    async fn post_state_requires_a_token() {
        let result = post_state(&build_client(), "http://127.0.0.1:1", "", "sensor.x", &serde_json::json!({})).await;
        assert_eq!(result, Err(ApiError::Unauthorized));
    }

    #[tokio::test]
    async fn post_state_sends_the_payload() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut data = Vec::new();
            let mut buf = [0u8; 2048];
            loop {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if text.contains("\"state\":42") {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&data).to_string();
            assert!(text.starts_with("POST /api/states/sensor.test_desktop_cpu_usage "));
            assert!(text.contains("authorization: Bearer good-token") || text.contains("Authorization: Bearer good-token"));
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                .await
                .unwrap();
        });
        let client = build_client();
        let result = post_state(
            &client,
            &format!("http://{addr}"),
            "good-token",
            "sensor.test_desktop_cpu_usage",
            &serde_json::json!({"state": 42, "attributes": {"unit_of_measurement": "%"}}),
        )
        .await;
        handle.await.unwrap();
        assert_eq!(result, Ok(()));
    }

    #[tokio::test]
    async fn post_state_maps_unauthorized() {
        let base = one_shot_server("401 Unauthorized", "{}").await;
        let result = post_state(&build_client(), &base, "bad", "sensor.x", &serde_json::json!({})).await;
        assert_eq!(result, Err(ApiError::Unauthorized));
        assert!(!ApiError::Unauthorized.is_retryable());
        assert!(ApiError::Http(500).is_retryable());
        assert!(ApiError::Network("timeout".into()).is_retryable());
    }
}
