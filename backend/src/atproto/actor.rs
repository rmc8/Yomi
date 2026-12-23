use jacquard_api::app_bsky::actor::get_profile::GetProfile;
use jacquard_api::app_bsky::actor::search_actors::SearchActors;
use jacquard_api::app_bsky::feed::get_author_feed::GetAuthorFeed;
use jacquard_common::DefaultStr;
use serde::Deserialize;

use super::{fetch_all_records, identity, xrpc, PUBLIC_API_BASE};
use crate::error::AppError;

/// Lightweight actor search result from `app.bsky.actor.searchActors`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ActorSearchResult {
    pub did: String,
    pub handle: String,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
}

/// Searches Bluesky actors using the public `app.bsky.actor.searchActors` endpoint.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn search_actors(
    client: &reqwest::Client,
    query: &str,
    limit: u8,
) -> Result<Vec<ActorSearchResult>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let request: SearchActors = serde_json::from_value(serde_json::json!({
        "q": trimmed,
        "limit": limit,
    }))
    .map_err(|err| AppError::Network(format!("searchActors request encode failed: {err}")))?;
    let response = xrpc::send(client, PUBLIC_API_BASE, &request, None).await?;
    let output = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(output
        .actors
        .into_iter()
        .map(|a| ActorSearchResult {
            did: a.did.to_string(),
            handle: a.handle.to_string(),
            display_name: a.display_name.map(|value| value.to_string()),
            avatar: a.avatar.map(|value| value.as_str().to_string()),
        })
        .collect())
}

/// Public Bluesky profile summary from `app.bsky.actor.getProfile`.
#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct ActorProfile {
    pub did: String,
    pub handle: String,
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub avatar: Option<String>,
}

/// Fetches a public Bluesky profile for the given DID or handle.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn get_actor_profile(
    client: &reqwest::Client,
    actor: &str,
) -> Result<ActorProfile, AppError> {
    let request: GetProfile = serde_json::from_value(serde_json::json!({ "actor": actor }))
        .map_err(|err| AppError::Network(format!("getProfile request encode failed: {err}")))?;
    let response = xrpc::send(client, PUBLIC_API_BASE, &request, None).await?;
    let output = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;
    let profile = output.value;
    Ok(ActorProfile {
        did: profile.did.to_string(),
        handle: profile.handle.to_string(),
        display_name: profile.display_name.map(|value| value.to_string()),
        description: profile.description.map(|value| value.to_string()),
        avatar: profile.avatar.map(|value| value.as_str().to_string()),
    })
}

/// Fetches public Bluesky profiles for multiple actors using batch `getProfiles`.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn get_actor_profiles(
    client: &reqwest::Client,
    actors: &[String],
) -> Result<Vec<ActorProfile>, AppError> {
    #[derive(Deserialize)]
    struct ProfilesResponse {
        profiles: Vec<ActorProfile>,
    }

    let mut out = Vec::with_capacity(actors.len());
    for chunk in actors.chunks(25) {
        let query: Vec<(&str, &str)> = chunk
            .iter()
            .map(|did| ("actors", did.as_str()))
            .collect();
        let response = client
            .get(format!(
                "{PUBLIC_API_BASE}/xrpc/app.bsky.actor.getProfiles"
            ))
            .query(&query)
            .send()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?
            .error_for_status()
            .map_err(|err| AppError::Network(err.to_string()))?;
        let payload: ProfilesResponse = response
            .json()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?;
        out.extend(payload.profiles);
    }
    Ok(out)
}

/// Lists WhiteWind blog entries for an actor (for importing drafts).
///
/// # Errors
///
/// Returns [`AppError::Network`] if identity resolution or the XRPC call fails.
pub async fn list_whitewind_entries(
    client: &reqwest::Client,
    handle_or_did: &str,
) -> Result<Vec<(String, String, String)>, AppError> {
    let actor = identity::resolve_actor(client, handle_or_did).await?;
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "com.whtwnd.blog.entry",
        5,
    )
    .await?;
    let mut out = Vec::new();
    for env in records {
        let content = env
            .value
            .get("content")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if content.trim().is_empty() {
            continue;
        }
        let title = env
            .value
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let created_at = env
            .value
            .get("createdAt")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        out.push((title, content, created_at));
    }
    Ok(out)
}

/// A recent Bluesky post displayed on the author profile screen.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BskyPost {
    pub uri: String,
    pub cid: String,
    pub text: String,
    pub created_at: String,
}

/// Fetches recent original posts for an actor via `app.bsky.feed.getAuthorFeed`.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn get_author_posts(
    client: &reqwest::Client,
    actor: &str,
    limit: u8,
) -> Result<Vec<BskyPost>, AppError> {
    let request: GetAuthorFeed = serde_json::from_value(serde_json::json!({
        "actor": actor,
        "limit": limit.clamp(1, 30),
        "filter": "posts_no_replies",
    }))
    .map_err(|err| AppError::Network(format!("getAuthorFeed request encode failed: {err}")))?;
    let response = xrpc::send(client, PUBLIC_API_BASE, &request, None).await?;
    let output = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;
    Ok(output
        .feed
        .into_iter()
        .filter_map(|item| {
            let record: jacquard_api::app_bsky::feed::post::Post =
                serde_json::from_value(serde_json::to_value(&item.post.record).ok()?).ok()?;
            let text = record.text.to_string();
            if text.trim().is_empty() {
                return None;
            }
            Some(BskyPost {
                uri: item.post.uri.to_string(),
                cid: item.post.cid.to_string(),
                text,
                created_at: record.created_at.to_string(),
            })
        })
        .collect())
}
