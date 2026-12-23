use super::{
    fetch_all_records, identity, reading_scroll_from_value, IMAGE_COLLECTION, READING_COLLECTION,
};
use crate::error::AppError;

/// A remote `app.yomi.image` companion record (retention marker for an inline article image).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RemoteImageRecord {
    pub uri: String,
    pub cid: String,
    pub blob_mime_type: Option<String>,
    pub blob_size: Option<u64>,
    pub created_at: Option<String>,
}

/// Lists `app.yomi.image` records in an actor's repository.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_image_records(
    client: &reqwest::Client,
    pds_url: &str,
    did: &str,
) -> Result<Vec<RemoteImageRecord>, AppError> {
    let records = fetch_all_records(client, pds_url, did, IMAGE_COLLECTION, 10).await?;
    let mut out = Vec::new();
    for env in records {
        let Some(cid) = env
            .value
            .get("image")
            .and_then(|i| i.get("ref"))
            .and_then(|r| r.get("$link"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        let mime = env
            .value
            .get("image")
            .and_then(|i| i.get("mimeType"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        let size = env
            .value
            .get("image")
            .and_then(|i| i.get("size"))
            .and_then(serde_json::Value::as_u64);
        let created_at = env
            .value
            .get("createdAt")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        out.push(RemoteImageRecord {
            uri: env.uri,
            cid,
            blob_mime_type: mime,
            blob_size: size,
            created_at,
        });
    }
    Ok(out)
}

/// A remote `app.yomi.reading` record merged from the active account's PDS.
#[derive(Debug, Clone)]
pub struct RemoteReadingState {
    pub document: String,
    pub read: Option<bool>,
    pub bookmarked: Option<bool>,
    pub scroll: Option<f64>,
}

/// Lists `app.yomi.reading` records in an actor's repository.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_reading_records(
    client: &reqwest::Client,
    pds_url: &str,
    did: &str,
) -> Result<Vec<RemoteReadingState>, AppError> {
    let records = fetch_all_records(client, pds_url, did, READING_COLLECTION, 20).await?;
    let mut out = Vec::new();
    for env in records {
        let Some(document) = env
            .value
            .get("document")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        out.push(RemoteReadingState {
            document,
            read: env.value.get("read").and_then(serde_json::Value::as_bool),
            bookmarked: env
                .value
                .get("bookmarked")
                .and_then(serde_json::Value::as_bool),
            scroll: reading_scroll_from_value(&env.value),
        });
    }
    Ok(out)
}

/// Subscription entry parsed from `site.standard.graph.subscription`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RemoteSubscription {
    pub uri: String,
    pub publication_uri: String,
    pub publication_did: String,
}

/// Lists `site.standard.graph.subscription` records for the given actor.
///
/// # Errors
///
/// Returns [`AppError::Network`] if actor resolution or the XRPC call fails.
pub async fn list_subscriptions(
    client: &reqwest::Client,
    handle_or_did: &str,
) -> Result<Vec<RemoteSubscription>, AppError> {
    let actor = identity::resolve_actor(client, handle_or_did).await?;
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.standard.graph.subscription",
        5,
    )
    .await?;

    let mut out = Vec::new();
    for env in records {
        let Some(pub_uri) = env.value.get("publication").and_then(|v| v.as_str()) else {
            continue;
        };
        let pub_did = pub_uri
            .strip_prefix("at://")
            .and_then(|s| s.split('/').next())
            .unwrap_or_default()
            .to_string();
        if pub_did.is_empty() {
            continue;
        }
        out.push(RemoteSubscription {
            uri: env.uri,
            publication_uri: pub_uri.to_string(),
            publication_did: pub_did,
        });
    }
    Ok(out)
}
