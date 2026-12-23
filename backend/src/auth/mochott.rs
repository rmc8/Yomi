use super::{extract_rkey, AuthClient, PublishDocumentInput, PublishDocumentResult};
use crate::error::AppError;

/// Returns true if the active account has a `site.mochott.profile/self` record, which Mochott
/// requires before an article can reference it.
///
/// # Errors
///
/// Returns [`AppError::Network`] on an unexpected PDS failure other than "record not found".
pub async fn has_mochott_profile(auth: &AuthClient) -> bool {
    auth.get_record("site.mochott.profile", "self")
        .await
        .is_ok()
}

fn build_mochott_article(
    input: &PublishDocumentInput,
    created_at: &str,
    path_suffix: Option<&str>,
    existing: Option<&serde_json::Value>,
) -> serde_json::Value {
    let mut record = match existing {
        Some(value) if value.is_object() => value.clone(),
        _ => serde_json::json!({}),
    };
    let update = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let Some(obj) = record.as_object_mut() else {
        return record;
    };
    obj.insert(
        "$type".to_string(),
        serde_json::json!("site.mochott.article"),
    );
    obj.insert("title".to_string(), serde_json::json!(input.title.trim()));
    obj.insert(
        "content".to_string(),
        crate::mochott::markdown_to_tiptap(&input.body_markdown),
    );
    let plain =
        crate::mochott::tiptap_plain_text(obj.get("content").unwrap_or(&serde_json::Value::Null));
    obj.insert("textContent".to_string(), serde_json::json!(plain));
    if let Some(slug) = input
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        obj.insert("slug".to_string(), serde_json::json!(slug));
        obj.insert("path".to_string(), serde_json::json!(format!("/{slug}")));
    } else if let Some(p) = path_suffix {
        obj.insert("path".to_string(), serde_json::json!(format!("/{p}")));
    }
    obj.insert("createdAt".to_string(), serde_json::json!(created_at));
    obj.insert("updatedAt".to_string(), serde_json::json!(update));
    if input.tags.is_empty() {
        obj.remove("tags");
    } else {
        obj.insert("tags".to_string(), serde_json::json!(input.tags));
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
    record
}

async fn create_mochott_article(
    auth: &AuthClient,
    input: &PublishDocumentInput,
    created_at: &str,
) -> Result<PublishDocumentResult, AppError> {
    let mut record = build_mochott_article(input, created_at, None, None);
    let did = auth.did();
    if let Some(obj) = record.as_object_mut() {
        obj.insert(
            "profile".to_string(),
            serde_json::json!(format!("at://{did}/site.mochott.profile/self")),
        );
    }
    let created = auth.create_record("site.mochott.article", record).await?;
    let rkey = extract_rkey(&created.uri)?;
    if input
        .slug
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        // Mochott expects `path` to point at the record's rkey when no slug is given.
        let mut updated = build_mochott_article(input, created_at, Some(rkey), None);
        if let Some(obj) = updated.as_object_mut() {
            obj.insert(
                "profile".to_string(),
                serde_json::json!(format!("at://{did}/site.mochott.profile/self")),
            );
        }
        if let Ok(res) = auth.put_record("site.mochott.article", rkey, updated).await {
            return Ok(res);
        }
    }
    Ok(created)
}

/// Creates a `site.mochott.article` mirror record for the published document.
///
/// Returns `Ok(None)` when the account has no Mochott profile.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the record creation.
pub async fn publish_mochott_mirror(
    auth: &AuthClient,
    input: &PublishDocumentInput,
    created_at: &str,
) -> Result<Option<PublishDocumentResult>, AppError> {
    if !has_mochott_profile(auth).await {
        return Ok(None);
    }
    Ok(Some(create_mochott_article(auth, input, created_at).await?))
}

/// Creates a `site.mochott.article` record directly (Mochott delivery mode).
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the account has no Mochott profile, or
/// [`AppError::Network`] if the PDS rejects the record creation.
pub async fn publish_mochott_article(
    auth: &AuthClient,
    input: &PublishDocumentInput,
    created_at: &str,
) -> Result<PublishDocumentResult, AppError> {
    if !has_mochott_profile(auth).await {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.mochott_profile_required",
            &[],
        )));
    }
    create_mochott_article(auth, input, created_at).await
}

/// Updates an existing `site.mochott.article` mirror record.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the record update.
pub async fn update_mochott_mirror(
    auth: &AuthClient,
    mirror_uri: &str,
    input: &PublishDocumentInput,
) -> Result<PublishDocumentResult, AppError> {
    let rkey = extract_rkey(mirror_uri)?;
    let existing = auth.get_record("site.mochott.article", rkey).await.ok();
    let existing_value = existing.as_ref().and_then(|v| v.get("value")).cloned();
    let created_at = existing_value
        .as_ref()
        .and_then(|v| v.get("createdAt"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| "")
        .to_string();
    let created_at = if created_at.is_empty() {
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    } else {
        created_at
    };
    let mut record = build_mochott_article(input, &created_at, Some(rkey), existing_value.as_ref());
    let did = auth.did();
    if let Some(obj) = record.as_object_mut() {
        obj.insert(
            "profile".to_string(),
            serde_json::json!(format!("at://{did}/site.mochott.profile/self")),
        );
    }
    auth.put_record("site.mochott.article", rkey, record).await
}

/// Deletes a `site.mochott.article` mirror record.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_mochott_mirror(auth: &AuthClient, mirror_uri: &str) -> Result<(), AppError> {
    let rkey = extract_rkey(mirror_uri)?;
    auth.delete_record("site.mochott.article", rkey).await
}
