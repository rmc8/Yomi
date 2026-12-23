use super::{extract_rkey, AuthClient, PublishDocumentResult};
use crate::error::AppError;

/// Subscribes to a `site.standard.publication` by creating a `site.standard.graph.subscription`
/// record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request or cannot be reached.
pub async fn subscribe_publication(
    auth: &AuthClient,
    publication_uri: &str,
) -> Result<PublishDocumentResult, AppError> {
    let record = serde_json::json!({
        "$type": "site.standard.graph.subscription",
        "publication": publication_uri,
    });
    auth.create_record("site.standard.graph.subscription", record)
        .await
}

/// Persists one document's reading state to the active account's PDS as an `app.yomi.reading`
/// record keyed by a deterministic rkey derived from the document URI.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the record write.
pub async fn put_reading_state(
    auth: &AuthClient,
    document_uri: &str,
    read: Option<bool>,
    bookmarked: Option<bool>,
    scroll: Option<f64>,
) -> Result<PublishDocumentResult, AppError> {
    let rkey = reading_rkey(document_uri);
    let existing = auth.get_record("app.yomi.reading", &rkey).await.ok();
    let mut record = serde_json::json!({
        "$type": "app.yomi.reading",
        "document": document_uri,
        "updatedAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    });
    let obj = record
        .as_object_mut()
        .ok_or_else(|| AppError::Network("reading record is not an object".to_string()))?;
    if let Some(prev) = existing.as_ref().and_then(|v| v.get("value")) {
        if let Some(v) = prev.get("read").and_then(serde_json::Value::as_bool) {
            obj.insert("read".to_string(), serde_json::json!(v));
        }
        if let Some(v) = prev.get("bookmarked").and_then(serde_json::Value::as_bool) {
            obj.insert("bookmarked".to_string(), serde_json::json!(v));
        }
        if let Some(v) = prev.get("scroll").and_then(serde_json::Value::as_f64) {
            obj.insert("scroll".to_string(), serde_json::json!(v));
        }
    }
    if let Some(v) = read {
        obj.insert("read".to_string(), serde_json::json!(v));
    }
    if let Some(v) = bookmarked {
        obj.insert("bookmarked".to_string(), serde_json::json!(v));
    }
    if let Some(v) = scroll {
        obj.insert("scroll".to_string(), serde_json::json!(v.clamp(0.0, 1.0)));
    }
    auth.put_record("app.yomi.reading", &rkey, record).await
}

/// Removes a document's reading state record from the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_reading_state(auth: &AuthClient, document_uri: &str) -> Result<(), AppError> {
    auth.delete_record("app.yomi.reading", &reading_rkey(document_uri))
        .await
}

fn reading_rkey(document_uri: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in document_uri.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("r{hash:016x}")
}

/// Deletes an `app.yomi.image` retention record from the active account's PDS by AT URI.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` is not a valid record URI, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_blob_retention_record(auth: &AuthClient, uri: &str) -> Result<(), AppError> {
    let rkey = extract_rkey(uri)?;
    auth.delete_record("app.yomi.image", rkey).await
}

/// Removes a `site.standard.graph.subscription` record from the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` is not a subscription record, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn unsubscribe_publication(
    auth: &AuthClient,
    subscription_uri: &str,
) -> Result<(), AppError> {
    let rkey = extract_rkey(subscription_uri)?;
    auth.delete_record("site.standard.graph.subscription", rkey)
        .await
}
