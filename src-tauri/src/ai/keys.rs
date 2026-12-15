//! API keys live only in the OS credential store (macOS Keychain, Windows
//! Credential Manager). They are never written to the database, settings,
//! logs or IPC replies; the UI only learns whether a key is present.

use crate::error::{AppError, AppResult};

const SERVICE: &str = "com.lcwd.studio.ai";

fn entry(provider: &str) -> AppResult<keyring::Entry> {
    if !super::is_cloud(provider) {
        return Err(AppError::Invalid("Only cloud providers use API keys".into()));
    }
    keyring::Entry::new(SERVICE, provider).map_err(|e| AppError::ToolFailed(format!("Credential store unavailable: {e}")))
}

/// Light shape check only; the provider is the authority on validity.
pub fn validate(key: &str) -> AppResult<&str> {
    let k = key.trim();
    if k.is_empty() || k.len() > 512 || k.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::Invalid("That does not look like an API key".into()));
    }
    Ok(k)
}

pub fn set(provider: &str, key: &str) -> AppResult<()> {
    let k = validate(key)?;
    entry(provider)?
        .set_password(k)
        .map_err(|e| AppError::ToolFailed(format!("Could not save the key: {e}")))
}

pub fn get(provider: &str) -> AppResult<Option<String>> {
    match entry(provider)?.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::ToolFailed(format!("Could not read the key: {e}"))),
    }
}

pub fn has(provider: &str) -> bool {
    super::is_cloud(provider) && matches!(get(provider), Ok(Some(_)))
}

pub fn delete(provider: &str) -> AppResult<()> {
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::ToolFailed(format!("Could not remove the key: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_shape_is_checked_and_local_providers_have_none() {
        assert_eq!(validate("  sk-ant-abc123  ").unwrap(), "sk-ant-abc123");
        assert!(validate("two words").is_err());
        assert!(validate("").is_err());
        assert!(set("ollama", "abc").is_err());
        assert!(!has("none"));
    }
}
