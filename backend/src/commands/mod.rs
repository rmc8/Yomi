use tauri::{Manager, State};

use crate::auth::AuthClient;
use crate::db::{Database, DocumentFilter, DocumentRecord};
use crate::error::AppError;

async fn load_auth_client(
    app: &tauri::AppHandle,
    db: &Database,
    http: &reqwest::Client,
) -> Result<AuthClient, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| {
            AppError::NotFound(crate::i18n::tf("error.no_active_account", &[]))
        })?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    if active.auth_type == "oauth" {
        let agent = crate::auth::oauth::restore_oauth_agent(&active.did, &fallback_dir).await?;
        Ok(AuthClient::OAuth {
            did: active.did,
            pds_url: active.pds_url,
            agent,
        })
    } else {
        let session = crate::auth::session_store::load_session(&active.did, &fallback_dir)?
            .ok_or_else(|| {
                AppError::NotFound(crate::i18n::tf("error.session_missing", &[]))
            })?;
        Ok(AuthClient::AppPassword {
            http: http.clone(),
            session,
        })
    }
}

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

async fn sync_actor_records(
    http: &reqwest::Client,
    db: &Database,
    handle_or_did: &str,
) -> Result<usize, AppError> {
    let actor = crate::atproto::resolve_actor(http, handle_or_did).await?;
    let publications = crate::atproto::list_publications(http, &actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    if let Ok(Some(mochott_pub)) = crate::atproto::list_mochott_publication(http, &actor).await {
        db.upsert_publication(&mochott_pub)?;
    }
    let mut docs = crate::atproto::list_documents(http, &actor, &publications).await?;
    if let Ok(mochott) = crate::atproto::list_mochott_articles(http, &actor).await {
        docs.extend(mochott);
    }
    db.upsert_documents_batch(&docs)?;
    Ok(docs.len())
}

/// Syncs an actor's records and prunes cached documents that were published by that actor
/// but no longer exist in their PDS repository.
async fn sync_actor_records_pruned(
    http: &reqwest::Client,
    db: &Database,
    actor: &crate::atproto::ResolvedActor,
) -> Result<(usize, usize), AppError> {
    let publications = crate::atproto::list_publications(http, actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    if let Ok(Some(mochott_pub)) = crate::atproto::list_mochott_publication(http, actor).await {
        db.upsert_publication(&mochott_pub)?;
    }
    let mut docs = crate::atproto::list_documents(http, actor, &publications).await?;
    if let Ok(mochott) = crate::atproto::list_mochott_articles(http, actor).await {
        docs.extend(mochott);
    }
    db.upsert_documents_batch(&docs)?;
    let keep: Vec<String> = docs.iter().map(|d| d.uri.clone()).collect();
    let pruned = db.prune_documents_not_in(&actor.did, &keep)?;
    Ok((docs.len(), pruned))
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
    sync_actor_records(http.inner(), db.inner(), &handle_or_did).await
}

/// Syncs every publication subscribed by the active account into the local cache.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account exists, or [`AppError::Network`] if the
/// subscription list cannot be fetched.
#[tauri::command]
pub async fn documents_sync_subscriptions(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<usize, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| {
            AppError::NotFound(crate::i18n::tf("error.no_active_account", &[]))
        })?;
    let subscriptions =
        crate::atproto::list_subscriptions(http.inner(), &active.did).await?;
    let mut seen = std::collections::HashSet::new();
    let mut total = 0;
    for sub in subscriptions {
        if sub.publication_did == active.did || !seen.insert(sub.publication_did.clone()) {
            continue;
        }
        match crate::atproto::resolve_actor(http.inner(), &sub.publication_did).await {
            Ok(actor) => {
                if let Ok((count, _pruned)) =
                    sync_actor_records_pruned(http.inner(), db.inner(), &actor).await
                {
                    total += count;
                }
            }
            Err(err) => {
                eprintln!("failed to resolve subscribed actor {}: {err}", sub.publication_did);
            }
        }
    }
    Ok(total)
}


/// Summary returned after comparing local cache with a PDS repository.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReconcileReport {
    pub remote: usize,
    pub local: usize,
    pub missing_local: usize,
    pub stale_local: usize,
}

/// Compares cached documents for an actor with their PDS records and syncs missing/updated rows.
///
/// # Errors
///
/// Returns [`AppError`] if identity resolution, PDS requests, or database writes fail.
#[tauri::command]
pub async fn documents_reconcile(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    handle_or_did: String,
) -> Result<ReconcileReport, AppError> {
    let actor = crate::atproto::resolve_actor(&http, &handle_or_did).await?;
    let publications = crate::atproto::list_publications(&http, &actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    if let Ok(Some(mochott_pub)) = crate::atproto::list_mochott_publication(&http, &actor).await {
        db.upsert_publication(&mochott_pub)?;
    }
    let mut remote_docs = crate::atproto::list_documents(&http, &actor, &publications).await?;
    if let Ok(mochott) = crate::atproto::list_mochott_articles(&http, &actor).await {
        remote_docs.extend(mochott);
    }
    let local_docs = db.list_documents(&DocumentFilter {
        scope: Some("all".to_string()),
        author_did: Some(actor.did.clone()),
        include_future: Some(true),
        limit: Some(5000),
        ..DocumentFilter::default()
    })?;
    let local_set: std::collections::HashSet<String> =
        local_docs.iter().map(|d| d.uri.clone()).collect();
    let remote_set: std::collections::HashSet<String> =
        remote_docs.iter().map(|d| d.uri.clone()).collect();
    let missing_local = remote_set.difference(&local_set).count();
    let stale_local = local_set.difference(&remote_set).count();
    db.upsert_documents_batch(&remote_docs)?;
    Ok(ReconcileReport {
        remote: remote_set.len(),
        local: local_set.len(),
        missing_local,
        stale_local,
    })
}

fn hash_url(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn touch_file(path: &std::path::Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

/// Evicts least-recently-used cached images until the directory fits under `max_bytes`.
fn evict_image_cache(dir: &std::path::Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = Vec::new();
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        total = total.saturating_add(meta.len());
        files.push((modified, meta.len(), entry.path()));
    }
    if total <= max_bytes {
        return;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, size, path) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// Downloads and caches an image in the app cache directory with a 200MB LRU cap.
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] for disallowed URLs, or [`AppError`] on network/IO failure.
#[tauri::command]
pub async fn image_cache_fetch(
    app: tauri::AppHandle,
    http: State<'_, reqwest::Client>,
    url: String,
) -> Result<String, AppError> {
    crate::reader::validate_external_url(&url)?;
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("images");
    std::fs::create_dir_all(&dir).map_err(|err| AppError::Io(err.to_string()))?;
    let hash = hash_url(&url);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&hash) {
                let path = entry.path();
                touch_file(&path);
                return Ok(path.to_string_lossy().into_owned());
            }
        }
    }
    let response = http
        .get(&url)
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = response
        .bytes()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.image_too_large_10mb", &[]),
        ));
    }
    let ext = match content_type.as_str() {
        t if t.contains("image/jpeg") => "jpg",
        t if t.contains("image/png") => "png",
        t if t.contains("image/webp") => "webp",
        t if t.contains("image/gif") => "gif",
        t if t.contains("image/avif") => "avif",
        t if t.contains("image/svg") => "svg",
        _ => "img",
    };
    let path = dir.join(format!("{hash}.{ext}"));
    std::fs::write(&path, &bytes).map_err(|err| AppError::Io(err.to_string()))?;
    evict_image_cache(&dir, 200 * 1024 * 1024);
    Ok(path.to_string_lossy().into_owned())
}

/// Fetches Open Graph link preview metadata for an external URL (OGP cards).
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] for disallowed URLs, or [`AppError::Network`] on failure.
#[tauri::command]
pub async fn link_preview(
    http: State<'_, reqwest::Client>,
    url: String,
) -> Result<crate::reader::LinkPreview, AppError> {
    crate::reader::fetch_link_preview(http.inner(), &url).await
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
        .ok_or_else(|| {
            AppError::InvalidUrl(crate::i18n::tf("error.no_canonical_url", &[]))
        })?;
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

/// Searches global Standard.site documents via Standard Reader and `pub-search` APIs, caches
/// results locally, and returns them in priority order (Standard Reader first, then `pub-search`,
/// then cached local matches). Remote results are returned directly so matches that only occur in
/// an indexed document body are preserved.
///
/// # Errors
///
/// Returns [`AppError`] if database writes or queries fail.
#[tauri::command]
pub async fn discover_search(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    query: String,
    limit: Option<u8>,
    filter: Option<DocumentFilter>,
) -> Result<Vec<DocumentRecord>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.unwrap_or(50).clamp(1, 50);
    let filter = filter.unwrap_or_default();
    let (reader_result, pub_result) = tokio::join!(
        crate::atproto::search_standard_reader_documents(&http, trimmed, lim),
        crate::atproto::search_pub_search_documents(&http, trimmed, lim),
    );

    let mut docs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for result in [reader_result, pub_result] {
        if let Ok(items) = result {
            for doc in items {
                if seen.insert(doc.uri.clone()) {
                    docs.push(doc);
                }
            }
        }
    }
    db.upsert_documents_batch(&docs)?;

    let mut ordered_uris: Vec<String> = docs.iter().map(|d| d.uri.clone()).collect();
    if let Ok(local_hits) = db.search_documents(trimmed, &filter) {
        for doc in local_hits {
            if seen.insert(doc.uri.clone()) {
                ordered_uris.push(doc.uri);
            }
        }
    }
    let max_results = filter.limit.unwrap_or(100) as usize;
    ordered_uris.truncate(max_results);
    db.list_documents_by_uris(&ordered_uris, &filter)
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
    http: State<'_, reqwest::Client>,
    handle: String,
    locale: Option<String>,
) -> Result<crate::auth::AccountSummary, AppError> {
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let result = crate::auth::oauth::login_with_oauth(
        &app,
        &handle,
        &fallback_dir,
        locale.as_deref(),
    )
    .await?;
    let actor = crate::atproto::resolve_actor(http.inner(), &result.did).await?;
    let handle_value = actor.handle.clone().unwrap_or_else(|| result.did.clone());
    db.upsert_account(
        &result.did,
        &handle_value,
        &actor.pds_url,
        "oauth",
    )?;
    Ok(crate::auth::AccountSummary {
        did: result.did,
        handle: handle_value,
        pds_url: actor.pds_url,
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
    let mut result = crate::auth::publish_document(&auth, &input).await?;
    if input.mirror_mochott {
        let created_at = input
            .scheduled_at
            .as_deref()
            .and_then(|s| crate::auth::normalize_public_timestamp(s).ok().flatten())
            .unwrap_or_else(|| {
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            });
        if let Ok(Some(mirror)) =
            crate::auth::publish_mochott_mirror(&auth, &input, &created_at).await
        {
            db.set_setting(&mochott_mirror_key(&result.uri), &mirror.uri)?;
            result.mochott_uri = Some(mirror.uri);
        }
    }
    Ok(result)
}

fn mochott_mirror_key(document_uri: &str) -> String {
    format!("mochott_mirror:{document_uri}")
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
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let mut result = crate::auth::update_document(&auth, &uri, &input).await?;
    let key = mochott_mirror_key(&uri);
    let existing_mirror = db.get_setting(&key)?;
    if input.mirror_mochott {
        match existing_mirror.as_deref() {
            Some(mirror_uri) => {
                if let Ok(mirror) =
                    crate::auth::update_mochott_mirror(&auth, mirror_uri, &input).await
                {
                    result.mochott_uri = Some(mirror.uri);
                }
            }
            None => {
                let created_at = input
                    .scheduled_at
                    .as_deref()
                    .and_then(|s| crate::auth::normalize_public_timestamp(s).ok().flatten())
                    .unwrap_or_else(|| {
                        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                    });
                if let Ok(Some(mirror)) =
                    crate::auth::publish_mochott_mirror(&auth, &input, &created_at).await
                {
                    db.set_setting(&key, &mirror.uri)?;
                    result.mochott_uri = Some(mirror.uri);
                }
            }
        }
    } else if let Some(mirror_uri) = existing_mirror.as_deref() {
        if crate::auth::delete_mochott_mirror(&auth, mirror_uri).await.is_ok() {
            db.set_setting(&key, "")?;
        }
    }
    Ok(result)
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
        .get_setting(&mochott_mirror_key(&uri))?
        .filter(|s| !s.is_empty()))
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
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    crate::auth::subscribe_publication(&auth, &publication_uri).await
}

/// Unsubscribes from a `site.standard.graph.subscription` and clears the cached articles of
/// the unsubscribed author.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account or stored session is found,
/// [`AppError::Network`] if the PDS rejects the request, or [`AppError`] on database failure.
#[tauri::command]
pub async fn publications_unsubscribe(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    subscription_uri: String,
    publication_uri: Option<String>,
) -> Result<usize, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    crate::auth::unsubscribe_publication(&auth, &subscription_uri).await?;
    let mut removed = 0;
    if let Some(pub_uri) = publication_uri.as_deref().filter(|s| !s.is_empty()) {
        db.remove_publication_subscription(pub_uri)?;
        let pub_did = pub_uri
            .strip_prefix("at://")
            .and_then(|s| s.split('/').next())
            .unwrap_or_default()
            .to_string();
        if !pub_did.is_empty() {
            removed = db.clear_author_documents(&pub_did)?;
        }
    }
    Ok(removed)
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

/// Fetches recent Bluesky posts for an author profile.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn actors_recent_posts(
    http: State<'_, reqwest::Client>,
    actor: String,
    limit: Option<u8>,
) -> Result<Vec<crate::atproto::BskyPost>, AppError> {
    crate::atproto::get_author_posts(&http, &actor, limit.unwrap_or(10)).await
}

/// Lists locally muted actors.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_list(db: State<'_, Database>) -> Result<Vec<crate::db::MutedActor>, AppError> {
    db.list_muted_actors()
}

/// Adds an actor to the local mute list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_add(
    db: State<'_, Database>,
    did: String,
    handle: Option<String>,
) -> Result<(), AppError> {
    db.add_muted_actor(&did, handle.as_deref())
}

/// Removes an actor from the local mute list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_remove(db: State<'_, Database>, did: String) -> Result<(), AppError> {
    db.remove_muted_actor(&did)
}

/// Exports cached documents and drafts to `format` (`zip` or `json`) in the downloads folder.
///
/// # Errors
///
/// Returns [`AppError`] if path resolution, database reads, or file writes fail.
#[tauri::command]
pub fn export_data(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    format: String,
) -> Result<String, AppError> {
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|err| AppError::Io(err.to_string()))?;
    crate::transfer::export_data(db.inner(), &dir, &format)
}

/// Imports drafts from Markdown, WordPress/RSS/Atom XML, or WhiteWind.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] for unknown sources, or [`AppError`] on I/O/network errors.
#[tauri::command]
pub async fn import_data(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    source: String,
    path: String,
) -> Result<usize, AppError> {
    let accounts = db.list_accounts()?;
    let account_did = accounts
        .into_iter()
        .find(|a| a.is_active)
        .map_or_else(|| "local".to_string(), |a| a.did);
    match source.as_str() {
        "markdown" => {
            crate::transfer::import_markdown(db.inner(), std::path::Path::new(&path), &account_did)
        }
        "wordpress" | "rss" | "atom" => {
            crate::transfer::import_feed(db.inner(), std::path::Path::new(&path), &account_did)
        }
        "whitewind" => {
            crate::transfer::import_whitewind(db.inner(), http.inner(), &path, &account_did).await
        }
        other => Err(AppError::InvalidInput(format!(
            "unsupported import source: {other}"
        ))),
    }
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

/// Sets the backend locale used for localized errors and OAuth completion pages.
#[tauri::command]
pub fn settings_set_locale(locale: String) {
    crate::i18n::set_locale(&locale);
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
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    crate::auth::delete_document(&auth, &uri).await?;
    let key = mochott_mirror_key(&uri);
    if let Some(mirror_uri) = db.get_setting(&key)?.filter(|s| !s.is_empty()) {
        let _ = crate::auth::delete_mochott_mirror(&auth, &mirror_uri).await;
        let _ = db.set_setting(&key, "");
    }
    Ok(())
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
    crate::auth::oauth_store::delete_oauth_session(&did, &fallback_dir);
    db.delete_account(&did)
}

/// Sets the tray title to the unread article count (pass 0 to clear).
#[tauri::command]
pub fn update_tray_unread(count: u32, app: tauri::AppHandle) {
    crate::desktop::set_tray_unread(&app, count);
}

/// Shows a desktop notification; clicking it emits `notification://open`.
///
/// # Errors
///
/// Returns [`AppError::Notification`] if the notification cannot be shown.
#[tauri::command]
pub fn show_desktop_notification(
    app: tauri::AppHandle,
    id: i32,
    title: String,
    body: String,
    target: String,
    subject: Option<String>,
) -> Result<(), AppError> {
    crate::desktop::show_desktop_notification(&app, id, &title, &body, &target, subject.as_deref())
}

/// Returns the number of unread cached articles (excluding muted authors and future posts).
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn unread_document_count(db: State<'_, Database>) -> Result<u32, AppError> {
    db.count_unread_documents()
}

/// Reads a persisted setting value.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn settings_get(db: State<'_, Database>, key: String) -> Result<Option<String>, AppError> {
    db.get_setting(&key)
}

/// Persists a setting value.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn settings_set(db: State<'_, Database>, key: String, value: String) -> Result<(), AppError> {
    db.set_setting(&key, &value)
}

/// Returns the hidden-label list (`["nsfw", ...]`).
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn label_rules_get(db: State<'_, Database>) -> Result<Vec<String>, AppError> {
    db.hidden_labels()
}

/// Persists the hidden-label list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn label_rules_set(
    db: State<'_, Database>,
    labels: Vec<String>,
) -> Result<(), AppError> {
    db.set_hidden_labels(&labels)
}

/// Summary of one sync tick (used by the background poller and tray unread count).
#[derive(Debug, Clone, serde::Serialize)]
pub struct BackgroundSyncReport {
    /// Total documents returned by all sync calls.
    pub synced: usize,
    /// Number of newly discovered documents (not present locally before the tick).
    pub new_count: usize,
    /// URIs of newly discovered documents (for notifications).
    pub new_uris: Vec<String>,
    /// Current unread count after the tick.
    pub unread: u32,
}

/// Runs one background refresh pass: syncs subscriptions (pruning deleted articles), then
/// returns newly arrived articles and the current unread count.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if no active account exists, or [`AppError`] on failure.
#[tauri::command]
pub async fn background_sync_tick(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<BackgroundSyncReport, AppError> {
    let accounts = db.list_accounts()?;
    let active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    let subscriptions = crate::atproto::list_subscriptions(http.inner(), &active.did).await?;
    let before: std::collections::HashSet<String> = db
        .list_documents(&DocumentFilter {
            scope: Some("all".to_string()),
            include_future: Some(true),
            limit: Some(5000),
            ..DocumentFilter::default()
        })?
        .into_iter()
        .map(|d| d.uri)
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut synced = 0;
    for sub in subscriptions {
        if sub.publication_did == active.did || !seen.insert(sub.publication_did.clone()) {
            continue;
        }
        match crate::atproto::resolve_actor(http.inner(), &sub.publication_did).await {
            Ok(actor) => {
                if let Ok((count, _pruned)) =
                    sync_actor_records_pruned(http.inner(), db.inner(), &actor).await
                {
                    synced += count;
                }
            }
            Err(err) => {
                eprintln!(
                    "failed to resolve subscribed actor {}: {err}",
                    sub.publication_did
                );
            }
        }
    }
    let after_docs = db.list_documents(&DocumentFilter {
        scope: Some("all".to_string()),
        include_future: Some(true),
        limit: Some(5000),
        ..DocumentFilter::default()
    })?;
    let mut new_uris = Vec::new();
    for doc in &after_docs {
        if !before.contains(&doc.uri) && !doc.is_read {
            new_uris.push(doc.uri.clone());
        }
    }
    let unread = db.count_unread_documents()?;
    crate::desktop::set_tray_unread(&app, unread);
    Ok(BackgroundSyncReport {
        synced,
        new_count: new_uris.len(),
        new_uris,
        unread,
    })
}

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
            let blob = format!("{}/xrpc/com.atproto.sync.getBlob?did={}&cid=", account.pds_url.trim_end_matches('/'), account.did);
            let body = full.text_content.unwrap_or_default();
            let _ = blob;
            if let Ok(found) =
                scan_cids_in_text(&body)
            {
                referenced.extend(found);
            }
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
fn scan_cids_in_text(text: &str) -> Result<Vec<String>, AppError> {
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
    Ok(cids)
}
