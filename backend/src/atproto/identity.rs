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
    let (did, handle_from_input) = if trimmed.starts_with("did:") {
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

    let doc_url = if did.starts_with("did:plc:") {
        format!("{PLC_DIRECTORY_BASE}/{did}")
    } else if let Some(domain) = did.strip_prefix("did:web:") {
        format!("https://{domain}/.well-known/did.json")
    } else {
        return Err(AppError::Network(format!("unsupported DID method: {did}")));
    };

    let doc: DidDocument = client
        .get(doc_url)
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?
        .json()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;
    let pds_url = doc
        .service
        .unwrap_or_default()
        .into_iter()
        .find(|svc| svc.id == "#atproto_pds")
        .map(|svc| svc.service_endpoint)
        .ok_or_else(|| AppError::Network(format!("no #atproto_pds service for {did}")))?;
    let handle = handle_from_input.or_else(|| {
        doc.also_known_as
            .iter()
            .find_map(|aka| aka.strip_prefix("at://").map(str::to_string))
            .filter(|h| !h.is_empty())
    });

    Ok(ResolvedActor {
        did,
        handle,
        pds_url,
    })
}
