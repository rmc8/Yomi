use tauri::State;

use crate::db::{Database, DocumentFilter};
use crate::error::AppError;

fn rkey_of(uri: &str) -> Option<&str> {
    uri.rsplit('/').next().filter(|s| !s.is_empty())
}

/// Merges Mochott article records while skipping ones already represented by a
/// `site.standard.document` with the same rkey (Mochott cross-posts both collections).
fn merge_mochott_documents(
    docs: &mut Vec<crate::atproto::RemoteDocument>,
    mochott: Vec<crate::atproto::RemoteDocument>,
) {
    let standard_rkeys: std::collections::HashSet<String> = docs
        .iter()
        .filter(|d| d.uri.contains("/site.standard.document/"))
        .filter_map(|d| rkey_of(&d.uri).map(str::to_string))
        .collect();
    docs.extend(
        mochott
            .into_iter()
            .filter(|d| !rkey_of(&d.uri).is_some_and(|rkey| standard_rkeys.contains(rkey))),
    );
}

async fn fetch_actor_records(
    http: &reqwest::Client,
    actor: &crate::atproto::ResolvedActor,
) -> Result<
    (
        Vec<crate::atproto::RemotePublication>,
        Vec<crate::atproto::RemoteDocument>,
    ),
    AppError,
> {
    let publications = crate::atproto::list_publications(http, actor).await?;
    let mut docs = crate::atproto::list_documents(http, actor, &publications).await?;
    if let Ok(mochott) = crate::atproto::list_mochott_articles(http, actor).await {
        merge_mochott_documents(&mut docs, mochott);
    }
    Ok((publications, docs))
}

/// Syncs an actor's records and prunes cached documents that were published by that actor
/// but no longer exist in their PDS repository.
async fn sync_actor_records_pruned(
    http: &reqwest::Client,
    db: &Database,
    actor: &crate::atproto::ResolvedActor,
) -> Result<(usize, usize), AppError> {
    let (publications, docs) = fetch_actor_records(http, actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    if let Ok(Some(mochott_pub)) = crate::atproto::list_mochott_publication(http, actor).await {
        db.upsert_publication(&mochott_pub)?;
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
    let actor = crate::atproto::resolve_actor(http.inner(), &handle_or_did).await?;
    let (count, _pruned) = sync_actor_records_pruned(http.inner(), db.inner(), &actor).await?;
    Ok(count)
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
        .ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_active_account", &[])))?;
    let subscriptions = crate::atproto::list_subscriptions(http.inner(), &active.did).await?;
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
                eprintln!(
                    "failed to resolve subscribed actor {}: {err}",
                    sub.publication_did
                );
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
    let (publications, remote_docs) = fetch_actor_records(&http, &actor).await?;
    for pub_rec in &publications {
        db.upsert_publication(pub_rec)?;
    }
    if let Ok(Some(mochott_pub)) = crate::atproto::list_mochott_publication(&http, &actor).await {
        db.upsert_publication(&mochott_pub)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atproto::RemoteDocument;

    fn document(uri: &str) -> RemoteDocument {
        RemoteDocument {
            uri: uri.to_string(),
            cid: None,
            author_did: "did:plc:test".to_string(),
            author_handle: None,
            site_ref: "at://did:plc:test/site.standard.publication/pub".to_string(),
            source_domain: None,
            title: "Title".to_string(),
            path: None,
            canonical_url: None,
            description: None,
            content_type: None,
            content_json: None,
            extracted_html: None,
            text_content: None,
            published_at: "2026-01-01T00:00:00.000Z".to_string(),
            lang: None,
            tags_json: None,
            labels_json: None,
            cover_image_url: None,
        }
    }

    #[test]
    fn merge_mochott_documents_should_drop_records_matching_standard_rkey() {
        let mut docs = vec![document("at://did:plc:test/site.standard.document/3abc")];
        let mochott = vec![
            document("at://did:plc:test/site.mochott.article/3abc"),
            document("at://did:plc:test/site.mochott.article/3def"),
        ];
        merge_mochott_documents(&mut docs, mochott);
        assert_eq!(docs.len(), 2);
        assert!(docs.iter().any(|d| d.uri.ends_with("/3def")));
        assert!(!docs
            .iter()
            .any(|d| d.uri.ends_with("/site.mochott.article/3abc")));
    }
}
