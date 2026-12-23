//! Typed XRPC transport helpers backed by Jacquard's generated AT Protocol bindings.
//!
//! Request/response structures come from `jacquard-api` (generated from the official
//! Lexicon schemas) instead of being hand-written here.

use jacquard_common::deps::fluent_uri::Uri;
use jacquard_common::http_client::HttpClient;
use jacquard_common::xrpc::{XrpcExt, XrpcRequest, XrpcResponse};
use jacquard_common::AuthorizationToken;
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct TransportError(String);

/// Adapter exposing the app's reqwest 0.13 client to Jacquard's `HttpClient` trait.
struct JacquardHttp<'a>(&'a reqwest::Client);

impl HttpClient for JacquardHttp<'_> {
    type Error = TransportError;

    async fn send_http(
        &self,
        request: http::Request<Vec<u8>>,
    ) -> Result<http::Response<Vec<u8>>, Self::Error> {
        let (parts, body) = request.into_parts();
        let mut builder = self
            .0
            .request(parts.method, parts.uri.to_string())
            .body(body);
        for (name, value) in &parts.headers {
            builder = builder.header(name.as_str(), value.as_bytes());
        }
        let response = builder
            .send()
            .await
            .map_err(|err| TransportError(err.to_string()))?;
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .bytes()
            .await
            .map_err(|err| TransportError(err.to_string()))?;
        let mut out = http::Response::builder().status(status);
        for (name, value) in &headers {
            out = out.header(name.as_str(), value.as_bytes());
        }
        out.body(bytes.to_vec())
            .map_err(|err| TransportError(err.to_string()))
    }
}

/// Sends a generated XRPC request against `base` and returns the raw typed response.
///
/// # Errors
///
/// Returns [`AppError::Network`] when the base URL cannot be parsed, the HTTP request
/// fails, or the response status is not a success.
pub async fn send<R>(
    http: &reqwest::Client,
    base: &str,
    request: &R,
    bearer: Option<&str>,
) -> Result<XrpcResponse<R>, AppError>
where
    R: XrpcRequest + Serialize + Sync,
    R::Response: Send + Sync,
{
    send_with_headers(http, base, request, bearer, &[]).await
}

/// Sends a generated XRPC request with extra HTTP headers.
///
/// # Errors
///
/// Returns [`AppError::Network`] when the base URL cannot be parsed, a header is invalid,
/// the HTTP request fails, or the response status is not a success.
pub async fn send_with_headers<R>(
    http: &reqwest::Client,
    base: &str,
    request: &R,
    bearer: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<XrpcResponse<R>, AppError>
where
    R: XrpcRequest + Serialize + Sync,
    R::Response: Send + Sync,
{
    let base = Uri::parse(base.to_string())
        .map_err(|err| AppError::Network(format!("invalid XRPC base URI: {err:?}")))?;
    let client = JacquardHttp(http);
    let mut call = client.xrpc(base.borrow());
    if let Some(token) = bearer {
        call = call.auth(AuthorizationToken::Bearer(token.to_string().into()));
    }
    for (name, value) in headers {
        let header_name = http::HeaderName::from_bytes(name.as_bytes())
            .map_err(|err| AppError::Network(format!("invalid header name: {err}")))?;
        let header_value = http::HeaderValue::from_str(value)
            .map_err(|err| AppError::Network(format!("invalid header value: {err}")))?;
        call = call.header(header_name, header_value);
    }
    call.send(request)
        .await
        .map_err(|err| AppError::Network(err.to_string()))
}
