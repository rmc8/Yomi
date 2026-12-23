pub mod oauth;
pub mod oauth_store;
pub mod session_store;

use atrium_api::agent::Agent;
use jacquard_api::com_atproto::repo::create_record::CreateRecord;
use jacquard_api::com_atproto::repo::delete_record::DeleteRecord;
use jacquard_api::com_atproto::repo::get_record::GetRecord;
use jacquard_api::com_atproto::repo::put_record::PutRecord;
use jacquard_api::com_atproto::repo::upload_blob::UploadBlob;
use jacquard_api::com_atproto::server::create_session::CreateSession;
use jacquard_common::DefaultStr;
use serde::{Deserialize, Serialize};

use crate::atproto::xrpc;
use crate::auth::oauth::YomiOAuthSession;
use crate::error::AppError;

/// Authenticated account summary exposed to the frontend (never includes tokens/passwords).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
    pub auth_type: String,
    pub is_active: bool,
}

/// Stored session payload serialized into the OS keychain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSession {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
    pub access_jwt: String,
    pub refresh_jwt: String,
}

/// Authenticated client used for repository writes (App Password or OAuth session).
pub enum AuthClient {
    /// App Password session authenticated with a bearer JWT.
    AppPassword {
        http: reqwest::Client,
        session: StoredSession,
    },
    /// OAuth 2.1 session with DPoP via atrium's agent.
    OAuth {
        did: String,
        pds_url: String,
        agent: Agent<YomiOAuthSession>,
    },
}

/// Result of uploading an inline article image and creating its retention record.
#[derive(Debug, Clone, Serialize)]
pub struct UploadedImage {
    /// Public PDS URL usable in Markdown image syntax.
    pub url: String,
    /// PDS blob reference (`$type: blob`, `ref`, `mimeType`, `size`).
    pub blob: serde_json::Value,
    /// Companion `app.yomi.image` record that keeps the blob referenced and public.
    pub record_uri: String,
}

impl AuthClient {
    /// Returns the authenticated account's DID.
    #[must_use]
    pub fn did(&self) -> &str {
        match self {
            Self::AppPassword { session, .. } => &session.did,
            Self::OAuth { did, .. } => did,
        }
    }

    /// Returns the authenticated account's PDS base URL.
    #[must_use]
    pub fn pds_url(&self) -> &str {
        match self {
            Self::AppPassword { session, .. } => &session.pds_url,
            Self::OAuth { pds_url, .. } => pds_url,
        }
    }

    async fn create_record(
        &self,
        collection: &str,
        record: serde_json::Value,
    ) -> Result<PublishDocumentResult, AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request: CreateRecord = serde_json::from_value(serde_json::json!({
                    "repo": session.did,
                    "collection": collection,
                    "record": record,
                }))
                .map_err(|err| AppError::Network(format!("createRecord encode failed: {err}")))?;
                let response =
                    xrpc::send(http, &session.pds_url, &request, Some(&session.access_jwt)).await?;
                let output = response
                    .parse::<DefaultStr>()
                    .map_err(|err| AppError::Network(err.to_string()))?;
                Ok(PublishDocumentResult {
                    uri: output.uri.to_string(),
                    cid: output.cid.to_string(),
                    mochott_uri: None,
                })
            }
            Self::OAuth { did, agent, .. } => {
                let input = serde_json::from_value(serde_json::json!({
                    "repo": did,
                    "collection": collection,
                    "record": record,
                }))
                .map_err(|err| AppError::Network(format!("oauth createRecord encode failed: {err}")))?;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .create_record(input)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth createRecord failed: {err}")))?;
                let cid = serde_json::to_value(&output.data.cid)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                Ok(PublishDocumentResult {
                    uri: output.data.uri.clone(),
                    cid,
                    mochott_uri: None,
                })
            }
        }
    }

    async fn put_record(
        &self,
        collection: &str,
        rkey: &str,
        record: serde_json::Value,
    ) -> Result<PublishDocumentResult, AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request: PutRecord = serde_json::from_value(serde_json::json!({
                    "repo": session.did,
                    "collection": collection,
                    "rkey": rkey,
                    "record": record,
                }))
                .map_err(|err| AppError::Network(format!("putRecord encode failed: {err}")))?;
                let response =
                    xrpc::send(http, &session.pds_url, &request, Some(&session.access_jwt)).await?;
                let output = response
                    .parse::<DefaultStr>()
                    .map_err(|err| AppError::Network(err.to_string()))?;
                Ok(PublishDocumentResult {
                    uri: output.uri.to_string(),
                    cid: output.cid.to_string(),
                    mochott_uri: None,
                })
            }
            Self::OAuth { did, agent, .. } => {
                let input = serde_json::from_value(serde_json::json!({
                    "repo": did,
                    "collection": collection,
                    "rkey": rkey,
                    "record": record,
                }))
                .map_err(|err| AppError::Network(format!("oauth putRecord encode failed: {err}")))?;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .put_record(input)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth putRecord failed: {err}")))?;
                let cid = serde_json::to_value(&output.data.cid)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                Ok(PublishDocumentResult {
                    uri: output.data.uri.clone(),
                    cid,
                    mochott_uri: None,
                })
            }
        }
    }

    async fn delete_record(&self, collection: &str, rkey: &str) -> Result<(), AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request: DeleteRecord = serde_json::from_value(serde_json::json!({
                    "repo": session.did,
                    "collection": collection,
                    "rkey": rkey,
                }))
                .map_err(|err| AppError::Network(format!("deleteRecord encode failed: {err}")))?;
                let response =
                    xrpc::send(http, &session.pds_url, &request, Some(&session.access_jwt)).await?;
                response
                    .parse::<DefaultStr>()
                    .map_err(|err| AppError::Network(err.to_string()))?;
                Ok(())
            }
            Self::OAuth { did, agent, .. } => {
                let input = serde_json::from_value(serde_json::json!({
                    "repo": did,
                    "collection": collection,
                    "rkey": rkey,
                }))
                .map_err(|err| AppError::Network(format!("oauth deleteRecord encode failed: {err}")))?;
                agent
                    .api
                    .com
                    .atproto
                    .repo
                    .delete_record(input)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth deleteRecord failed: {err}")))?;
                Ok(())
            }
        }
    }

    async fn get_record(&self, collection: &str, rkey: &str) -> Result<serde_json::Value, AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request: GetRecord = serde_json::from_value(serde_json::json!({
                    "repo": session.did,
                    "collection": collection,
                    "rkey": rkey,
                }))
                .map_err(|err| AppError::Network(format!("getRecord encode failed: {err}")))?;
                let response =
                    xrpc::send(http, &session.pds_url, &request, Some(&session.access_jwt)).await?;
                let output = response
                    .parse::<DefaultStr>()
                    .map_err(|err| AppError::Network(err.to_string()))?;
                serde_json::to_value(&output.value)
                    .map_err(|err| AppError::Network(format!("getRecord decode failed: {err}")))
            }
            Self::OAuth { did, agent, .. } => {
                let params = serde_json::from_value(serde_json::json!({
                    "repo": did,
                    "collection": collection,
                    "rkey": rkey,
                }))
                .map_err(|err| AppError::Network(format!("oauth getRecord encode failed: {err}")))?;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .get_record(params)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth getRecord failed: {err}")))?;
                serde_json::to_value(&output.data.value)
                    .map_err(|err| AppError::Network(format!("oauth getRecord decode failed: {err}")))
            }
        }
    }

    async fn upload_blob(
        &self,
        bytes: Vec<u8>,
        mime_type: &str,
    ) -> Result<serde_json::Value, AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request = UploadBlob {
                    body: bytes.into(),
                };
                let response = xrpc::send_with_headers(
                    http,
                    &session.pds_url,
                    &request,
                    Some(&session.access_jwt),
                    &[("content-type", mime_type)],
                )
                .await?;
                let output = response
                    .parse::<DefaultStr>()
                    .map_err(|err| AppError::Network(err.to_string()))?;
                serde_json::to_value(&output.blob)
                    .map_err(|err| AppError::Network(format!("uploadBlob decode failed: {err}")))
            }
            Self::OAuth { agent, .. } => {
                let _ = mime_type;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .upload_blob(bytes)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth uploadBlob failed: {err}")))?;
                serde_json::to_value(&output.data.blob)
                    .map_err(|err| AppError::Network(format!("oauth uploadBlob decode failed: {err}")))
            }
        }
    }
}

/// Creates a session against the actor's PDS using an App Password.
///
/// # Errors
///
/// Returns [`AppError::Network`] if identity resolution or session creation fails.
pub async fn login_with_app_password(
    client: &reqwest::Client,
    handle_or_did: &str,
    password: &str,
) -> Result<StoredSession, AppError> {
    let actor = crate::atproto::resolve_actor(client, handle_or_did).await?;
    let identifier = actor.handle.as_deref().unwrap_or(&actor.did);
    let request: CreateSession = serde_json::from_value(serde_json::json!({
        "identifier": identifier,
        "password": password,
    }))
    .map_err(|err| AppError::Network(format!("createSession encode failed: {err}")))?;
    let response = xrpc::send(client, &actor.pds_url, &request, None).await?;
    let output = response
        .parse::<DefaultStr>()
        .map_err(|err| AppError::Network(err.to_string()))?;

    Ok(StoredSession {
        did: output.did.to_string(),
        handle: output.handle.to_string(),
        pds_url: actor.pds_url,
        access_jwt: output.access_jwt.to_string(),
        refresh_jwt: output.refresh_jwt.to_string(),
    })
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
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.title_required", &[]),
        ));
    }
    let mut record = match existing {
        Some(value) if value.is_object() => value.clone(),
        Some(_) => {
            return Err(AppError::InvalidInput(
                crate::i18n::tf("error.invalid_record", &[]),
            ));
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
        .map(str::to_string)
        .or_else(|| record.get("site").and_then(serde_json::Value::as_str).map(str::to_string))
        .ok_or_else(|| {
            AppError::InvalidInput(crate::i18n::tf("error.site_required", &[]))
        })?;

    let Some(obj) = record.as_object_mut() else {
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.invalid_record", &[]),
        ));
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
    obj.insert(
        "publishedAt".to_string(),
        serde_json::json!(published_at),
    );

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
            obj.insert(
                "description".to_string(),
                serde_json::json!(trimmed),
            );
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

fn extract_rkey(uri: &str) -> Result<&str, AppError> {
    uri.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::InvalidInput(format!("invalid AT-URI: {uri}")))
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
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.empty_image", &[]),
        ));
    }
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.image_too_large_5mb", &[]),
        ));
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
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.empty_image", &[]),
        ));
    }
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(AppError::InvalidInput(
            crate::i18n::tf("error.image_too_large_5mb", &[]),
        ));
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
    let record = serde_json::json!({
        "$type": "app.yomi.image",
        "image": blob,
        "createdAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    });
    let created = auth.create_record("app.yomi.image", record).await?;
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
    auth.put_record("site.standard.document", rkey, record).await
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

/// Returns true if the active account has a `site.mochott.profile/self` record, which Mochott
/// requires before an article can reference it.
///
/// # Errors
///
/// Returns [`AppError::Network`] on an unexpected PDS failure other than "record not found".
pub async fn has_mochott_profile(auth: &AuthClient) -> bool {
    auth.get_record("site.mochott.profile", "self").await.is_ok()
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
    let plain = crate::mochott::tiptap_plain_text(
        obj.get("content").unwrap_or(&serde_json::Value::Null),
    );
    obj.insert("textContent".to_string(), serde_json::json!(plain));
    if let Some(slug) = input.slug.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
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
    if input.slug.as_deref().map(str::trim).unwrap_or("").is_empty() {
        // Mochott expects `path` to point at the record's rkey when no slug is given.
        let mut updated = build_mochott_article(input, created_at, Some(rkey), None);
        if let Some(obj) = updated.as_object_mut() {
            obj.insert(
                "profile".to_string(),
                serde_json::json!(format!("at://{did}/site.mochott.profile/self")),
            );
        }
        if let Ok(res) = auth.put_record("site.mochott.article", rkey, updated).await {
            return Ok(Some(res));
        }
    }
    Ok(Some(created))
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

/// Subscribes to a `site.standard.publication` by creating a `site.standard.graph.subscription`
/// record on the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request or cannot be reached.
pub async fn subscribe_publication(
    auth: &AuthClient,
    publication_uri: &str,
) -> Result<PublishDocumentResult, AppError> {
    let record = serde_json::json!({
        "$type": "site.standard.graph.subscription",
        "publication": publication_uri,
    });
    auth.create_record("site.standard.graph.subscription", record)
        .await
}

/// Persists one document's reading state to the active account's PDS as an `app.yomi.reading`
/// record keyed by a deterministic rkey derived from the document URI.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the record write.
pub async fn put_reading_state(
    auth: &AuthClient,
    document_uri: &str,
    read: Option<bool>,
    bookmarked: Option<bool>,
    scroll: Option<f64>,
) -> Result<PublishDocumentResult, AppError> {
    let rkey = reading_rkey(document_uri);
    let existing = auth.get_record("app.yomi.reading", &rkey).await.ok();
    let mut record = serde_json::json!({
        "$type": "app.yomi.reading",
        "document": document_uri,
        "updatedAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    });
    let obj = record
        .as_object_mut()
        .ok_or_else(|| AppError::Network("reading record is not an object".to_string()))?;
    if let Some(prev) = existing.as_ref().and_then(|v| v.get("value")) {
        if let Some(v) = prev.get("read").and_then(serde_json::Value::as_bool) {
            obj.insert("read".to_string(), serde_json::json!(v));
        }
        if let Some(v) = prev.get("bookmarked").and_then(serde_json::Value::as_bool) {
            obj.insert("bookmarked".to_string(), serde_json::json!(v));
        }
        if let Some(v) = prev.get("scroll").and_then(serde_json::Value::as_f64) {
            obj.insert("scroll".to_string(), serde_json::json!(v));
        }
    }
    if let Some(v) = read {
        obj.insert("read".to_string(), serde_json::json!(v));
    }
    if let Some(v) = bookmarked {
        obj.insert("bookmarked".to_string(), serde_json::json!(v));
    }
    if let Some(v) = scroll {
        obj.insert("scroll".to_string(), serde_json::json!(v.clamp(0.0, 1.0)));
    }
    auth.put_record("app.yomi.reading", &rkey, record).await
}

/// Removes a document's reading state record from the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_reading_state(auth: &AuthClient, document_uri: &str) -> Result<(), AppError> {
    auth.delete_record("app.yomi.reading", &reading_rkey(document_uri))
        .await
}

fn reading_rkey(document_uri: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in document_uri.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("r{hash:016x}")
}

/// Deletes an `app.yomi.image` retention record from the active account's PDS by AT URI.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` is not a valid record URI, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn delete_blob_retention_record(auth: &AuthClient, uri: &str) -> Result<(), AppError> {
    let rkey = extract_rkey(uri)?;
    auth.delete_record("app.yomi.image", rkey).await
}

/// Removes a `site.standard.graph.subscription` record from the active account's PDS.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if `uri` is not a subscription record, or
/// [`AppError::Network`] if the PDS rejects the request.
pub async fn unsubscribe_publication(auth: &AuthClient, subscription_uri: &str) -> Result<(), AppError> {
    let rkey = extract_rkey(subscription_uri)?;
    auth.delete_record("site.standard.graph.subscription", rkey)
        .await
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
        let parsed = normalize_scheduled_at(Some("2026-12-24T09:00:00+09:00"))?
            .expect("valid datetime");
        assert_eq!(parsed, "2026-12-24T00:00:00.000Z");
        assert!(normalize_scheduled_at(Some("not-a-date")).is_err());
        Ok(())
    }
}
