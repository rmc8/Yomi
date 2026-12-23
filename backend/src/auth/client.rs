use jacquard_api::com_atproto::repo::create_record::CreateRecord;
use jacquard_api::com_atproto::repo::delete_record::DeleteRecord;
use jacquard_api::com_atproto::repo::get_record::GetRecord;
use jacquard_api::com_atproto::repo::put_record::PutRecord;
use jacquard_api::com_atproto::repo::upload_blob::UploadBlob;
use jacquard_api::com_atproto::server::create_session::CreateSession;
use jacquard_common::DefaultStr;

use crate::atproto::xrpc;
use crate::error::AppError;

use super::{AuthClient, PublishDocumentResult, StoredSession};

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

    pub(super) async fn create_record(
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
                .map_err(|err| {
                    AppError::Network(format!("oauth createRecord encode failed: {err}"))
                })?;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .create_record(input)
                    .await
                    .map_err(|err| {
                        AppError::Network(format!("oauth createRecord failed: {err}"))
                    })?;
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

    pub(super) async fn put_record(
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
                .map_err(|err| {
                    AppError::Network(format!("oauth putRecord encode failed: {err}"))
                })?;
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

    pub(super) async fn delete_record(&self, collection: &str, rkey: &str) -> Result<(), AppError> {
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
                .map_err(|err| {
                    AppError::Network(format!("oauth deleteRecord encode failed: {err}"))
                })?;
                agent
                    .api
                    .com
                    .atproto
                    .repo
                    .delete_record(input)
                    .await
                    .map_err(|err| {
                        AppError::Network(format!("oauth deleteRecord failed: {err}"))
                    })?;
                Ok(())
            }
        }
    }

    pub(super) async fn get_record(
        &self,
        collection: &str,
        rkey: &str,
    ) -> Result<serde_json::Value, AppError> {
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
                .map_err(|err| {
                    AppError::Network(format!("oauth getRecord encode failed: {err}"))
                })?;
                let output = agent
                    .api
                    .com
                    .atproto
                    .repo
                    .get_record(params)
                    .await
                    .map_err(|err| AppError::Network(format!("oauth getRecord failed: {err}")))?;
                serde_json::to_value(&output.data.value).map_err(|err| {
                    AppError::Network(format!("oauth getRecord decode failed: {err}"))
                })
            }
        }
    }

    pub(super) async fn upload_blob(
        &self,
        bytes: Vec<u8>,
        mime_type: &str,
    ) -> Result<serde_json::Value, AppError> {
        match self {
            Self::AppPassword { http, session } => {
                let request = UploadBlob { body: bytes.into() };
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
                serde_json::to_value(&output.data.blob).map_err(|err| {
                    AppError::Network(format!("oauth uploadBlob decode failed: {err}"))
                })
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
