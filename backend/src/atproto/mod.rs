use serde::Deserialize;
use url::Url;

use crate::error::AppError;
use crate::lang::{detect_lang, repair_mojibake};

const PUBLIC_API_BASE: &str = "https://public.api.bsky.app";
const PLC_DIRECTORY_BASE: &str = "https://plc.directory";
const UFOS_API_BASE: &str = "https://ufos-api.microcosm.blue";
const STANDARD_READER_API_BASE: &str = "https://standard-reader.app/xrpc";
const PUB_SEARCH_API_BASE: &str = "https://pub-search.waow.tech/api";

/// Resolved AT Protocol actor identity.
#[derive(Debug, Clone)]
pub struct ResolvedActor {
    pub did: String,
    pub handle: Option<String>,
    pub pds_url: String,
}

/// Publication parsed from `site.standard.publication`.
#[derive(Debug, Clone)]
pub struct RemotePublication {
    pub uri: String,
    pub author_did: String,
    pub url: String,
    pub name: String,
    pub description: Option<String>,
    pub show_in_discover: Option<bool>,
}

/// Document parsed from `site.standard.document`.
#[derive(Debug, Clone)]
pub struct RemoteDocument {
    pub uri: String,
    pub cid: Option<String>,
    pub author_did: String,
    pub author_handle: Option<String>,
    pub site_ref: String,
    pub source_domain: Option<String>,
    pub title: String,
    pub path: Option<String>,
    pub canonical_url: Option<String>,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub content_json: Option<String>,
    pub text_content: Option<String>,
    pub published_at: String,
    pub lang: Option<String>,
    pub tags_json: Option<String>,
    pub cover_image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ResolveHandleResponse {
    did: String,
}

#[derive(Debug, Deserialize)]
struct DidDocument {
    service: Option<Vec<DidService>>,
}

#[derive(Debug, Deserialize)]
struct DidService {
    id: String,
    #[serde(rename = "serviceEndpoint")]
    service_endpoint: String,
}

#[derive(Debug, Deserialize)]
struct ListRecordsResponse {
    records: Vec<RecordEnvelope>,
}

#[derive(Debug, Deserialize)]
struct RecordEnvelope {
    uri: String,
    cid: Option<String>,
    value: serde_json::Value,
}

/// Lightweight actor search result from `app.bsky.actor.searchActors`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ActorSearchResult {
    pub did: String,
    pub handle: String,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SearchActorsResponse {
    actors: Vec<SearchActorEntry>,
}

#[derive(Debug, Deserialize)]
struct SearchActorEntry {
    did: String,
    handle: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    avatar: Option<String>,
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
    let resp: SearchActorsResponse = client
        .get(format!(
            "{PUBLIC_API_BASE}/xrpc/app.bsky.actor.searchActors"
        ))
        .query(&[("q", trimmed), ("limit", &limit.to_string())])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(resp
        .actors
        .into_iter()
        .map(|a| ActorSearchResult {
            did: a.did,
            handle: a.handle,
            display_name: a.display_name,
            avatar: a.avatar,
        })
        .collect())
}

/// Resolves a handle or DID to its DID and PDS endpoint.
///
/// # Errors
///
/// Returns [`AppError::Network`] if resolution fails or no PDS endpoint is found.
pub async fn resolve_actor(
    client: &reqwest::Client,
    handle_or_did: &str,
) -> Result<ResolvedActor, AppError> {
    let trimmed = handle_or_did.trim().trim_start_matches('@');
    let (did, handle) = if trimmed.starts_with("did:") {
        (trimmed.to_string(), None)
    } else {
        let resp: ResolveHandleResponse = client
            .get(format!(
                "{PUBLIC_API_BASE}/xrpc/com.atproto.identity.resolveHandle"
            ))
            .query(&[("handle", trimmed)])
            .send()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?
            .error_for_status()
            .map_err(|err| AppError::Network(err.to_string()))?
            .json()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?;
        (resp.did, Some(trimmed.to_string()))
    };

    let pds_url = if did.starts_with("did:plc:") {
        let doc: DidDocument = client
            .get(format!("{PLC_DIRECTORY_BASE}/{did}"))
            .send()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?
            .error_for_status()
            .map_err(|err| AppError::Network(err.to_string()))?
            .json()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?;
        doc.service
            .unwrap_or_default()
            .into_iter()
            .find(|svc| svc.id == "#atproto_pds")
            .map(|svc| svc.service_endpoint)
            .ok_or_else(|| AppError::Network(format!("no #atproto_pds service for {did}")))?
    } else if let Some(domain) = did.strip_prefix("did:web:") {
        let doc: DidDocument = client
            .get(format!("https://{domain}/.well-known/did.json"))
            .send()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?
            .error_for_status()
            .map_err(|err| AppError::Network(err.to_string()))?
            .json()
            .await
            .map_err(|err| AppError::Network(err.to_string()))?;
        doc.service
            .unwrap_or_default()
            .into_iter()
            .find(|svc| svc.id == "#atproto_pds")
            .map(|svc| svc.service_endpoint)
            .ok_or_else(|| AppError::Network(format!("no #atproto_pds service for {did}")))?
    } else {
        return Err(AppError::Network(format!("unsupported DID method: {did}")));
    };

    Ok(ResolvedActor {
        did,
        handle,
        pds_url,
    })
}

#[derive(Debug, Deserialize)]
struct UfosRecordEntry {
    did: String,
    collection: String,
    rkey: String,
    record: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct StandardReaderSearchResponse {
    items: Vec<StandardReaderItem>,
}

#[derive(Debug, Deserialize)]
struct StandardReaderItem {
    uri: String,
    did: String,
    title: String,
    description: Option<String>,
    path: Option<String>,
    #[serde(rename = "canonicalUrl")]
    canonical_url: Option<String>,
    #[serde(rename = "publishedAt")]
    published_at: String,
    #[serde(rename = "publicationUri")]
    publication_uri: Option<String>,
    #[serde(rename = "publicationOwnerHandle")]
    publication_owner_handle: Option<String>,
    tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct PubSearchResponse {
    results: Vec<PubSearchItem>,
}

#[derive(Debug, Deserialize)]
struct PubSearchItem {
    uri: String,
    did: String,
    title: String,
    snippet: Option<String>,
    path: Option<String>,
    url: Option<String>,
    #[serde(rename = "createdAt")]
    created_at: String,
}

/// Searches global Standard.site documents via the public `pub-search` API.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn search_pub_search_documents(
    client: &reqwest::Client,
    query: &str,
    limit: u8,
) -> Result<Vec<RemoteDocument>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let resp: PubSearchResponse = client
        .get(format!("{PUB_SEARCH_API_BASE}/search"))
        .query(&[
            ("q", trimmed),
            ("mode", "hybrid"),
            ("format", "v2"),
            ("limit", &limit.to_string()),
        ])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for item in resp.results {
        let title = repair_mojibake(&item.title);
        let description = item.snippet.as_deref().map(repair_mojibake);
        let source_domain = item
            .url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));
        let lang_source = description.as_deref().unwrap_or(&title);
        let lang = detect_lang(lang_source);
        let site_ref = item.url.clone().unwrap_or_else(|| item.did.clone());

        out.push(RemoteDocument {
            uri: item.uri,
            cid: None,
            author_did: item.did,
            author_handle: None,
            site_ref,
            source_domain,
            title,
            path: item.path,
            canonical_url: item.url,
            description,
            content_type: None,
            content_json: None,
            text_content: None,
            published_at: item.created_at,
            lang,
            tags_json: None,
            cover_image_url: None,
        });
    }

    Ok(out)
}

/// Searches global Standard.site documents via the public Standard Reader `AppView` API.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn search_standard_reader_documents(
    client: &reqwest::Client,
    query: &str,
    limit: u8,
) -> Result<Vec<RemoteDocument>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let resp: StandardReaderSearchResponse = client
        .get(format!(
            "{STANDARD_READER_API_BASE}/app.standard-reader.searchDocuments"
        ))
        .query(&[("q", trimmed), ("limit", &limit.to_string())])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for item in resp.items {
        let title = repair_mojibake(&item.title);
        let description = item.description.as_deref().map(repair_mojibake);
        let source_domain = item
            .canonical_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));
        let lang_source = description.as_deref().unwrap_or(&title);
        let lang = detect_lang(lang_source);
        let tags_json = item.tags.and_then(|t| serde_json::to_string(&t).ok());
        let site_ref = item
            .publication_uri
            .or_else(|| item.canonical_url.clone())
            .unwrap_or_else(|| item.did.clone());

        out.push(RemoteDocument {
            uri: item.uri,
            cid: None,
            author_did: item.did,
            author_handle: item.publication_owner_handle,
            site_ref,
            source_domain,
            title,
            path: item.path,
            canonical_url: item.canonical_url,
            description,
            content_type: None,
            content_json: None,
            text_content: None,
            published_at: item.published_at,
            lang,
            tags_json,
            cover_image_url: None,
        });
    }

    Ok(out)
}

/// Fetches recent global `site.standard.document` records from Microcosm UFOs.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the request fails.
pub async fn fetch_discover_documents(
    client: &reqwest::Client,
    limit: u8,
) -> Result<Vec<RemoteDocument>, AppError> {
    let entries: Vec<UfosRecordEntry> = client
        .get(format!("{UFOS_API_BASE}/records"))
        .query(&[
            ("collection", "site.standard.document"),
            ("limit", &limit.to_string()),
        ])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for entry in entries {
        let Some(site_ref) = entry.record.get("site").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(title) = entry.record.get("title").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(published_at) = entry.record.get("publishedAt").and_then(|v| v.as_str()) else {
            continue;
        };
        let uri = format!("at://{}/{}/{}", entry.did, entry.collection, entry.rkey);
        let path = entry
            .record
            .get("path")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let description = entry
            .record
            .get("description")
            .and_then(|v| v.as_str())
            .map(repair_mojibake);
        let content_val = entry.record.get("content");
        let content_type = content_val
            .and_then(|c| c.get("$type"))
            .and_then(|t| t.as_str())
            .map(str::to_string);
        let text_content = extract_markpub_markdown(content_val).or_else(|| {
            entry
                .record
                .get("textContent")
                .and_then(|v| v.as_str())
                .map(repair_mojibake)
        });
        let content_json = content_val.map(std::string::ToString::to_string);
        let tags_json = entry
            .record
            .get("tags")
            .map(std::string::ToString::to_string);

        let canonical_url = if site_ref.starts_with("http://") || site_ref.starts_with("https://") {
            match path.as_deref() {
                Some(p) => Some(format!("{}{}", site_ref.trim_end_matches('/'), p)),
                None => Some(site_ref.to_string()),
            }
        } else {
            None
        };
        let source_domain = canonical_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));

        let lang_source = text_content
            .as_deref()
            .or(description.as_deref())
            .unwrap_or(title);
        let lang = detect_lang(lang_source);

        out.push(RemoteDocument {
            uri,
            cid: None,
            author_did: entry.did,
            author_handle: None,
            site_ref: site_ref.to_string(),
            source_domain,
            title: repair_mojibake(title),
            path,
            canonical_url,
            description,
            content_type,
            content_json,
            text_content,
            published_at: published_at.to_string(),
            lang,
            tags_json,
            cover_image_url: None,
        });
    }

    Ok(out)
}

/// Fetches `site.standard.publication` records for the resolved actor.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_publications(
    client: &reqwest::Client,
    actor: &ResolvedActor,
) -> Result<Vec<RemotePublication>, AppError> {
    let url = format!(
        "{}/xrpc/com.atproto.repo.listRecords",
        actor.pds_url.trim_end_matches('/')
    );
    let resp: ListRecordsResponse = client
        .get(url)
        .query(&[
            ("repo", actor.did.as_str()),
            ("collection", "site.standard.publication"),
            ("limit", "100"),
        ])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for env in resp.records {
        let Some(pub_url) = env.value.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(name) = env.value.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let description = env
            .value
            .get("description")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let show_in_discover = env
            .value
            .get("preferences")
            .and_then(|p| p.get("showInDiscover"))
            .and_then(serde_json::Value::as_bool);

        out.push(RemotePublication {
            uri: env.uri,
            author_did: actor.did.clone(),
            url: pub_url.to_string(),
            name: name.to_string(),
            description,
            show_in_discover,
        });
    }

    Ok(out)
}

fn extract_markpub_markdown(content_val: Option<&serde_json::Value>) -> Option<String> {
    content_val
        .filter(|c| c.get("$type").and_then(|t| t.as_str()) == Some("at.markpub.markdown"))
        .and_then(|c| c.get("text"))
        .and_then(|t| t.get("markdown"))
        .and_then(|m| m.as_str())
        .map(str::to_string)
}

/// Fetches `site.standard.document` records for the resolved actor across all publications.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
#[allow(clippy::too_many_lines)]
pub async fn list_documents(
    client: &reqwest::Client,
    actor: &ResolvedActor,
    publications: &[RemotePublication],
) -> Result<Vec<RemoteDocument>, AppError> {
    let url = format!(
        "{}/xrpc/com.atproto.repo.listRecords",
        actor.pds_url.trim_end_matches('/')
    );
    let resp: ListRecordsResponse = client
        .get(url)
        .query(&[
            ("repo", actor.did.as_str()),
            ("collection", "site.standard.document"),
            ("limit", "100"),
        ])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for env in resp.records {
        let Some(site_ref) = env.value.get("site").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(title) = env.value.get("title").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(published_at) = env.value.get("publishedAt").and_then(|v| v.as_str()) else {
            continue;
        };
        let path = env
            .value
            .get("path")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let description = env
            .value
            .get("description")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let content_val = env.value.get("content");
        let content_type = content_val
            .and_then(|c| c.get("$type"))
            .and_then(|t| t.as_str())
            .map(str::to_string);
        let markpub_markdown = extract_markpub_markdown(content_val);
        let text_content = markpub_markdown.or_else(|| {
            env.value
                .get("textContent")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        });
        let content_json = content_val.map(std::string::ToString::to_string);
        let tags_json = env.value.get("tags").map(std::string::ToString::to_string);

        let base_url = if site_ref.starts_with("http://") || site_ref.starts_with("https://") {
            Some(site_ref.to_string())
        } else {
            publications
                .iter()
                .find(|p| p.uri == site_ref)
                .map(|p| p.url.clone())
        };
        let canonical_url = match (base_url.as_deref(), path.as_deref()) {
            (Some(base), Some(p)) => Some(format!("{}{}", base.trim_end_matches('/'), p)),
            (Some(base), None) => Some(base.to_string()),
            _ => None,
        };
        let source_domain = canonical_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));

        let lang_source = text_content
            .as_deref()
            .or(description.as_deref())
            .unwrap_or(title);
        let lang = detect_lang(lang_source);
        let cover_image_url = env
            .value
            .get("coverImage")
            .and_then(|c| c.get("ref"))
            .and_then(|r| r.get("$link"))
            .and_then(|l| l.as_str())
            .map(|cid| {
                format!(
                    "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={cid}",
                    actor.pds_url.trim_end_matches('/'),
                    actor.did
                )
            });

        out.push(RemoteDocument {
            uri: env.uri,
            cid: env.cid,
            author_did: actor.did.clone(),
            author_handle: actor.handle.clone(),
            site_ref: site_ref.to_string(),
            source_domain,
            title: repair_mojibake(title),
            path,
            canonical_url,
            description,
            content_type,
            content_json,
            text_content,
            published_at: published_at.to_string(),
            lang,
            tags_json,
            cover_image_url,
        });
    }

    Ok(out)
}

/// Subscription entry parsed from `site.standard.graph.subscription`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RemoteSubscription {
    pub uri: String,
    pub publication_uri: String,
    pub publication_did: String,
}

/// Lists `site.standard.graph.subscription` records for the given actor.
///
/// # Errors
///
/// Returns [`AppError::Network`] if actor resolution or the XRPC call fails.
pub async fn list_subscriptions(
    client: &reqwest::Client,
    handle_or_did: &str,
) -> Result<Vec<RemoteSubscription>, AppError> {
    let actor = resolve_actor(client, handle_or_did).await?;
    let url = format!(
        "{}/xrpc/com.atproto.repo.listRecords",
        actor.pds_url.trim_end_matches('/')
    );
    let resp: ListRecordsResponse = client
        .get(url)
        .query(&[
            ("repo", actor.did.as_str()),
            ("collection", "site.standard.graph.subscription"),
            ("limit", "100"),
        ])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for env in resp.records {
        let Some(pub_uri) = env.value.get("publication").and_then(|v| v.as_str()) else {
            continue;
        };
        let pub_did = pub_uri
            .strip_prefix("at://")
            .and_then(|s| s.split('/').next())
            .unwrap_or_default()
            .to_string();
        if pub_did.is_empty() {
            continue;
        }
        out.push(RemoteSubscription {
            uri: env.uri,
            publication_uri: pub_uri.to_string(),
            publication_did: pub_did,
        });
    }
    Ok(out)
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
    client
        .get("https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile")
        .query(&[("actor", actor)])
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json::<ActorProfile>()
        .await
        .map_err(|err| AppError::Network(err.to_string()))
}
