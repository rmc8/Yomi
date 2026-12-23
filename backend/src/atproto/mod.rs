use jacquard_api::app_bsky::actor::get_profile::GetProfile;
use jacquard_api::app_bsky::actor::search_actors::SearchActors;
use jacquard_api::app_bsky::feed::get_author_feed::GetAuthorFeed;
use jacquard_api::com_atproto::identity::resolve_handle::ResolveHandle;
use jacquard_api::com_atproto::repo::list_records::{ListRecords, ListRecordsOutput};
use jacquard_common::DefaultStr;
use serde::Deserialize;
use url::Url;

use crate::app_standard_reader::search_documents::{SearchDocuments, SearchDocumentsOutput};

use crate::error::AppError;
use crate::lang::{detect_lang, repair_mojibake};

const PUBLIC_API_BASE: &str = "https://public.api.bsky.app";
const PLC_DIRECTORY_BASE: &str = "https://plc.directory";
const UFOS_API_BASE: &str = "https://ufos-api.microcosm.blue";
const PUB_SEARCH_API_BASE: &str = "https://pub-search.waow.tech/api";

pub(crate) mod xrpc;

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
    pub extracted_html: Option<String>,
    pub text_content: Option<String>,
    pub published_at: String,
    pub lang: Option<String>,
    pub tags_json: Option<String>,
    pub labels_json: Option<String>,
    pub cover_image_url: Option<String>,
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

async fn fetch_all_records(
    client: &reqwest::Client,
    pds_url: &str,
    repo: &str,
    collection: &str,
    max_pages: usize,
) -> Result<Vec<RecordEnvelope>, AppError> {
    let mut records = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..max_pages {
        let mut payload = serde_json::json!({
            "repo": repo,
            "collection": collection,
            "limit": 100,
        });
        if let Some(cursor_value) = &cursor {
            payload["cursor"] = serde_json::json!(cursor_value);
        }
        let request: ListRecords = serde_json::from_value(payload)
            .map_err(|err| AppError::Network(format!("listRecords request encode failed: {err}")))?;
        let response = xrpc::send(client, pds_url, &request, None).await?;
        let output: ListRecordsOutput = response
            .parse::<DefaultStr>()
            .map_err(|err| AppError::Network(err.to_string()))?;
        let next = output
            .cursor
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string());
        for record in output.records {
            let value = serde_json::to_value(&record.value)
                .map_err(|err| AppError::Network(format!("listRecords decode failed: {err}")))?;
            records.push(RecordEnvelope {
                uri: record.uri.to_string(),
                cid: Some(record.cid.to_string()),
                value,
            });
        }
        if next.is_none() {
            break;
        }
        cursor = next;
    }
    Ok(records)
}

#[derive(Debug)]
struct RecordEnvelope {
    uri: String,
    cid: Option<String>,
    value: serde_json::Value,
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Fetches a single record from a PDS given an `at://did/collection/rkey` URI, resolving the
/// PDS endpoint from the DID document.
async fn fetch_record_by_at_uri(
    client: &reqwest::Client,
    uri: &str,
) -> Option<serde_json::Value> {
    let mut parts = uri.strip_prefix("at://")?.splitn(3, '/');
    let did = parts.next()?;
    let collection = parts.next()?;
    let rkey = parts.next()?;
    let actor = resolve_actor(client, did).await.ok()?;
    let url = format!(
        "{}/xrpc/com.atproto.repo.getRecord?repo={}&collection={}&rkey={}",
        actor.pds_url.trim_end_matches('/'),
        urlencode(did),
        urlencode(collection),
        urlencode(rkey),
    );
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let value: serde_json::Value = response.json().await.ok()?;
    value.get("value").cloned()
}

/// A remote `app.yomi.image` companion record (retention marker for an inline article image).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RemoteImageRecord {
    pub uri: String,
    pub cid: String,
    pub blob_mime_type: Option<String>,
    pub blob_size: Option<u64>,
    pub created_at: Option<String>,
}

/// Lists `app.yomi.image` records in an actor's repository.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_image_records(
    client: &reqwest::Client,
    pds_url: &str,
    did: &str,
) -> Result<Vec<RemoteImageRecord>, AppError> {
    let records = fetch_all_records(client, pds_url, did, "app.yomi.image", 10).await?;
    let mut out = Vec::new();
    for env in records {
        let Some(cid) = env
            .value
            .get("image")
            .and_then(|i| i.get("ref"))
            .and_then(|r| r.get("$link"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        let mime = env
            .value
            .get("image")
            .and_then(|i| i.get("mimeType"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        let size = env
            .value
            .get("image")
            .and_then(|i| i.get("size"))
            .and_then(serde_json::Value::as_u64);
        let created_at = env
            .value
            .get("createdAt")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        out.push(RemoteImageRecord {
            uri: env.uri,
            cid,
            blob_mime_type: mime,
            blob_size: size,
            created_at,
        });
    }
    Ok(out)
}

/// A remote `app.yomi.reading` record merged from the active account's PDS.
#[derive(Debug, Clone)]
pub struct RemoteReadingState {
    pub document: String,
    pub read: Option<bool>,
    pub bookmarked: Option<bool>,
    pub scroll: Option<f64>,
}

/// Lists `app.yomi.reading` records in an actor's repository.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_reading_records(
    client: &reqwest::Client,
    pds_url: &str,
    did: &str,
) -> Result<Vec<RemoteReadingState>, AppError> {
    let records = fetch_all_records(client, pds_url, did, "app.yomi.reading", 20).await?;
    let mut out = Vec::new();
    for env in records {
        let Some(document) = env
            .value
            .get("document")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        out.push(RemoteReadingState {
            document,
            read: env.value.get("read").and_then(serde_json::Value::as_bool),
            bookmarked: env
                .value
                .get("bookmarked")
                .and_then(serde_json::Value::as_bool),
            scroll: env.value.get("scroll").and_then(serde_json::Value::as_f64),
        });
    }
    Ok(out)
}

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
        let request: ResolveHandle =
            serde_json::from_value(serde_json::json!({ "handle": trimmed }))
                .map_err(|err| AppError::Network(format!("resolveHandle encode failed: {err}")))?;
        let response = xrpc::send(client, PUBLIC_API_BASE, &request, None).await?;
        let output = response
            .parse::<DefaultStr>()
            .map_err(|err| AppError::Network(err.to_string()))?;
        (output.did.to_string(), Some(trimmed.to_string()))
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
            extracted_html: None,
            text_content: None,
            published_at: item.created_at,
            lang,
            tags_json: None,
            labels_json: None,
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
    let request: SearchDocuments = serde_json::from_value(serde_json::json!({
        "q": trimmed,
        "limit": limit,
    }))
    .map_err(|err| AppError::Network(format!("searchDocuments encode failed: {err}")))?;
    let response = xrpc::send(
        client,
        "https://standard-reader.app",
        &request,
        None,
    )
    .await?;
    let output: SearchDocumentsOutput = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for item in output.items {
        let title = repair_mojibake(&item.title.to_string());
        let description = item.description.as_deref().map(repair_mojibake);
        let canonical_url = item.canonical_url.as_ref().map(|v| v.as_str().to_string());
        let source_domain = canonical_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));
        let lang_source = description.as_deref().unwrap_or(&title);
        let lang = detect_lang(lang_source);
        let tags_json = item.tags.and_then(|t| serde_json::to_string(&t).ok());
        let publication_uri = item.publication_uri.as_ref().map(ToString::to_string);
        let site_ref = publication_uri
            .clone()
            .or_else(|| canonical_url.clone())
            .unwrap_or_else(|| item.did.to_string());

        out.push(RemoteDocument {
            uri: item.uri.to_string(),
            cid: None,
            author_did: item.did.to_string(),
            author_handle: item.publication_owner_handle.map(|v| v.to_string()),
            site_ref,
            source_domain,
            title,
            path: item.path.map(|v| v.to_string()),
            canonical_url,
            description,
            content_type: None,
            content_json: None,
            extracted_html: None,
            text_content: None,
            published_at: item.published_at.to_string(),
            lang,
            tags_json,
            labels_json: None,
            cover_image_url: item.cover_image_url.as_ref().map(|v| v.as_str().to_string()),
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
        let labels_json = entry
            .record
            .get("labels")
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
            extracted_html: None,
            text_content,
            published_at: published_at.to_string(),
            lang,
            tags_json,
            labels_json,
            cover_image_url: None,
        });
    }

    Ok(out)
}

/// Fetches the author's `site.mochott.profile` and maps it to a synthetic `RemotePublication`
/// so Mochott blogs appear in publication lists and follow scoping.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_mochott_publication(
    client: &reqwest::Client,
    actor: &ResolvedActor,
) -> Result<Option<RemotePublication>, AppError> {
    let profiles = fetch_all_records(client, &actor.pds_url, &actor.did, "site.mochott.profile", 2)
        .await?;
    let profile = profiles.iter().find(|p| {
        p.uri
            .rsplit('/')
            .next()
            .is_some_and(|rkey| rkey == "self")
    });
    let Some(profile) = profile else {
        return Ok(None);
    };
    let url = profile
        .value
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if url.is_empty() {
        return Ok(None);
    }
    let name = profile
        .value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&url)
        .to_string();
    let description = profile
        .value
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(Some(RemotePublication {
        uri: profile.uri.clone(),
        author_did: actor.did.clone(),
        url,
        name,
        description,
        show_in_discover: Some(true),
    }))
}

/// Fetches `site.mochott.article` records for the resolved actor, converting their TipTap
/// content to HTML/text and mapping them to the shared [`RemoteDocument`] shape.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the XRPC call fails.
pub async fn list_mochott_articles(
    client: &reqwest::Client,
    actor: &ResolvedActor,
) -> Result<Vec<RemoteDocument>, AppError> {
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.mochott.article",
        10,
    )
    .await?;
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let (profile_uri, profile_url) = {
        let profiles = fetch_all_records(
            client,
            &actor.pds_url,
            &actor.did,
            "site.mochott.profile",
            2,
        )
        .await?;
        let uri = profiles.first().map(|p| p.uri.clone());
        let url = profiles
            .iter()
            .find_map(|p| p.value.get("url").and_then(|v| v.as_str()).map(str::to_string));
        (uri, url)
    };
    let base_url = profile_url.unwrap_or_default();

    let mut out = Vec::new();
    for env in records {
        let title = env
            .value
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if title.trim().is_empty() {
            continue;
        }
        let published_at = env
            .value
            .get("createdAt")
            .and_then(|v| v.as_str())
            .or_else(|| env.value.get("updatedAt").and_then(|v| v.as_str()))
            .unwrap_or_default()
            .to_string();
        if published_at.is_empty() {
            continue;
        }
        let slug = env
            .value
            .get("slug")
            .and_then(|v| v.as_str())
            .map(str::to_string);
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
        let content = env.value.get("content").cloned().unwrap_or(serde_json::Value::Null);
        let extracted_html = crate::mochott::render_tiptap_html(&content, &actor.pds_url, &actor.did, &base_url);
        let text_content = env
            .value
            .get("textContent")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| crate::mochott::tiptap_plain_text(&content));
        let tags_json = env.value.get("tags").map(std::string::ToString::to_string);
        let labels_json = None;

        let canonical_url = if !base_url.is_empty() {
            let suffix = match (&slug, &path) {
                (Some(s), _) if !s.is_empty() => format!("/{s}"),
                (_, Some(p)) if !p.is_empty() => p.clone(),
                _ => String::new(),
            };
            Some(format!("{}{}", base_url.trim_end_matches('/'), suffix))
        } else {
            None
        };
        let source_domain = canonical_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string));
        let site_ref = profile_uri
            .clone()
            .unwrap_or_else(|| format!("at://{}/site.mochott.profile/self", actor.did));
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
        let lang_source = description
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&text_content);
        let lang = detect_lang(lang_source);

        out.push(RemoteDocument {
            uri: env.uri,
            cid: env.cid,
            author_did: actor.did.clone(),
            author_handle: actor.handle.clone(),
            site_ref,
            source_domain,
            title: repair_mojibake(&title),
            path,
            canonical_url,
            description,
            content_type: Some("site.mochott.article".to_string()),
            content_json: Some(content.to_string()),
            extracted_html: Some(extracted_html),
            text_content: Some(text_content),
            published_at,
            lang,
            tags_json,
            labels_json,
            cover_image_url,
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
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.standard.publication",
        5,
    )
    .await?;

    let mut out = Vec::new();
    for env in records {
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
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.standard.document",
        10,
    )
    .await?;

    let mut out = Vec::new();
    for env in records {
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
        let mut extracted_html = content_val
            .and_then(|c| crate::richcontent::render_standard_content(c, &actor.pds_url, &actor.did));
        // GreenGale documents keep their body in a separate `app.greengale.document` record
        // referenced through `content.uri` (a `#contentRef`).
        if extracted_html.is_none() {
            if let Some(uri) = content_val
                .filter(|c| {
                    c.get("$type").and_then(serde_json::Value::as_str)
                        == Some("app.greengale.document#contentRef")
                })
                .and_then(|c| c.get("uri"))
                .and_then(serde_json::Value::as_str)
            {
                if let Some(record) = fetch_record_by_at_uri(client, uri).await {
                    if let Some(markdown) = record.get("content").and_then(serde_json::Value::as_str) {
                        extracted_html = Some(crate::richcontent::render_markdown_text(markdown));
                    }
                }
            }
        }
        let tags_json = env.value.get("tags").map(std::string::ToString::to_string);
        let labels_json = env.value.get("labels").map(std::string::ToString::to_string);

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
            extracted_html,
            text_content,
            published_at: published_at.to_string(),
            lang,
            tags_json,
            labels_json,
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
    let records = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.standard.graph.subscription",
        5,
    )
    .await?;

    let mut out = Vec::new();
    for env in records {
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

/// Lists WhiteWind blog entries for an actor (for importing drafts).
///
/// # Errors
///
/// Returns [`AppError::Network`] if identity resolution or the XRPC call fails.
pub async fn list_whitewind_entries(
    client: &reqwest::Client,
    handle_or_did: &str,
) -> Result<Vec<(String, String, String)>, AppError> {
    let actor = resolve_actor(client, handle_or_did).await?;
    let records =
        fetch_all_records(client, &actor.pds_url, &actor.did, "com.whtwnd.blog.entry", 5).await?;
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
            let record: jacquard_api::app_bsky::feed::post::Post = serde_json::from_value(
                serde_json::to_value(&item.post.record).ok()?,
            )
            .ok()?;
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

