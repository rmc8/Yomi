use tauri::State;

use crate::db::Database;
use crate::error::AppError;

/// Lists all local drafts.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn drafts_list(db: State<'_, Database>) -> Result<Vec<crate::db::DraftRecord>, AppError> {
    db.list_drafts()
}

/// Creates or updates a local draft.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn drafts_save(
    db: State<'_, Database>,
    input: crate::db::DraftInput,
) -> Result<crate::db::DraftRecord, AppError> {
    db.save_draft(&input)
}

/// Deletes a local draft by ID.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn drafts_delete(db: State<'_, Database>, id: String) -> Result<(), AppError> {
    db.delete_draft(&id)
}

/// Lists saved version snapshots for a draft.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn draft_versions_list(
    db: State<'_, Database>,
    draft_id: String,
) -> Result<Vec<crate::db::DraftVersion>, AppError> {
    db.list_draft_versions(&draft_id)
}

/// Restores a draft from a saved version snapshot.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the version does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn draft_version_restore(
    db: State<'_, Database>,
    version_id: String,
) -> Result<crate::db::DraftRecord, AppError> {
    db.restore_draft_version(&version_id)
}
