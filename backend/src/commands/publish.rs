use tauri::State;

use crate::db::Database;
use crate::error::AppError;

use super::load_auth_client;

/// Publishes a draft as a `site.standard.document` record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or stored session is found, or
/// [`AppError::Network`] if publishing fails.
#[tauri::command]
pub async fn documents_publish(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    input: crate::auth::PublishDocumentInput,
) -> Result<crate::auth::PublishDocumentResult, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let target = crate::delivery::DeliveryTarget::resolve(
        db.inner(),
        auth.did(),
        input.site_uri.as_deref(),
        input.mirror_mochott,
    )?;
    target.publish(&auth, db.inner(), &input).await
}

/// Uploads a cover image blob and returns the blob reference JSON for `coverImage`.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account/session exists, or
/// [`AppError::Network`] if the upload fails.
#[tauri::command]
pub async fn documents_upload_cover(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    data: Vec<u8>,
    mime_type: String,
) -> Result<serde_json::Value, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    crate::auth::upload_blob(&auth, data, &mime_type).await
}

/// Uploads an inline article image and returns a public PDS URL for Markdown insertion.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account/session exists,
/// [`AppError::InvalidInput`] if the image is invalid or too large, or
/// [`AppError::Network`] if the upload or companion record creation fails.
#[tauri::command]
pub async fn documents_upload_image(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    data: Vec<u8>,
    mime_type: String,
) -> Result<crate::auth::UploadedImage, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    crate::auth::upload_article_image(&auth, data, &mime_type).await
}

/// Updates an existing document on the active account's PDS (Standard.site or Mochott mode).
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or stored session is found, or
/// [`AppError::Network`] if updating fails.
#[tauri::command]
pub async fn documents_update(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
    input: crate::auth::PublishDocumentInput,
) -> Result<crate::auth::PublishDocumentResult, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let target = crate::delivery::DeliveryTarget::for_document(
        db.inner(),
        auth.did(),
        &uri,
        input.site_uri.as_deref(),
        input.mirror_mochott,
    )?;
    target.update(&auth, db.inner(), &uri, &input).await
}

/// Returns the `site.mochott.article` mirror URI for a document, if one exists.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mochott_mirror_get(
    db: State<'_, Database>,
    uri: String,
) -> Result<Option<String>, AppError> {
    Ok(db
        .get_setting(&crate::delivery::mochott_mirror_key(&uri))?
        .filter(|s| !s.is_empty()))
}

/// Deletes a document from the active account's PDS (Standard.site or Mochott mode).
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or stored session is found, or
/// [`AppError::Network`] if deletion fails.
#[tauri::command]
pub async fn documents_delete_remote(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
) -> Result<(), AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let target =
        crate::delivery::DeliveryTarget::for_document(db.inner(), auth.did(), &uri, None, false)?;
    target.delete(&auth, db.inner(), &uri).await
}
