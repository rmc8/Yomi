use jacquard_api::com_atproto::repo::list_records::{ListRecords, ListRecordsOutput};
use jacquard_common::DefaultStr;
use serde::Deserialize;
use url::Url;

use crate::error::AppError;

mod actor;
mod documents;
mod identity;
mod records;
mod search;
mod yomi;

pub(crate) mod xrpc;

pub use actor::{
    get_actor_profile, get_actor_profiles, get_author_posts, list_whitewind_entries,
    search_actors, ActorProfile, ActorSearchResult, BskyPost,
};
pub use documents::{
    list_documents, list_mochott_articles, list_mochott_publication, list_publications,
};
pub use identity::resolve_actor;
pub use records::{
    list_image_records, list_reading_records, list_subscriptions, RemoteImageRecord,
    RemoteReadingState, RemoteSubscription,
};
pub use search::{
    fetch_discover_documents, search_pub_search_documents, search_standard_reader_documents,
};
pub use yomi::{
    bps_to_scroll, reading_scroll_from_value, scroll_to_bps, ImageRecord, ReadingRecord,
    IMAGE_COLLECTION, READING_COLLECTION, SCROLL_BPS_MAX,
};

const PUBLIC_API_BASE: &str = "https://public.api.bsky.app";
const PLC_DIRECTORY_BASE: &str = "https://plc.directory";
const UFOS_API_BASE: &str = "https://ufos-api.microcosm.blue";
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
    #[serde(rename = "alsoKnownAs", default)]
    also_known_as: Vec<String>,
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
        let request: ListRecords = serde_json::from_value(payload).map_err(|err| {
            AppError::Network(format!("listRecords request encode failed: {err}"))
        })?;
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
async fn fetch_record_by_at_uri(client: &reqwest::Client, uri: &str) -> Option<serde_json::Value> {
    let mut parts = uri.strip_prefix("at://")?.splitn(3, '/');
    let did = parts.next()?;
    let collection = parts.next()?;
    let rkey = parts.next()?;
    let actor = identity::resolve_actor(client, did).await.ok()?;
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

fn extract_markpub_markdown(content_val: Option<&serde_json::Value>) -> Option<String> {
    content_val
        .filter(|c| c.get("$type").and_then(|t| t.as_str()) == Some("at.markpub.markdown"))
        .and_then(|c| c.get("text"))
        .and_then(|t| t.get("markdown"))
        .and_then(|m| m.as_str())
        .map(str::to_string)
}

fn host_of(url: &str) -> Option<String> {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
}

fn canonical_url(base: Option<&str>, path: Option<&str>) -> Option<String> {
    match (base, path) {
        (Some(base), Some(p)) => Some(format!("{}{}", base.trim_end_matches('/'), p)),
        (Some(base), None) => Some(base.to_string()),
        _ => None,
    }
}

fn blob_url(pds_url: &str, did: &str, cid: &str) -> String {
    format!(
        "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={cid}",
        pds_url.trim_end_matches('/'),
        did
    )
}
