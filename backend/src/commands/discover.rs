use tauri::State;

use crate::db::{Database, DocumentFilter, DocumentRecord};
use crate::error::AppError;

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
/// Returns [`AppError::Network`] if fetching discovery records fails, or [`AppError`] if
/// database writes fail.
#[tauri::command]
pub async fn documents_fetch_discover(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    limit: Option<u8>,
) -> Result<usize, AppError> {
    let lim = limit.unwrap_or(30);
    let mut docs = crate::atproto::fetch_discover_documents(&http, lim).await?;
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

/// Fetches public Bluesky profiles for multiple actors in batches.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
#[tauri::command]
pub async fn actors_get_profiles(
    http: State<'_, reqwest::Client>,
    actors: Vec<String>,
) -> Result<Vec<crate::atproto::ActorProfile>, AppError> {
    crate::atproto::get_actor_profiles(&http, &actors).await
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
