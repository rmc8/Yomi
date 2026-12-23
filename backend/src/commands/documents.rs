use tauri::State;

use crate::db::{Database, DocumentFilter, DocumentRecord};
use crate::error::AppError;

use super::load_auth_client;

/// Lists cached documents with optional filtering.
///
/// # Errors
///
/// Returns [`AppError`] if the database cannot be locked or queried.
#[tauri::command]
pub fn documents_list(
    db: State<'_, Database>,
    filter: Option<DocumentFilter>,
) -> Result<Vec<DocumentRecord>, AppError> {
    db.list_documents(&filter.unwrap_or_default())
}

/// Gets a single cached document by AT URI.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn documents_get(db: State<'_, Database>, uri: String) -> Result<DocumentRecord, AppError> {
    db.get_document(&uri)
}

/// Searches cached documents (FTS5 trigram >= 3 chars, `LIKE` fallback < 3 chars).
///
/// # Errors
///
/// Returns [`AppError`] if the database cannot be locked or queried.
#[tauri::command]
pub fn documents_search(
    db: State<'_, Database>,
    query: String,
    filter: Option<DocumentFilter>,
) -> Result<Vec<DocumentRecord>, AppError> {
    db.search_documents(&query, &filter.unwrap_or_default())
}

/// Returns a single random document from the local database.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no documents exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn documents_random(db: State<'_, Database>) -> Result<DocumentRecord, AppError> {
    db.random_document()
}

/// Updates the read state of a document.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn documents_set_read(
    db: State<'_, Database>,
    uri: String,
    is_read: bool,
) -> Result<(), AppError> {
    db.set_read(&uri, is_read)
}

/// Sets read state locally and (best-effort) mirrors it to the active account's PDS as an
/// `app.yomi.reading` record so other devices can pick it up.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub async fn reading_state_set_read(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
    is_read: bool,
) -> Result<(), AppError> {
    db.set_read(&uri, is_read)?;
    if let Ok(auth) = load_auth_client(&app, db.inner(), http.inner()).await {
        let _ = crate::auth::put_reading_state(&auth, &uri, Some(is_read), None, None).await;
    }
    Ok(())
}

/// Sets bookmark state locally and mirrors it to the PDS (best-effort).
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub async fn reading_state_set_bookmark(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
    is_bookmarked: bool,
) -> Result<Option<String>, AppError> {
    let ts = db.set_bookmark(&uri, is_bookmarked)?;
    if let Ok(auth) = load_auth_client(&app, db.inner(), http.inner()).await {
        let _ = crate::auth::put_reading_state(&auth, &uri, None, Some(is_bookmarked), None).await;
    }
    Ok(ts)
}

/// Sets scroll position locally and mirrors it to the PDS (best-effort).
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub async fn reading_state_set_scroll(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
    position: f64,
) -> Result<(), AppError> {
    db.set_scroll_position(&uri, position)?;
    if let Ok(auth) = load_auth_client(&app, db.inner(), http.inner()).await {
        let _ = crate::auth::put_reading_state(&auth, &uri, None, None, Some(position)).await;
    }
    Ok(())
}

/// Pulls `app.yomi.reading` records from the active account's PDS and merges them into the local
/// cache (remote state wins for read/bookmark/scroll).
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account exists, or [`AppError`] on failure.
#[tauri::command]
pub async fn reading_state_sync(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<usize, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    let records =
        crate::atproto::list_reading_records(http.inner(), &active.pds_url, &active.did).await?;
    let mut updated = 0;
    for r in records {
        if db.get_document(&r.document).is_err() {
            continue;
        }
        if let Some(read) = r.read {
            let _ = db.set_read(&r.document, read);
        }
        if let Some(bookmarked) = r.bookmarked {
            let _ = db.set_bookmark(&r.document, bookmarked);
        }
        if let Some(scroll) = r.scroll {
            let _ = db.set_scroll_position(&r.document, scroll);
        }
        updated += 1;
    }
    Ok(updated)
}

/// Updates the bookmark state of a document and returns the new bookmark timestamp.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn documents_set_bookmark(
    db: State<'_, Database>,
    uri: String,
    is_bookmarked: bool,
) -> Result<Option<String>, AppError> {
    db.set_bookmark(&uri, is_bookmarked)
}

/// Persists the normalized scroll position (`0.0..=1.0`) for a document.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the document does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn documents_set_scroll(
    db: State<'_, Database>,
    uri: String,
    position: f64,
) -> Result<(), AppError> {
    db.set_scroll_position(&uri, position)
}
