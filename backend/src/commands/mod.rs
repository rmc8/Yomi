use tauri::{Manager, State};

use crate::db::{Database, DocumentFilter, DocumentRecord};
use crate::error::AppError;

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

/// Syncs `site.standard.publication` and `site.standard.document` records for an actor.
///
/// # Errors
///
/// Returns [`AppError`] if identity resolution, PDS requests, or database writes fail.
#[tauri::command]
pub async fn documents_sync_actor(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    handle_or_did: String,
) -> Result<usize, AppError> {
    let actor = crate::atproto::resolve_actor(&http, &handle_or_did).await?;
    let publications = crate::atproto::list_publications(&http, &actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    let docs = crate::atproto::list_documents(&http, &actor, &publications).await?;
    db.upsert_documents_batch(&docs)?;
    Ok(docs.len())
}

/// Fetches and extracts reader content for a URL-only document using `dom_smoothie` + `ammonia`.
///
/// # Errors
///
/// Returns [`AppError`] if the document lacks a valid URL, network fetch fails, or parsing fails.
#[tauri::command]
pub async fn documents_fetch_reader(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
) -> Result<DocumentRecord, AppError> {
    let doc = db.get_document(&uri)?;
    let url = doc
        .canonical_url
        .as_deref()
        .ok_or_else(|| AppError::InvalidUrl("document has no canonical url".to_string()))?;
    let extracted = crate::reader::fetch_and_extract(&http, url).await?;
    db.update_extracted_content(&uri, &extracted.sanitized_html, &extracted.text_content)?;
    db.get_document(&uri)
}

/// Searches AT Protocol actors via `app.bsky.actor.searchActors`.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the public API request fails.
#[tauri::command]
pub async fn actors_search(
    http: State<'_, reqwest::Client>,
    query: String,
) -> Result<Vec<crate::atproto::ActorSearchResult>, AppError> {
    crate::atproto::search_actors(&http, &query, 10).await
}

/// Fetches recent global `site.standard.document` records from Microcosm UFOs and `pub-search`
/// (Japanese `mochott` sample), caching them locally.
///
/// # Errors
///
/// Returns [`AppError`] if database writes fail.
#[tauri::command]
pub async fn documents_fetch_discover(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    limit: Option<u8>,
) -> Result<usize, AppError> {
    let lim = limit.unwrap_or(30);
    let mut docs = crate::atproto::fetch_discover_documents(&http, lim)
        .await
        .unwrap_or_default();
    if let Ok(ja_docs) = crate::atproto::search_pub_search_documents(&http, "mochott", 30).await {
        docs.extend(ja_docs);
    }
    db.upsert_documents_batch(&docs)?;
    Ok(docs.len())
}

/// Searches global Standard.site documents via Standard Reader and `pub-search` APIs and caches
/// results locally.
///
/// # Errors
///
/// Returns [`AppError`] if database writes fail.
#[tauri::command]
pub async fn discover_search(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    query: String,
    limit: Option<u8>,
) -> Result<usize, AppError> {
    let lim = limit.unwrap_or(30);
    let mut docs = crate::atproto::search_standard_reader_documents(&http, &query, lim)
        .await
        .unwrap_or_default();
    if let Ok(pub_docs) = crate::atproto::search_pub_search_documents(&http, &query, lim).await {
        docs.extend(pub_docs);
    }
    db.upsert_documents_batch(&docs)?;
    Ok(docs.len())
}

/// Logs in with an AT Protocol App Password and stores account metadata in SQLite.
///
/// # Errors
///
/// Returns [`AppError`] if authentication or database write fails.
#[tauri::command]
pub async fn auth_login_app_password(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    handle: String,
    password: String,
) -> Result<crate::auth::AccountSummary, AppError> {
    let session = crate::auth::login_with_app_password(&http, &handle, &password).await?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    crate::auth::session_store::save_session(&session, &fallback_dir)?;
    db.upsert_account(
        &session.did,
        &session.handle,
        &session.pds_url,
        "app_password",
    )?;
    Ok(crate::auth::AccountSummary {
        did: session.did,
        handle: session.handle,
        pds_url: session.pds_url,
        auth_type: "app_password".to_string(),
        is_active: true,
    })
}

/// Logs in using AT Protocol OAuth 2.1 loopback flow (opens the system browser).
///
/// # Errors
///
/// Returns [`AppError`] if authorization, browser launch, callback, or database write fails.
#[tauri::command]
pub async fn auth_login_oauth(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    handle: String,
) -> Result<crate::auth::AccountSummary, AppError> {
    let result = crate::auth::oauth::login_with_oauth(&app, &handle).await?;
    db.upsert_account(&result.did, &result.handle, &result.pds_url, "oauth")?;
    Ok(crate::auth::AccountSummary {
        did: result.did,
        handle: result.handle,
        pds_url: result.pds_url,
        auth_type: "oauth".to_string(),
        is_active: true,
    })
}

/// Lists saved AT Protocol accounts.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn accounts_list(
    db: State<'_, Database>,
) -> Result<Vec<crate::auth::AccountSummary>, AppError> {
    db.list_accounts()
}

/// Switches the active account to the given DID.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the account does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn accounts_switch(db: State<'_, Database>, did: String) -> Result<(), AppError> {
    db.switch_active_account(&did)
}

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
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound("ログイン中のアカウントがありません".to_string()))?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
        .ok_or_else(|| AppError::NotFound("保存されたセッションがありません。再ログインしてください".to_string()))?;
    crate::auth::publish_document(&http, &session, &input).await
}

/// Updates an existing `site.standard.document` record on the active account's PDS.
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
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound("ログイン中のアカウントがありません".to_string()))?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
        .ok_or_else(|| {
            AppError::NotFound("保存されたセッションがありません。再ログインしてください".to_string())
        })?;
    crate::auth::update_document(&http, &session, &uri, &input).await
}

/// Lists cached `site.standard.publication` records for an author DID.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn publications_list(
    db: State<'_, Database>,
    author_did: String,
) -> Result<Vec<crate::db::PublicationRecord>, AppError> {
    db.list_publications(&author_did)
}

/// Subscribes to a `site.standard.publication` via `site.standard.graph.subscription`.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or stored session is found, or
/// [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn publications_subscribe(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    publication_uri: String,
) -> Result<crate::auth::PublishDocumentResult, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound("ログイン中のアカウントがありません".to_string()))?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
        .ok_or_else(|| {
            AppError::NotFound("保存されたセッションがありません。再ログインしてください".to_string())
        })?;
    crate::auth::subscribe_publication(&http, &session, &publication_uri).await
}

/// Lists `site.standard.graph.subscription` records for an actor handle or DID.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn subscriptions_list(
    http: State<'_, reqwest::Client>,
    handle_or_did: String,
) -> Result<Vec<crate::atproto::RemoteSubscription>, AppError> {
    crate::atproto::list_subscriptions(&http, &handle_or_did).await
}

/// Fetches a public Bluesky profile (avatar, displayName, bio) for a DID or handle.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn actors_get_profile(
    http: State<'_, reqwest::Client>,
    actor: String,
) -> Result<crate::atproto::ActorProfile, AppError> {
    crate::atproto::get_actor_profile(&http, &actor).await
}

/// Opens the native system print dialog for the current webview window.
///
/// # Errors
///
/// Returns [`AppError::Io`] if triggering print fails.
#[tauri::command]
pub fn app_print(window: tauri::WebviewWindow) -> Result<(), AppError> {
    window.print().map_err(|err| AppError::Io(err.to_string()))
}

/// Deletes a `site.standard.document` record from the active account's PDS.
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
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound("ログイン中のアカウントがありません".to_string()))?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
        .ok_or_else(|| {
            AppError::NotFound("保存されたセッションがありません。再ログインしてください".to_string())
        })?;
    crate::auth::delete_document(&http, &session, &uri).await
}

/// Logs out an account and removes its metadata from SQLite.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn auth_logout(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    did: String,
) -> Result<(), AppError> {
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    crate::auth::session_store::delete_session(&did, &fallback_dir)?;
    db.delete_account(&did)
}
