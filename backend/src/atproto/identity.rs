use jacquard_api::com_atproto::identity::resolve_handle::ResolveHandle;
use jacquard_common::DefaultStr;

use super::{xrpc, DidDocument, ResolvedActor, PLC_DIRECTORY_BASE, PUBLIC_API_BASE};
use crate::error::AppError;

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
