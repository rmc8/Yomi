pub mod oauth;
pub mod oauth_store;
pub mod session_store;

mod client;
mod mochott;
mod publish;
mod reading;

use atrium_api::agent::Agent;
use serde::{Deserialize, Serialize};

use crate::auth::oauth::YomiOAuthSession;
use crate::error::AppError;

pub use client::login_with_app_password;
pub use mochott::{
    delete_mochott_mirror, has_mochott_profile, publish_mochott_article, publish_mochott_mirror,
    update_mochott_mirror,
};
pub use publish::{
    create_publication, delete_document, normalize_public_timestamp, publish_document,
    update_document, upload_article_image, upload_blob, CreatePublicationInput,
    PDS_ONLY_SITE_URI, PublishDocumentInput, PublishDocumentResult,
};
pub use reading::{
    delete_blob_retention_record, delete_reading_state, put_reading_state, subscribe_publication,
    unsubscribe_publication,
};

/// Authenticated account summary exposed to the frontend (never includes tokens/passwords).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
    pub auth_type: String,
    pub is_active: bool,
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

/// Authenticated client used for repository writes (App Password or OAuth session).
pub enum AuthClient {
    /// App Password session authenticated with a bearer JWT.
    AppPassword {
        http: reqwest::Client,
        session: StoredSession,
    },
    /// OAuth 2.1 session with DPoP via atrium's agent.
    OAuth {
        did: String,
        pds_url: String,
        agent: Agent<YomiOAuthSession>,
    },
}

/// Result of uploading an inline article image and creating its retention record.
#[derive(Debug, Clone, Serialize)]
pub struct UploadedImage {
    /// Public PDS URL usable in Markdown image syntax.
    pub url: String,
    /// PDS blob reference (`$type: blob`, `ref`, `mimeType`, `size`).
    pub blob: serde_json::Value,
    /// Companion `app.yomi.image` record that keeps the blob referenced and public.
    pub record_uri: String,
}

pub(crate) fn extract_rkey(uri: &str) -> Result<&str, AppError> {
    uri.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::InvalidInput(format!("invalid AT-URI: {uri}")))
}
