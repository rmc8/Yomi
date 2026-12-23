use keyring::Entry;

use crate::auth::StoredSession;
use crate::error::AppError;

const SERVICE_NAME: &str = "app.yomi.desktop";

/// Persists a session payload into the OS keychain keyed by DID.
///
/// # Errors
///
/// Returns [`AppError::Io`] if serialization or keychain access fails.
pub fn save_session(session: &StoredSession) -> Result<(), AppError> {
    let entry = Entry::new(SERVICE_NAME, &session.did)
        .map_err(|err| AppError::Io(format!("keychain entry error: {err}")))?;
    let json = serde_json::to_string(session)
        .map_err(|err| AppError::Io(format!("session serialize error: {err}")))?;
    entry
        .set_password(&json)
        .map_err(|err| AppError::Io(format!("keychain save error: {err}")))?;
    Ok(())
}

/// Loads a stored session from the OS keychain for the given DID.
///
/// # Errors
///
/// Returns [`AppError::Io`] if the entry cannot be read or deserialized.
pub fn load_session(did: &str) -> Result<Option<StoredSession>, AppError> {
    let entry = Entry::new(SERVICE_NAME, did)
        .map_err(|err| AppError::Io(format!("keychain entry error: {err}")))?;
    match entry.get_password() {
        Ok(json) => {
            let session: StoredSession = serde_json::from_str(&json)
                .map_err(|err| AppError::Io(format!("session deserialize error: {err}")))?;
            Ok(Some(session))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::Io(format!("keychain read error: {err}"))),
    }
}

/// Deletes a stored session from the OS keychain if it exists.
///
/// # Errors
///
/// Returns [`AppError::Io`] if keychain deletion fails for an unexpected reason.
pub fn delete_session(did: &str) -> Result<(), AppError> {
    let entry = Entry::new(SERVICE_NAME, did)
        .map_err(|err| AppError::Io(format!("keychain entry error: {err}")))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AppError::Io(format!("keychain delete error: {err}"))),
    }
}
