use tauri::State;

use crate::db::{Database, DocumentFilter, DocumentRecord};
use crate::error::AppError;

/// Lists cached documents with optional filtering.
#[tauri::command]
pub fn documents_list(
    db: State<'_, Database>,
    filter: Option<DocumentFilter>,
) -> Result<Vec<DocumentRecord>, AppError> {
    db.list_documents(&filter.unwrap_or_default())
}

/// Gets a single cached document by AT URI.
#[tauri::command]
pub fn documents_get(db: State<'_, Database>, uri: String) -> Result<DocumentRecord, AppError> {
    db.get_document(&uri)
}

/// Searches cached documents (FTS5 trigram >= 3 chars, `LIKE` fallback < 3 chars).
#[tauri::command]
pub fn documents_search(
    db: State<'_, Database>,
    query: String,
    filter: Option<DocumentFilter>,
) -> Result<Vec<DocumentRecord>, AppError> {
    db.search_documents(&query, &filter.unwrap_or_default())
}

/// Returns a single random document from the local database.
#[tauri::command]
pub fn documents_random(db: State<'_, Database>) -> Result<DocumentRecord, AppError> {
    db.random_document()
}

/// Updates the read state of a document.
#[tauri::command]
pub fn documents_set_read(
    db: State<'_, Database>,
    uri: String,
    is_read: bool,
) -> Result<(), AppError> {
    db.set_read(&uri, is_read)
}

/// Updates the bookmark state of a document and returns the new bookmark timestamp.
#[tauri::command]
pub fn documents_set_bookmark(
    db: State<'_, Database>,
    uri: String,
    is_bookmarked: bool,
) -> Result<Option<String>, AppError> {
    db.set_bookmark(&uri, is_bookmarked)
}

/// Persists the normalized scroll position (`0.0..=1.0`) for a document.
#[tauri::command]
pub fn documents_set_scroll(
    db: State<'_, Database>,
    uri: String,
    position: f64,
) -> Result<(), AppError> {
    db.set_scroll_position(&uri, position)
}
