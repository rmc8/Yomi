use tauri::Manager;

use crate::auth::AuthClient;
use crate::db::Database;
use crate::error::AppError;

mod account;
mod cache;
mod discover;
mod documents;
mod drafts;
mod media;
mod publications;
mod publish;
mod sync;

pub use account::*;
pub use cache::*;
pub use discover::*;
pub use documents::*;
pub use drafts::*;
pub use media::*;
pub use publications::*;
pub use publish::*;
pub use sync::*;

async fn load_auth_client(
    app: &tauri::AppHandle,
    db: &Database,
    http: &reqwest::Client,
) -> Result<AuthClient, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    if active.auth_type == "oauth" {
        let agent = crate::auth::oauth::restore_oauth_agent(&active.did, &fallback_dir).await?;
        Ok(AuthClient::OAuth {
            did: active.did,
            pds_url: active.pds_url,
            agent,
        })
    } else {
        let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
            .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.session_missing", &[])))?;
        Ok(AuthClient::AppPassword {
            http: http.clone(),
            session,
        })
    }
}
