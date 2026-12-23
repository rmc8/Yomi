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

/// Request payload for publishing a `site.standard.document` record to a PDS.
#[derive(Debug, Clone, Deserialize)]
pub struct PublishDocumentInput {
    pub title: String,
    pub slug: Option<String>,
    pub body_markdown: String,
    pub tags: Vec<String>,
    pub site_uri: Option<String>,
}

/// Response returned after publishing a `site.standard.document` record.
#[derive(Debug, Clone, Serialize)]
pub struct PublishDocumentResult {
    pub uri: String,
    pub cid: String,
}

#[derive(Debug, Serialize)]
struct CreateRecordRequest<'a> {
    repo: &'a str,
    collection: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    rkey: Option<&'a str>,
    record: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct CreateRecordResponse {
    uri: String,
    cid: String,
}

/// Publishes a `site.standard.document` record to the active account's PDS using
/// `com.atproto.repo.createRecord` with `at.markpub.markdown` content.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request or cannot be reached.
pub async fn publish_document(
    client: &reqwest::Client,
    session: &StoredSession,
    input: &PublishDocumentInput,
) -> Result<PublishDocumentResult, AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    let mut record = serde_json::json!({
        "$type": "site.standard.document",
        "title": input.title,
        "textContent": input.body_markdown,
        "content": {
            "$type": "at.markpub.markdown",
            "text": input.body_markdown,
            "flavor": "gfm",
        },
        "publishedAt": now,
    });
    if let Some(obj) = record.as_object_mut() {
        if !input.tags.is_empty() {
            obj.insert("tags".to_string(), serde_json::json!(input.tags));
        }
        if let Some(site) = input.site_uri.as_deref().filter(|s| !s.trim().is_empty()) {
            obj.insert("site".to_string(), serde_json::json!(site.trim()));
        }
        if let Some(slug) = input.slug.as_deref().filter(|s| !s.trim().is_empty()) {
            obj.insert("path".to_string(), serde_json::json!(format!("/{}", slug.trim().trim_start_matches('/'))));
        }
    }

    let url = format!(
        "{}/xrpc/com.atproto.repo.createRecord",
        session.pds_url.trim_end_matches('/')
    );
    let resp: CreateRecordResponse = client
        .post(url)
        .bearer_auth(&session.access_jwt)
        .json(&CreateRecordRequest {
            repo: &session.did,
            collection: "site.standard.document",
            rkey: None,
            record,
        })
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(PublishDocumentResult {
        uri: resp.uri,
        cid: resp.cid,
    })
}

fn extract_rkey(uri: &str) -> Result<&str, AppError> {
    uri.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::NotFound(format!("invalid AT-URI: {uri}")))
}

#[derive(Debug, Serialize)]
struct PutRecordRequest<'a> {
    repo: &'a str,
    collection: &'a str,
    rkey: &'a str,
    record: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct DeleteRecordRequest<'a> {
    repo: &'a str,
    collection: &'a str,
    rkey: &'a str,
}

/// Updates an existing `site.standard.document` record on the active account's PDS via
/// `com.atproto.repo.putRecord`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` does not contain a valid rkey, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn update_document(
    client: &reqwest::Client,
    session: &StoredSession,
    uri: &str,
    input: &PublishDocumentInput,
) -> Result<PublishDocumentResult, AppError> {
    let rkey = extract_rkey(uri)?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut record = serde_json::json!({
        "$type": "site.standard.document",
        "title": input.title,
        "textContent": input.body_markdown,
        "content": {
            "$type": "at.markpub.markdown",
            "text": input.body_markdown,
            "flavor": "gfm",
        },
        "publishedAt": now,
    });
    if let Some(obj) = record.as_object_mut() {
        if !input.tags.is_empty() {
            obj.insert("tags".to_string(), serde_json::json!(input.tags));
        }
        if let Some(site) = input.site_uri.as_deref().filter(|s| !s.trim().is_empty()) {
            obj.insert("site".to_string(), serde_json::json!(site.trim()));
        }
        if let Some(slug) = input.slug.as_deref().filter(|s| !s.trim().is_empty()) {
            obj.insert(
                "path".to_string(),
                serde_json::json!(format!("/{}", slug.trim().trim_start_matches('/'))),
            );
        }
    }

    let url = format!(
        "{}/xrpc/com.atproto.repo.putRecord",
        session.pds_url.trim_end_matches('/')
    );
    let resp: CreateRecordResponse = client
        .post(url)
        .bearer_auth(&session.access_jwt)
        .json(&PutRecordRequest {
            repo: &session.did,
            collection: "site.standard.document",
            rkey,
            record,
        })
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(PublishDocumentResult {
        uri: resp.uri,
        cid: resp.cid,
    })
}

/// Deletes a `site.standard.document` record from the active account's PDS via
/// `com.atproto.repo.deleteRecord`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` does not contain a valid rkey, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_document(
    client: &reqwest::Client,
    session: &StoredSession,
    uri: &str,
) -> Result<(), AppError> {
    let rkey = extract_rkey(uri)?;
    let url = format!(
        "{}/xrpc/com.atproto.repo.deleteRecord",
        session.pds_url.trim_end_matches('/')
    );
    client
        .post(url)
        .bearer_auth(&session.access_jwt)
        .json(&DeleteRecordRequest {
            repo: &session.did,
            collection: "site.standard.document",
            rkey,
        })
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(())
}

/// Subscribes to a `site.standard.publication` by creating a `site.standard.graph.subscription`
/// record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request or cannot be reached.
pub async fn subscribe_publication(
    client: &reqwest::Client,
    session: &StoredSession,
    publication_uri: &str,
) -> Result<PublishDocumentResult, AppError> {
    let record = serde_json::json!({
        "$type": "site.standard.graph.subscription",
        "publication": publication_uri,
    });
    let url = format!(
        "{}/xrpc/com.atproto.repo.createRecord",
        session.pds_url.trim_end_matches('/')
    );
    let resp: CreateRecordResponse = client
        .post(url)
        .bearer_auth(&session.access_jwt)
        .json(&CreateRecordRequest {
            repo: &session.did,
            collection: "site.standard.graph.subscription",
            rkey: None,
            record,
        })
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(PublishDocumentResult {
        uri: resp.uri,
        cid: resp.cid,
    })
}
