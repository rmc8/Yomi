use tauri::State;

use crate::db::Database;
use crate::error::AppError;

use super::load_auth_client;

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

/// Creates a `site.standard.publication` record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the URL or name is invalid,
/// [`AppError::NotFound`] if no active account or session exists, or [`AppError::Network`]
/// if the PDS rejects the record creation.
#[tauri::command]
pub async fn publications_create(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    input: crate::auth::CreatePublicationInput,
) -> Result<crate::db::PublicationRecord, AppError> {
    let auth = load_auth_client(&app, db.inner(), http.inner()).await?;
    let result = crate::auth::create_publication(&auth, &input).await?;
    let remote = crate::atproto::RemotePublication {
        uri: result.uri.clone(),
        author_did: auth.did().to_string(),
        url: input.url.trim().trim_end_matches('/').to_string(),
        name: input.name.trim().to_string(),
        description: input
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        show_in_discover: Some(true),
    };
    db.upsert_publication(&remote)?;
    db.list_publications(auth.did())?
        .into_iter()
        .find(|publication| publication.uri == result.uri)
        .ok_or_else(|| AppError::NotFound(result.uri))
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
