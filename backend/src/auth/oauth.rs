use std::sync::Arc;

use atrium_identity::did::{CommonDidResolver, CommonDidResolverConfig, DEFAULT_PLC_DIRECTORY_URL};
use atrium_identity::handle::{
    AtprotoHandleResolver, AtprotoHandleResolverConfig, DohDnsTxtResolver, DohDnsTxtResolverConfig,
};
use atrium_oauth::store::session::MemorySessionStore;
use atrium_oauth::store::state::MemoryStateStore;
use atrium_oauth::{
    AtprotoClientMetadata, AuthMethod, AuthorizeOptions, GrantType, KnownScope, OAuthClient,
    OAuthClientConfig, OAuthResolverConfig, Scope,
};
use atrium_xrpc_client::reqwest::ReqwestClient;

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

/// Stable loopback `client_id` shared across app launches (omits ephemeral port).
#[must_use]
pub fn loopback_client_id() -> String {
    let scope = scopes()
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(" ");
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("redirect_uri", CLIENT_REDIRECT_URI)
        .append_pair("scope", &scope)
        .finish();
    format!("http://localhost?{query}")
}

/// Builds an `atrium_oauth::OAuthClient` configured for Yomi's loopback native flow.
///
/// # Errors
///
/// Returns [`AppError::Network`] if the OAuth client configuration fails.
pub fn build_oauth_client() -> Result<YomiOAuthClient, AppError> {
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
        client_id: loopback_client_id(),
        client_uri: None,
        redirect_uris: vec![CLIENT_REDIRECT_URI.to_string()],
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
    let client = build_oauth_client()?;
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
