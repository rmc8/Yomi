use std::path::PathBuf;

use keyring::Entry;

use crate::auth::StoredSession;
use crate::error::AppError;

const SERVICE_NAME: &str = "app.yomi.desktop";

fn fallback_session_path(fallback_dir: &std::path::Path, did: &str) -> PathBuf {
    let safe_did = did.replace(':', "_");
    fallback_dir.join(format!("{safe_did}.json"))
}

/// Persists a session payload into the OS keychain keyed by DID, falling back to a
/// user-only local file when keychain interaction is disallowed (e.g., unsigned dev builds).
///
/// # Errors
///
/// Returns [`AppError::Io`] if both keychain and fallback file writes fail.
pub fn save_session(
    session: &StoredSession,
    fallback_dir: &std::path::Path,
) -> Result<(), AppError> {
    let json = serde_json::to_string(session)
        .map_err(|err| AppError::Io(format!("session serialize error: {err}")))?;

    if let Ok(entry) = Entry::new(SERVICE_NAME, &session.did) {
        if entry.set_password(&json).is_ok() {
            return Ok(());
        }
    }

    std::fs::create_dir_all(fallback_dir)
        .map_err(|err| AppError::Io(format!("session dir error: {err}")))?;
    let path = fallback_session_path(fallback_dir, &session.did);
    std::fs::write(&path, json)
        .map_err(|err| AppError::Io(format!("session fallback write error: {err}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Loads a stored session from the OS keychain or fallback file for the given DID.
///
/// # Errors
///
/// Returns [`AppError::Io`] if the entry cannot be read or deserialized.
pub fn load_session(
    did: &str,
    fallback_dir: &std::path::Path,
) -> Result<Option<StoredSession>, AppError> {
    if let Ok(entry) = Entry::new(SERVICE_NAME, did) {
        if let Ok(json) = entry.get_password() {
            let session: StoredSession = serde_json::from_str(&json)
                .map_err(|err| AppError::Io(format!("session deserialize error: {err}")))?;
            return Ok(Some(session));
        }
    }

    let path = fallback_session_path(fallback_dir, did);
    if !path.exists() {
        return Ok(None);
    }
    let json = std::fs::read_to_string(&path)
        .map_err(|err| AppError::Io(format!("session fallback read error: {err}")))?;
    let session: StoredSession = serde_json::from_str(&json)
        .map_err(|err| AppError::Io(format!("session deserialize error: {err}")))?;
    Ok(Some(session))
}

/// Deletes a stored session from the OS keychain and fallback file if present.
///
/// # Errors
///
/// Returns [`AppError::Io`] if deletion fails unexpectedly.
pub fn delete_session(did: &str, fallback_dir: &std::path::Path) -> Result<(), AppError> {
    if let Ok(entry) = Entry::new(SERVICE_NAME, did) {
        let _ = entry.delete_credential();
    }
    let path = fallback_session_path(fallback_dir, did);
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|err| AppError::Io(format!("session fallback delete error: {err}")))?;
    }
    Ok(())
}
