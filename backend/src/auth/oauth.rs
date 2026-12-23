use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use atrium_api::agent::SessionManager;
use atrium_identity::did::{CommonDidResolver, CommonDidResolverConfig, DEFAULT_PLC_DIRECTORY_URL};
use atrium_identity::handle::{
    AtprotoHandleResolver, AtprotoHandleResolverConfig, DohDnsTxtResolver, DohDnsTxtResolverConfig,
};
use atrium_oauth::store::session::MemorySessionStore;
use atrium_oauth::store::state::MemoryStateStore;
use atrium_oauth::{
    AtprotoClientMetadata, AuthMethod, AuthorizeOptions, CallbackOptions, CallbackParams,
    GrantType, KnownScope, OAuthClient, OAuthClientConfig, OAuthResolverConfig, Scope,
};
use atrium_xrpc_client::reqwest::ReqwestClient;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::AppError;

const DOH_SERVICE_URL: &str = "https://cloudflare-dns.com/dns-query";
/// Bluesky entryway used as the default authorization server for handle-less login.
pub const OAUTH_ENTRYWAY: &str = "https://bsky.social";
/// Portless loopback redirect URI embedded in the stable OAuth `client_id` (RFC 8252).
const CLIENT_REDIRECT_URI: &str = "http://127.0.0.1/callback";

/// Concrete `atrium_oauth::OAuthClient` type used by Yomi's loopback native flow.
pub type YomiOAuthClient = OAuthClient<
    MemoryStateStore,
    MemorySessionStore,
    CommonDidResolver<ReqwestClient>,
    AtprotoHandleResolver<DohDnsTxtResolver<ReqwestClient>, ReqwestClient>,
>;

fn scopes() -> Vec<Scope> {
    vec![
        Scope::Known(KnownScope::Atproto),
        Scope::Known(KnownScope::TransitionGeneric),
    ]
}

/// Loopback `client_id` matching the given redirect URI.
#[must_use]
pub fn loopback_client_id_for(redirect_uri: &str) -> String {
    let scope = scopes()
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(" ");
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", &scope)
        .finish();
    format!("http://localhost?{query}")
}

/// Stable loopback `client_id` shared across app launches (omits ephemeral port).
#[must_use]
pub fn loopback_client_id() -> String {
    loopback_client_id_for(CLIENT_REDIRECT_URI)
}

/// Builds an `atrium_oauth::OAuthClient` configured for Yomi's loopback native flow.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the OAuth client configuration fails.
pub fn build_oauth_client(redirect_uri: &str) -> Result<YomiOAuthClient, AppError> {
    let http_client = Arc::new(ReqwestClient::new(DEFAULT_PLC_DIRECTORY_URL));
    let resolver = OAuthResolverConfig {
        did_resolver: CommonDidResolver::new(CommonDidResolverConfig {
            plc_directory_url: DEFAULT_PLC_DIRECTORY_URL.to_string(),
            http_client: Arc::clone(&http_client),
        }),
        handle_resolver: AtprotoHandleResolver::new(AtprotoHandleResolverConfig {
            dns_txt_resolver: DohDnsTxtResolver::new(DohDnsTxtResolverConfig {
                service_url: DOH_SERVICE_URL.to_string(),
                http_client: Arc::clone(&http_client),
            }),
            http_client: Arc::clone(&http_client),
        }),
        // atrium_oauth::resolver is private, so these config types can only use Default::default().
        #[allow(clippy::default_trait_access)]
        authorization_server_metadata: Default::default(),
        #[allow(clippy::default_trait_access)]
        protected_resource_metadata: Default::default(),
    };

    let client_metadata = AtprotoClientMetadata {
        client_id: loopback_client_id_for(redirect_uri),
        client_uri: None,
        redirect_uris: vec![redirect_uri.to_string()],
        token_endpoint_auth_method: AuthMethod::None,
        grant_types: vec![GrantType::AuthorizationCode, GrantType::RefreshToken],
        scopes: scopes(),
        jwks_uri: None,
        token_endpoint_auth_signing_alg: None,
    };

    OAuthClient::new(OAuthClientConfig {
        client_metadata,
        keys: None,
        resolver,
        state_store: MemoryStateStore::default(),
        session_store: MemorySessionStore::default(),
    })
    .map_err(|err| AppError::Network(format!("oauth client init failed: {err}")))
}

/// Generates an OAuth 2.1 authorization URL for the given handle or entryway.
///
/// # Errors
///
/// Returns [`AppError::Network`] if client initialization or PAR request fails.
pub async fn start_authorize(handle_or_entryway: &str) -> Result<String, AppError> {
    let client = build_oauth_client(CLIENT_REDIRECT_URI)?;
    let target = {
        let trimmed = handle_or_entryway.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            OAUTH_ENTRYWAY
        } else {
            trimmed
        }
    };
    let url = client
        .authorize(
            target,
            AuthorizeOptions {
                scopes: scopes(),
                ..Default::default()
            },
        )
        .await
        .map_err(|err| AppError::Network(format!("oauth authorize failed: {err}")))?;
    Ok(url)
}

/// Result returned when an OAuth 2.1 loopback login completes.
#[derive(Debug, Clone)]
pub struct OAuthLoginResult {
    pub did: String,
    pub handle: String,
    pub pds_url: String,
}

fn parse_callback_query(request_line: &str) -> CallbackParams {
    let target = request_line.split_whitespace().nth(1).unwrap_or("");
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let mut code = None;
    let mut state = None;
    let mut iss = None;
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "iss" => iss = Some(v.into_owned()),
            _ => {}
        }
    }
    CallbackParams {
        code: code.unwrap_or_default(),
        state,
        iss,
    }
}

/// Runs the full OAuth 2.1 loopback flow: opens the system browser, waits for the callback on
/// `127.0.0.1:<ephemeral>`, and exchanges the authorization code.
///
/// # Errors
///
/// Returns [`AppError::Network`] if binding, browser launch, callback parsing, or token exchange
/// fails.
pub async fn login_with_oauth(
    app: &AppHandle,
    handle_or_entryway: &str,
) -> Result<OAuthLoginResult, AppError> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|err| AppError::Network(format!("loopback bind failed: {err}")))?;
    let port = listener
        .local_addr()
        .map_err(|err| AppError::Network(format!("loopback addr failed: {err}")))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let client = build_oauth_client(&redirect_uri)?;
    let target = {
        let trimmed = handle_or_entryway.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            OAUTH_ENTRYWAY
        } else {
            trimmed
        }
    };
    let auth_url = client
        .authorize(
            target,
            AuthorizeOptions {
                redirect_uri: Some(redirect_uri),
                scopes: scopes(),
                ..Default::default()
            },
        )
        .await
        .map_err(|err| AppError::Network(format!("oauth authorize failed: {err}")))?;

    app.opener()
        .open_url(auth_url.as_str(), None::<&str>)
        .map_err(|err| AppError::Network(format!("failed to open browser: {err}")))?;
    let _ = tauri::Emitter::emit(app, "oauth-authorize-url", &auth_url);

    let params = tokio::task::spawn_blocking(move || -> Result<CallbackParams, AppError> {
        let (mut stream, _) = listener
            .accept()
            .map_err(|err| AppError::Network(format!("loopback accept failed: {err}")))?;
        let mut buf = [0u8; 4096];
        let n = stream
            .read(&mut buf)
            .map_err(|err| AppError::Network(format!("loopback read failed: {err}")))?;
        let req = String::from_utf8_lossy(&buf[..n]);
        let first_line = req.lines().next().unwrap_or("");
        let parsed = parse_callback_query(first_line);

        let body = "<!doctype html><html lang=\"ja\"><meta charset=\"utf-8\"><title>Yomi</title><body style=\"font-family:system-ui;padding:3rem;text-align:center\"><h2>ログインが完了しました</h2><p>このタブを閉じて Yomi に戻ってください。</p></body></html>";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
        Ok(parsed)
    })
    .await
    .map_err(|err| AppError::Network(format!("loopback join failed: {err}")))??;

    let (session, _) = client
        .callback(params, CallbackOptions::default())
        .await
        .map_err(|err| AppError::Network(format!("oauth callback failed: {err}")))?;
    let did = session
        .did()
        .await
        .map_or_else(String::new, |d| d.to_string());
    let handle = if target.starts_with("https://") {
        did.clone()
    } else {
        target.to_string()
    };

    Ok(OAuthLoginResult {
        did,
        handle,
        pds_url: OAUTH_ENTRYWAY.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_client_id_should_include_portless_redirect_and_scopes() {
        let id = loopback_client_id();
        assert!(id.starts_with("http://localhost?"));
        assert!(id.contains("redirect_uri=http%3A%2F%2F127.0.0.1%2Fcallback"));
        assert!(id.contains("atproto"));
    }
}
