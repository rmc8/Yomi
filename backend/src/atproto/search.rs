use jacquard_common::DefaultStr;
use serde::Deserialize;

use crate::app_standard_reader::search_documents::{SearchDocuments, SearchDocumentsOutput};
use crate::error::AppError;
use crate::lang::{detect_lang, repair_mojibake};

use super::{
    canonical_url, extract_markpub_markdown, host_of, xrpc, RemoteDocument, PUB_SEARCH_API_BASE,
    UFOS_API_BASE,
};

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
        let source_domain = item.url.as_deref().and_then(host_of);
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
    let response = xrpc::send(client, "https://standard-reader.app", &request, None).await?;
    let output: SearchDocumentsOutput = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;

    let mut out = Vec::new();
    for item in output.items {
        let title = repair_mojibake(&item.title.to_string());
        let description = item.description.as_deref().map(repair_mojibake);
        let canonical_url = item.canonical_url.as_ref().map(|v| v.as_str().to_string());
        let source_domain = canonical_url.as_deref().and_then(host_of);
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
            cover_image_url: item
                .cover_image_url
                .as_ref()
                .map(|v| v.as_str().to_string()),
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

        let base_url = (site_ref.starts_with("http://") || site_ref.starts_with("https://"))
            .then_some(site_ref);
        let canonical_url = canonical_url(base_url, path.as_deref());
        let source_domain = canonical_url.as_deref().and_then(host_of);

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
