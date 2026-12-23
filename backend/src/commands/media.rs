use tauri::State;

use crate::db::{Database, DocumentFilter};
use crate::error::AppError;

use super::load_auth_client;

/// Lists remote `app.yomi.image` companion records on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or session exists, or
/// [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn images_list(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<Vec<crate::atproto::RemoteImageRecord>, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    crate::atproto::list_image_records(http.inner(), &active.pds_url, &active.did).await
}

/// Deletes `app.yomi.image` records whose blob is not referenced by any cached or remote
/// document of the active account, and returns the number of deleted records.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or session exists, or
/// [`AppError::Network`] if a PDS request fails.
#[tauri::command]
pub async fn images_cleanup(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<usize, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let account = db
        .list_accounts()?
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    let records =
        crate::atproto::list_image_records(http.inner(), &account.pds_url, &account.did).await?;
    // Build the set of blob CIDs referenced by the active account's cached documents.
    let docs = db.list_documents(&DocumentFilter {
        scope: Some("all".to_string()),
        author_did: Some(account.did.clone()),
        include_future: Some(true),
        limit: Some(5000),
        ..DocumentFilter::default()
    })?;
    let mut referenced = std::collections::HashSet::new();
    for doc in &docs {
        if let Ok(full) = db.get_document(&doc.uri) {
            let body = full.text_content.unwrap_or_default();
            referenced.extend(scan_cids_in_text(&body));
        }
    }
    let mut deleted = 0;
    for record in &records {
        if referenced.contains(&record.cid) {
            continue;
        }
        crate::auth::delete_blob_retention_record(&auth, &record.uri).await?;
        deleted += 1;
    }
    Ok(deleted)
}

/// Extracts blob CIDs referenced by `getBlob?did=...&cid=<cid>` URLs in a text body.
fn scan_cids_in_text(text: &str) -> Vec<String> {
    let mut cids = Vec::new();
    let mut rest = text;
    while let Some(idx) = rest.find("cid=") {
        let tail = &rest[idx + 4..];
        let end = tail
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(tail.len());
        let cid = &tail[..end];
        if !cid.is_empty() {
            cids.push(cid.to_string());
        }
        rest = &tail[end..];
    }
    cids
}
