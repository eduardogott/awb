//! Bot passwords kept in the operating system's secure storage: Windows
//! Credential Manager, the macOS Keychain, or the Secret Service (GNOME
//! Keyring / KWallet) on Linux. One entry per wiki, keyed by its API URL.
//!
//! These calls block; run them off the UI thread.

use crate::{Error, Result};
use keyring::Entry;
use serde::{Deserialize, Serialize};

const SERVICE: &str = "awb-rs";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedLogin {
    pub username: String,
    pub password: String,
}

fn entry(api_url: &str) -> Result<Entry> {
    Entry::new(SERVICE, api_url).map_err(storage_error)
}

fn storage_error(e: keyring::Error) -> Error {
    Error::SecureStorage(e.to_string())
}

/// Store (or replace) the login for `api_url`.
pub fn save(api_url: &str, username: &str, password: &str) -> Result<()> {
    let secret = serde_json::to_string(&SavedLogin { username: username.to_owned(), password: password.to_owned() })?;
    entry(api_url)?.set_password(&secret).map_err(storage_error)
}

/// The saved login for `api_url`, if any.
pub fn load(api_url: &str) -> Result<Option<SavedLogin>> {
    match entry(api_url)?.get_password() {
        Ok(secret) => Ok(Some(serde_json::from_str(&secret)?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(storage_error(e)),
    }
}

/// Remove the saved login for `api_url` (no error if there is none).
pub fn forget(api_url: &str) -> Result<()> {
    match entry(api_url)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(storage_error(e)),
    }
}
