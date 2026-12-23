use crate::error::AppError;
use crate::lang::{detect_lang, repair_mojibake};

use super::{
    blob_url, canonical_url, extract_markpub_markdown, fetch_all_records, fetch_record_by_at_uri,
    host_of, RecordEnvelope, RemoteDocument, RemotePublication, ResolvedActor,
};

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
    let profiles = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.mochott.profile",
        2,
    )
    .await?;
    let profile = profiles
        .iter()
        .find(|p| p.uri.rsplit('/').next().is_some_and(|rkey| rkey == "self"));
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
    let (profile_uri, profile_url) = fetch_mochott_profile_refs(client, actor).await?;
    let base_url = profile_url.unwrap_or_default();

    Ok(records
        .into_iter()
        .filter_map(|env| mochott_article_document(env, actor, profile_uri.as_deref(), &base_url))
        .collect())
}

async fn fetch_mochott_profile_refs(
    client: &reqwest::Client,
    actor: &ResolvedActor,
) -> Result<(Option<String>, Option<String>), AppError> {
    let profiles = fetch_all_records(
        client,
        &actor.pds_url,
        &actor.did,
        "site.mochott.profile",
        2,
    )
    .await?;
    let profile = profiles
        .iter()
        .find(|p| p.uri.rsplit('/').next().is_some_and(|rkey| rkey == "self"))
        .or_else(|| profiles.first());
    let uri = profile.map(|p| p.uri.clone());
    let url = profile
        .and_then(|p| {
            p.value
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            profiles.iter().find_map(|p| {
                p.value
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
        });
    Ok((uri, url))
}

fn mochott_article_document(
    env: RecordEnvelope,
    actor: &ResolvedActor,
    profile_uri: Option<&str>,
    base_url: &str,
) -> Option<RemoteDocument> {
    let title = env
        .value
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if title.trim().is_empty() {
        return None;
    }
    let published_at = env
        .value
        .get("createdAt")
        .and_then(|v| v.as_str())
        .or_else(|| env.value.get("updatedAt").and_then(|v| v.as_str()))
        .unwrap_or_default()
        .to_string();
    if published_at.is_empty() {
        return None;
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
    let content = env
        .value
        .get("content")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let extracted_html =
        crate::mochott::render_tiptap_html(&content, &actor.pds_url, &actor.did, base_url);
    let text_content = env
        .value
        .get("textContent")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| crate::mochott::tiptap_plain_text(&content));
    let tags_json = env.value.get("tags").map(std::string::ToString::to_string);
    let canonical_url = if base_url.is_empty() {
        None
    } else {
        let suffix = match (&slug, &path) {
            (Some(s), _) if !s.is_empty() => format!("/{s}"),
            (_, Some(p)) if !p.is_empty() => p.clone(),
            _ => String::new(),
        };
        Some(format!("{}{}", base_url.trim_end_matches('/'), suffix))
    };
    let source_domain = canonical_url.as_deref().and_then(host_of);
    let site_ref = profile_uri
        .map(str::to_string)
        .unwrap_or_else(|| format!("at://{}/site.mochott.profile/self", actor.did));
    let cover_image_url = env
        .value
        .get("coverImage")
        .and_then(|c| c.get("ref"))
        .and_then(|r| r.get("$link"))
        .and_then(|l| l.as_str())
        .map(|cid| blob_url(&actor.pds_url, &actor.did, cid));
    let lang_source = description
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&text_content);
    let lang = detect_lang(lang_source);

    Some(RemoteDocument {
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
        labels_json: None,
        cover_image_url,
    })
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
        let mut extracted_html = content_val.and_then(|c| {
            crate::richcontent::render_standard_content(c, &actor.pds_url, &actor.did)
        });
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
                    if let Some(markdown) =
                        record.get("content").and_then(serde_json::Value::as_str)
                    {
                        extracted_html = Some(crate::richcontent::render_markdown_text(markdown));
                    }
                }
            }
        }
        let tags_json = env.value.get("tags").map(std::string::ToString::to_string);
        let labels_json = env
            .value
            .get("labels")
            .map(std::string::ToString::to_string);

        let base_url = if site_ref.starts_with("http://") || site_ref.starts_with("https://") {
            Some(site_ref.to_string())
        } else {
            publications
                .iter()
                .find(|p| p.uri == site_ref)
                .map(|p| p.url.clone())
        };
        let canonical_url = canonical_url(base_url.as_deref(), path.as_deref());
        let source_domain = canonical_url.as_deref().and_then(host_of);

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
            .map(|cid| blob_url(&actor.pds_url, &actor.did, cid));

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
