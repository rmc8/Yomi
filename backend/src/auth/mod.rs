pub mod oauth;
pub mod session_store;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Authenticated account summary exposed to the frontend (never includes tokens/passwords).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
    pub auth_type: String,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
struct CreateSessionRequest<'a> {
    identifier: &'a str,
    password: &'a str,
}

#[derive(Debug, Deserialize)]
struct CreateSessionResponse {
    did: String,
    handle: String,
    #[serde(rename = "accessJwt")]
    access_jwt: String,
    #[serde(rename = "refreshJwt")]
    refresh_jwt: String,
}

/// Stored session payload serialized into the OS keychain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSession {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
    pub access_jwt: String,
    pub refresh_jwt: String,
}

/// Creates a session against the actor's PDS using an App Password.
///
/// # Errors
///
/// Returns [`AppError::Network`] if identity resolution or session creation fails.
pub async fn login_with_app_password(
    client: &reqwest::Client,
    handle_or_did: &str,
    password: &str,
) -> Result<StoredSession, AppError> {
    let actor = crate::atproto::resolve_actor(client, handle_or_did).await?;
    let identifier = actor.handle.as_deref().unwrap_or(&actor.did);
    let url = format!(
        "{}/xrpc/com.atproto.server.createSession",
        actor.pds_url.trim_end_matches('/')
    );
    let resp: CreateSessionResponse = client
        .post(url)
        .json(&CreateSessionRequest {
            identifier,
            password,
        })
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(StoredSession {
        did: resp.did,
        handle: resp.handle,
        pds_url: actor.pds_url,
        access_jwt: resp.access_jwt,
        refresh_jwt: resp.refresh_jwt,
    })
}
