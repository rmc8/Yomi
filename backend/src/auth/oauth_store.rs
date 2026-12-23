use std::path::{Path, PathBuf};

use atrium_api::types::string::Did;
use atrium_common::store::Store;
use atrium_oauth::store::session::{Session, SessionStore};
use keyring::Entry;

const KEYCHAIN_SERVICE: &str = "app.yomi.desktop";

/// Persists OAuth sessions in the OS keychain, falling back to a user-only file when
/// keychain access is unavailable.
#[derive(Clone)]
pub struct KeychainOAuthStore {
    fallback_dir: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum OAuthStoreError {
    /// Filesystem failure while reading or writing the fallback file.
    #[error("session store io error: {0}")]
    Io(String),
    /// JSON serialization failure.
    #[error("session store serialize error: {0}")]
    Serde(String),
}

fn safe_did(did: &str) -> String {
    did.replace(':', "_")
}

fn fallback_path(fallback_dir: &Path, did: &str) -> PathBuf {
    fallback_dir.join(format!("oauth-{}.json", safe_did(did)))
}

fn keychain_entry(did: &str) -> Option<Entry> {
    Entry::new(KEYCHAIN_SERVICE, &format!("oauth:{did}")).ok()
}

/// Deletes a persisted OAuth session from the keychain and fallback directory.
pub fn delete_oauth_session(did: &str, fallback_dir: &Path) {
    if let Some(entry) = keychain_entry(did) {
        let _ = entry.delete_credential();
    }
    let path = fallback_path(fallback_dir, did);
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
}

impl KeychainOAuthStore {
    /// Creates a store rooted at the given fallback directory.
    pub fn new(fallback_dir: impl Into<PathBuf>) -> Self {
        Self {
            fallback_dir: fallback_dir.into(),
        }
    }
}

impl Store<Did, Session> for KeychainOAuthStore {
    type Error = OAuthStoreError;

    async fn get(&self, key: &Did) -> Result<Option<Session>, Self::Error> {
        let did = key.as_str();
        if let Some(entry) = keychain_entry(did) {
            if let Ok(json) = entry.get_password() {
                let session = serde_json::from_str(&json)
                    .map_err(|err| OAuthStoreError::Serde(err.to_string()))?;
                return Ok(Some(session));
            }
        }
        let path = fallback_path(&self.fallback_dir, did);
        if !path.exists() {
            return Ok(None);
        }
        let json = std::fs::read_to_string(&path)
            .map_err(|err| OAuthStoreError::Io(err.to_string()))?;
        let session =
            serde_json::from_str(&json).map_err(|err| OAuthStoreError::Serde(err.to_string()))?;
        Ok(Some(session))
    }

    async fn set(&self, key: Did, value: Session) -> Result<(), Self::Error> {
        let did = key.as_str();
        let json = serde_json::to_string(&value)
            .map_err(|err| OAuthStoreError::Serde(err.to_string()))?;
        if let Some(entry) = keychain_entry(did) {
            if entry.set_password(&json).is_ok() {
                return Ok(());
            }
        }
        std::fs::create_dir_all(&self.fallback_dir)
            .map_err(|err| OAuthStoreError::Io(err.to_string()))?;
        let path = fallback_path(&self.fallback_dir, did);
        std::fs::write(&path, json).map_err(|err| OAuthStoreError::Io(err.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    async fn del(&self, key: &Did) -> Result<(), Self::Error> {
        delete_oauth_session(key.as_str(), &self.fallback_dir);
        Ok(())
    }

    async fn clear(&self) -> Result<(), Self::Error> {
        if let Ok(entries) = std::fs::read_dir(&self.fallback_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("oauth-") && name.ends_with(".json") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        Ok(())
    }
}

impl SessionStore for KeychainOAuthStore {}
