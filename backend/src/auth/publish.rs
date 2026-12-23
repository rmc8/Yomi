use serde::{Deserialize, Serialize};

use super::{extract_rkey, AuthClient, UploadedImage};
use crate::error::AppError;

/// Synthetic `site_uri` sent by the UI for website-less loose documents.
pub const PDS_ONLY_SITE_URI: &str = "pds-only";
/// Base URL written to `site.standard.document.site` for loose documents.
pub const PDS_ONLY_SITE_URL: &str = "https://yomi.rmc-8.com";

/// Request payload for creating a `site.standard.publication` record on a PDS.
#[derive(Debug, Clone, Deserialize)]
pub struct CreatePublicationInput {
    pub url: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// Creates a `site.standard.publication` record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the URL or name is invalid, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn create_publication(
    auth: &AuthClient,
    input: &CreatePublicationInput,
) -> Result<PublishDocumentResult, AppError> {
    let url = input.url.trim().trim_end_matches('/');
    let parsed = url::Url::parse(url)
        .map_err(|err| AppError::InvalidInput(format!("invalid publication url: {err}")))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(AppError::InvalidInput(
            "publication url must be http(s)".to_string(),
        ));
    }
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput(
            "publication name is required".to_string(),
        ));
    }
    let mut record = serde_json::json!({
        "$type": "site.standard.publication",
        "url": url,
        "name": name,
        "preferences": { "showInDiscover": true },
    });
    if let Some(description) = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        record["description"] = serde_json::json!(description);
    }
    auth.create_record("site.standard.publication", record)
        .await
}

/// Request payload for publishing a `site.standard.document` record to a PDS.
#[derive(Debug, Clone, Deserialize)]
pub struct PublishDocumentInput {
    pub title: String,
    pub slug: Option<String>,
    pub body_markdown: String,
    pub tags: Vec<String>,
    pub site_uri: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub scheduled_at: Option<String>,
    #[serde(default)]
    pub cover_image: Option<serde_json::Value>,
    #[serde(default)]
    pub remove_cover_image: bool,
    /// Also publish/update a `site.mochott.article` mirror (requires a `site.mochott.profile`).
    #[serde(default)]
    pub mirror_mochott: bool,
}

/// Parses an RFC3339 timestamp and normalizes it to UTC, or returns `None` if empty/invalid.
pub fn normalize_public_timestamp(raw: &str) -> Result<Option<String>, AppError> {
    normalize_scheduled_at(Some(raw))
}

fn normalize_scheduled_at(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed = chrono::DateTime::parse_from_rfc3339(trimmed).map_err(|err| {
        AppError::InvalidInput(crate::i18n::tf(
            "error.invalid_scheduled_at",
            &[("detail", &err.to_string())],
        ))
    })?;
    Ok(Some(
        parsed
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    ))
}

fn build_document_record(
    input: &PublishDocumentInput,
    published_at: &str,
    existing: Option<&serde_json::Value>,
) -> Result<serde_json::Value, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.title_required",
            &[],
        )));
    }
    let mut record = match existing {
        Some(value) if value.is_object() => value.clone(),
        Some(_) => {
            return Err(AppError::InvalidInput(crate::i18n::tf(
                "error.invalid_record",
                &[],
            )));
        }
        None => serde_json::json!({}),
    };

    if let Some(content_type) = record
        .get("content")
        .and_then(|c| c.get("$type"))
        .and_then(serde_json::Value::as_str)
    {
        if content_type != "at.markpub.markdown" {
            return Err(AppError::InvalidInput(crate::i18n::tf(
                "error.unsupported_content",
                &[("type", content_type)],
            )));
        }
    }

    let site = input
        .site_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s == PDS_ONLY_SITE_URI {
                PDS_ONLY_SITE_URL.to_string()
            } else {
                s.to_string()
            }
        })
        .or_else(|| {
            record
                .get("site")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
        .ok_or_else(|| AppError::InvalidInput(crate::i18n::tf("error.site_required", &[])))?;

    let Some(obj) = record.as_object_mut() else {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.invalid_record",
            &[],
        )));
    };

    obj.insert(
        "$type".to_string(),
        serde_json::json!("site.standard.document"),
    );
    obj.insert("title".to_string(), serde_json::json!(title));
    obj.insert("site".to_string(), serde_json::json!(site));
    obj.insert(
        "textContent".to_string(),
        serde_json::json!(input.body_markdown),
    );
    obj.insert(
        "content".to_string(),
        serde_json::json!({
            "$type": "at.markpub.markdown",
            "flavor": "gfm",
            "text": {
                "$type": "at.markpub.text",
                "markdown": input.body_markdown
            }
        }),
    );
    obj.insert("publishedAt".to_string(), serde_json::json!(published_at));

    if input.tags.is_empty() {
        obj.remove("tags");
    } else {
        obj.insert("tags".to_string(), serde_json::json!(input.tags));
    }

    if let Some(slug) = input.slug.as_deref() {
        let trimmed = slug.trim().trim_start_matches('/');
        if trimmed.is_empty() {
            obj.remove("path");
        } else {
            obj.insert("path".to_string(), serde_json::json!(format!("/{trimmed}")));
        }
    }

    if let Some(description) = input.description.as_deref() {
        let trimmed = description.trim();
        if trimmed.is_empty() {
            obj.remove("description");
        } else {
            obj.insert("description".to_string(), serde_json::json!(trimmed));
        }
    }

    if input.remove_cover_image {
        obj.remove("coverImage");
    } else if let Some(blob) = &input.cover_image {
        obj.insert("coverImage".to_string(), blob.clone());
    }

    Ok(record)
}

/// Response returned after publishing a `site.standard.document` record.
#[derive(Debug, Clone, Serialize)]
pub struct PublishDocumentResult {
    pub uri: String,
    pub cid: String,
    /// `site.mochott.article` mirror URI when the publish requested/created one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mochott_uri: Option<String>,
}

/// Publishes a `site.standard.document` record to the active account's PDS using
/// `com.atproto.repo.createRecord` with `at.markpub.markdown` content.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request or cannot be reached.
pub async fn publish_document(
    auth: &AuthClient,
    input: &PublishDocumentInput,
) -> Result<PublishDocumentResult, AppError> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let published_at = normalize_scheduled_at(input.scheduled_at.as_deref())?.unwrap_or(now);
    let record = build_document_record(input, &published_at, None)?;
    auth.create_record("site.standard.document", record).await
}

/// Uploads a blob (cover image) to the active account's PDS via
/// `com.atproto.repo.uploadBlob`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the payload is empty or too large, or
/// [`AppError::Network`] if the PDS rejects the upload.
pub async fn upload_blob(
    auth: &AuthClient,
    bytes: Vec<u8>,
    mime_type: &str,
) -> Result<serde_json::Value, AppError> {
    if bytes.is_empty() {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.empty_image",
            &[],
        )));
    }
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.image_too_large_5mb",
            &[],
        )));
    }
    auth.upload_blob(bytes, mime_type).await
}

/// Uploads an inline article image to the active account's PDS and creates an
/// `app.yomi.image` companion record so the blob is retained and publicly fetchable.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the payload is empty, not an image, or too large,
/// or [`AppError::Network`] if the PDS rejects the upload or record creation.
pub async fn upload_article_image(
    auth: &AuthClient,
    bytes: Vec<u8>,
    mime_type: &str,
) -> Result<UploadedImage, AppError> {
    if bytes.is_empty() {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.empty_image",
            &[],
        )));
    }
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.image_too_large_5mb",
            &[],
        )));
    }
    if !mime_type.starts_with("image/") {
        return Err(AppError::InvalidInput(
            "uploaded file must be an image".to_string(),
        ));
    }
    let blob = auth.upload_blob(bytes, mime_type).await?;
    let cid = blob
        .get("ref")
        .and_then(|r| r.get("$link"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| AppError::Network("uploadBlob response missing cid".to_string()))?;
    let record = crate::atproto::ImageRecord::new(
        blob.clone(),
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    );
    record.validate()?;
    let value = serde_json::to_value(&record)
        .map_err(|err| AppError::Network(format!("image record encode failed: {err}")))?;
    let created = auth
        .create_record(crate::atproto::IMAGE_COLLECTION, value)
        .await?;
    let url = format!(
        "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={cid}",
        auth.pds_url().trim_end_matches('/'),
        auth.did()
    );
    Ok(UploadedImage {
        url,
        blob,
        record_uri: created.uri,
    })
}

/// Updates an existing `site.standard.document` record on the active account's PDS via
/// `com.atproto.repo.putRecord`.
///
/// Existing metadata (unknown fields, `publishedAt`, `coverImage`, etc.) is preserved.
/// Records whose `content.$type` is not `at.markpub.markdown` are rejected.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` does not contain a valid rkey or the record is
/// not editable, or [`AppError::Network`] if the PDS rejects the request.
pub async fn update_document(
    auth: &AuthClient,
    uri: &str,
    input: &PublishDocumentInput,
) -> Result<PublishDocumentResult, AppError> {
    let rkey = extract_rkey(uri)?;
    let existing = auth.get_record("site.standard.document", rkey).await?;
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let scheduled = normalize_scheduled_at(input.scheduled_at.as_deref())?;
    let published_at = scheduled
        .or_else(|| {
            existing
                .get("publishedAt")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or(now);
    let record = build_document_record(input, &published_at, Some(&existing))?;
    auth.put_record("site.standard.document", rkey, record)
        .await
}

/// Deletes a `site.standard.document` record from the active account's PDS via
/// `com.atproto.repo.deleteRecord`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` does not contain a valid rkey, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_document(auth: &AuthClient, uri: &str) -> Result<(), AppError> {
    let rkey = extract_rkey(uri)?;
    auth.delete_record("site.standard.document", rkey).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> PublishDocumentInput {
        PublishDocumentInput {
            title: "テスト記事".to_string(),
            slug: Some("test-post".to_string()),
            body_markdown: "# 見出し\n\n本文".to_string(),
            tags: vec!["diary".to_string()],
            site_uri: Some("at://did:plc:test/site.standard.publication/pub1".to_string()),
            description: Some("要約".to_string()),
            scheduled_at: None,
            cover_image: None,
            remove_cover_image: false,
            mirror_mochott: false,
        }
    }

    #[test]
    fn build_document_record_should_use_markpub_markdown_shape() -> Result<(), AppError> {
        let input = sample_input();
        let record = build_document_record(&input, "2026-01-01T00:00:00.000Z", None)?;
        assert_eq!(record["$type"], "site.standard.document");
        assert_eq!(
            record["site"],
            "at://did:plc:test/site.standard.publication/pub1"
        );
        assert_eq!(record["content"]["$type"], "at.markpub.markdown");
        assert_eq!(record["content"]["flavor"], "gfm");
        assert_eq!(record["content"]["text"]["$type"], "at.markpub.text");
        assert_eq!(record["content"]["text"]["markdown"], "# 見出し\n\n本文");
        assert_eq!(record["textContent"], "# 見出し\n\n本文");
        assert_eq!(record["path"], "/test-post");
        assert_eq!(record["description"], "要約");
        assert_eq!(record["publishedAt"], "2026-01-01T00:00:00.000Z");
        Ok(())
    }

    #[test]
    fn build_document_record_should_map_pds_only_to_loose_site_url() -> Result<(), AppError> {
        let mut input = sample_input();
        input.site_uri = Some(PDS_ONLY_SITE_URI.to_string());
        let record = build_document_record(&input, "2026-01-01T00:00:00.000Z", None)?;
        assert_eq!(record["site"], PDS_ONLY_SITE_URL);
        Ok(())
    }

    #[test]
    fn build_document_record_should_require_site() -> Result<(), AppError> {
        let mut input = sample_input();
        input.site_uri = None;
        let err = build_document_record(&input, "2026-01-01T00:00:00.000Z", None)
            .expect_err("site is required");
        assert!(matches!(err, AppError::InvalidInput(_)));
        Ok(())
    }

    #[test]
    fn build_document_record_should_preserve_existing_fields_on_update() -> Result<(), AppError> {
        let existing = serde_json::json!({
            "$type": "site.standard.document",
            "site": "at://did:plc:test/site.standard.publication/pub1",
            "title": "旧タイトル",
            "path": "/old-path",
            "publishedAt": "2025-05-05T00:00:00.000Z",
            "coverImage": { "$type": "blob", "ref": { "$link": "bafycover" }, "mimeType": "image/jpeg", "size": 10 },
            "bskyPostRef": { "uri": "at://did:plc:test/app.bsky.feed.post/abc", "cid": "bafypost" },
            "labels": [{ "val": "nsfw" }],
            "content": {
                "$type": "at.markpub.markdown",
                "flavor": "gfm",
                "text": { "$type": "at.markpub.text", "markdown": "old" }
            }
        });
        let mut input = sample_input();
        input.description = None;
        input.slug = None;
        let record = build_document_record(&input, "2025-05-05T00:00:00.000Z", Some(&existing))?;
        assert_eq!(record["publishedAt"], "2025-05-05T00:00:00.000Z");
        assert_eq!(record["coverImage"]["ref"]["$link"], "bafycover");
        assert_eq!(
            record["bskyPostRef"]["uri"],
            "at://did:plc:test/app.bsky.feed.post/abc"
        );
        assert_eq!(record["labels"][0]["val"], "nsfw");
        assert_eq!(record["path"], "/old-path");
        Ok(())
    }

    #[test]
    fn build_document_record_should_reject_unsupported_content_type() -> Result<(), AppError> {
        let existing = serde_json::json!({
            "$type": "site.standard.document",
            "site": "at://did:plc:test/site.standard.publication/pub1",
            "publishedAt": "2025-05-05T00:00:00.000Z",
            "content": { "$type": "pub.leaflet.content", "pages": [] }
        });
        let input = sample_input();
        let err = build_document_record(&input, "2025-05-05T00:00:00.000Z", Some(&existing))
            .expect_err("unsupported content must be rejected");
        assert!(matches!(err, AppError::InvalidInput(_)));
        Ok(())
    }

    #[test]
    fn normalize_scheduled_at_should_parse_and_convert_to_utc() -> Result<(), AppError> {
        let parsed =
            normalize_scheduled_at(Some("2026-12-24T09:00:00+09:00"))?.expect("valid datetime");
        assert_eq!(parsed, "2026-12-24T00:00:00.000Z");
        assert!(normalize_scheduled_at(Some("not-a-date")).is_err());
        Ok(())
    }
}
