//! Long-lived access token storage.
//!
//! The token is kept in the OS keychain (Keychain on macOS, Credential Manager
//! on Windows, Secret Service on Linux). If the keychain is unavailable, the
//! token is stored in a user-only file instead, so sensors keep working on
//! minimal Linux systems.

use std::path::Path;

/// Same service and account names as the old Electron version, so existing
/// users keep their token after upgrading.
pub const SERVICE: &str = "home-assistant-desktop";
pub const ACCOUNT: &str = "ha-api-token";

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
}

/// Read the token from the keychain, then from the fallback file.
pub fn load(fallback_path: &Path) -> Option<String> {
    if let Ok(entry) = entry() {
        if let Ok(secret) = entry.get_password() {
            let trimmed = secret.trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    read_fallback(fallback_path)
}

/// Store the token. Returns `Ok(true)` when the keychain was used and
/// `Ok(false)` when the fallback file was used.
pub fn store(token: &str, fallback_path: &Path) -> Result<bool, String> {
    let token = token.trim();
    if token.is_empty() {
        return clear(fallback_path).map(|_| true);
    }
    if let Ok(entry) = entry() {
        match entry.set_password(token) {
            Ok(()) => {
                let _ = std::fs::remove_file(fallback_path);
                return Ok(true);
            }
            Err(_) => { /* fall through to the fallback file */ }
        }
    }
    write_fallback(token, fallback_path)?;
    Ok(false)
}

/// Remove the token from both the keychain and the fallback file.
pub fn clear(fallback_path: &Path) -> Result<(), String> {
    if let Ok(entry) = entry() {
        let _ = entry.delete_credential();
    }
    match std::fs::remove_file(fallback_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("cannot remove token file: {e}")),
    }
}

fn read_fallback(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let token = text.trim().to_string();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn write_fallback(token: &str, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create config folder: {e}"))?;
    }
    std::fs::write(path, token).map_err(|e| format!("cannot write token file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Masked hint such as `••••abcd` for display in Preferences.
pub fn hint(token: &str) -> Option<String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    let visible: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Some(format!("••••{visible}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("ha-core-secrets-{}", uuid::Uuid::new_v4()));
        let path = dir.join("token.dat");
        assert_eq!(read_fallback(&path), None);
        write_fallback("abc123", &path).unwrap();
        assert_eq!(read_fallback(&path).as_deref(), Some("abc123"));
        clear(&path).unwrap();
        assert_eq!(read_fallback(&path), None);
        // Clearing twice is fine.
        clear(&path).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn builds_token_hint() {
        assert_eq!(hint("abcdefgh1234").as_deref(), Some("••••1234"));
        assert_eq!(hint(""), None);
        assert_eq!(hint("ab").as_deref(), Some("••••ab"));
    }
}
