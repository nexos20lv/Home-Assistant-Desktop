//! URL helpers shared by the app, the setup wizard and tests.

use url::Url;

/// Add a default scheme and remove trailing slashes.
///
/// `192.168.1.5:8123/` becomes `http://192.168.1.5:8123`.
pub fn normalize_url(raw: &str) -> String {
    let value = raw.trim();
    if value.is_empty() {
        return String::new();
    }
    let lower = value.to_ascii_lowercase();
    let with_scheme = if lower.starts_with("http://") || lower.starts_with("https://") {
        value.to_string()
    } else {
        format!("http://{value}")
    };
    let trimmed = with_scheme.trim_end_matches('/');
    if trimmed.is_empty() {
        with_scheme
    } else {
        trimmed.to_string()
    }
}

/// True when the string is a usable http(s) URL with a host.
pub fn is_valid_http_url(raw: &str) -> bool {
    match Url::parse(raw.trim()) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        Err(_) => false,
    }
}

/// Serialized origin (`http://host:port`) for http(s) URLs.
pub fn origin_of(raw: &str) -> Option<String> {
    let url = Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url.origin().ascii_serialization())
}

/// Join a base URL and a relative startup path.
pub fn startup_url(base: &str, path: &str) -> String {
    let base = normalize_url(base);
    if base.is_empty() {
        return String::new();
    }
    let path = path.trim();
    if path.is_empty() {
        return base;
    }
    let joined = if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    };
    if is_valid_http_url(&joined) {
        joined
    } else {
        base
    }
}

/// Build the Home Assistant WebSocket URL from an http(s) base URL.
pub fn websocket_url(base: &str) -> Option<String> {
    let raw = base.trim();
    let lower = raw.to_ascii_lowercase();
    if lower.contains("://") && !lower.starts_with("http://") && !lower.starts_with("https://") {
        return None;
    }
    let normalized = normalize_url(raw);
    let mut url = Url::parse(&normalized).ok()?;
    let scheme = match url.scheme() {
        "http" => "ws",
        "https" => "wss",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    url.set_path("/api/websocket");
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

/// Turn a `ha-desktop://` deep link into a URL on the configured instance.
///
/// Both `ha-desktop:///lovelace/home` and `ha-desktop://lovelace/home` are
/// accepted. The result always shares the origin of `base`.
pub fn deep_link_target(link: &str, base: &str) -> Option<String> {
    let link = link.trim();
    let lower = link.to_ascii_lowercase();
    const PREFIX: &str = "ha-desktop://";
    if !lower.starts_with(PREFIX) {
        return None;
    }
    let rest = &link[PREFIX.len()..];
    let base_lower = base.trim().to_ascii_lowercase();
    if base_lower.contains("://") && !base_lower.starts_with("http://") && !base_lower.starts_with("https://") {
        return None;
    }
    let base_url = Url::parse(&normalize_url(base)).ok()?;
    if !matches!(base_url.scheme(), "http" | "https") || base_url.host_str().is_none() {
        return None;
    }
    let path = rest.trim_start_matches('/');
    let joined = if path.is_empty() {
        "/".to_string()
    } else {
        format!("/{path}")
    };
    let target = base_url.join(&joined).ok()?;
    if target.origin() != base_url.origin() {
        return None;
    }
    Some(target.to_string())
}

/// Protocol check before handing a URL to the system browser.
pub fn is_external_url_allowed(raw: &str) -> bool {
    match Url::parse(raw.trim()) {
        Ok(url) => matches!(url.scheme(), "http" | "https" | "mailto"),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_urls() {
        assert_eq!(normalize_url(" 192.168.1.5:8123 "), "http://192.168.1.5:8123");
        assert_eq!(normalize_url("https://x.ui.nabu.casa/"), "https://x.ui.nabu.casa");
        assert_eq!(normalize_url("HTTP://HomeAssistant.local:8123///"), "HTTP://HomeAssistant.local:8123");
        assert_eq!(normalize_url(""), "");
    }

    #[test]
    fn validates_http_urls() {
        assert!(is_valid_http_url("http://192.168.1.5:8123"));
        assert!(is_valid_http_url("https://example.com/ha"));
        assert!(!is_valid_http_url("ftp://example.com"));
        assert!(!is_valid_http_url("not a url"));
        assert!(!is_valid_http_url("http://"));
    }

    #[test]
    fn builds_startup_urls() {
        assert_eq!(
            startup_url("http://ha.local:8123/", "/lovelace/home"),
            "http://ha.local:8123/lovelace/home"
        );
        assert_eq!(startup_url("http://ha.local:8123", "energy"), "http://ha.local:8123/energy");
        assert_eq!(startup_url("http://ha.local:8123", "  "), "http://ha.local:8123");
    }

    #[test]
    fn builds_websocket_urls() {
        assert_eq!(
            websocket_url("https://abc.ui.nabu.casa/").as_deref(),
            Some("wss://abc.ui.nabu.casa/api/websocket")
        );
        assert_eq!(
            websocket_url("http://10.0.0.2:8123").as_deref(),
            Some("ws://10.0.0.2:8123/api/websocket")
        );
        assert_eq!(websocket_url("ftp://10.0.0.2"), None);
    }

    #[test]
    fn resolves_deep_links_on_the_same_origin() {
        let base = "http://homeassistant.local:8123";
        assert_eq!(
            deep_link_target("ha-desktop:///lovelace/home", base).as_deref(),
            Some("http://homeassistant.local:8123/lovelace/home")
        );
        assert_eq!(
            deep_link_target("ha-desktop://lovelace/security?tab=1", base).as_deref(),
            Some("http://homeassistant.local:8123/lovelace/security?tab=1")
        );
        assert_eq!(
            deep_link_target("ha-desktop://", base).as_deref(),
            Some("http://homeassistant.local:8123/")
        );
        // Extra slashes stay a path on the configured instance, never a new host.
        assert_eq!(
            deep_link_target("ha-desktop:////evil.example/x", base).as_deref(),
            Some("http://homeassistant.local:8123/evil.example/x")
        );
        assert_eq!(deep_link_target("https://evil.example", base), None);
        assert_eq!(deep_link_target("ha-desktop:///x", "ftp://host"), None);
    }

    #[test]
    fn extracts_origins() {
        assert_eq!(origin_of("http://ha.local:8123/lovelace").as_deref(), Some("http://ha.local:8123"));
        assert_eq!(origin_of("https://abc.ui.nabu.casa").as_deref(), Some("https://abc.ui.nabu.casa"));
        assert_eq!(origin_of("file:///etc/passwd"), None);
    }
}
