use std::net::IpAddr;
use std::time::Duration;

use dom_smoothie::Readability;
use url::Url;

use crate::error::AppError;

/// Extracted and sanitized reader article content.
#[derive(Debug, Clone)]
pub struct ExtractedArticle {
    pub title: String,
    pub sanitized_html: String,
    pub text_content: String,
}

/// Validates that a URL uses HTTP(S) and does not point to loopback/private hosts.
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] when the URL cannot be parsed or targets a disallowed host.
pub fn validate_external_url(raw_url: &str) -> Result<Url, AppError> {
    let parsed = Url::parse(raw_url).map_err(|err| AppError::InvalidUrl(err.to_string()))?;
    match parsed.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(AppError::InvalidUrl(crate::i18n::tf(
                "error.unsupported_scheme",
                &[("scheme", scheme)],
            )));
        }
    }

    let Some(host) = parsed.host_str() else {
        return Err(AppError::InvalidUrl(crate::i18n::tf(
            "error.missing_host",
            &[],
        )));
    };
    if host.eq_ignore_ascii_case("localhost") {
        return Err(AppError::InvalidUrl(crate::i18n::tf(
            "error.localhost_disallowed",
            &[],
        )));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let disallowed = match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
        if disallowed {
            return Err(AppError::InvalidUrl(crate::i18n::tf(
                "error.private_ip_disallowed",
                &[("ip", &ip.to_string())],
            )));
        }
    }

    Ok(parsed)
}

/// Fetches an external article URL, extracts main content via `dom_smoothie`, and sanitizes HTML.
///
/// # Errors
///
/// Returns [`AppError`] on invalid URL, network error, or extraction failure.
pub async fn fetch_and_extract(
    client: &reqwest::Client,
    raw_url: &str,
) -> Result<ExtractedArticle, AppError> {
    let url = validate_external_url(raw_url)?;
    let response = client
        .get(url.as_str())
        .timeout(Duration::from_secs(15))
        .header("user-agent", "Yomi/0.1")
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?;
    if response.content_length().is_some_and(|len| len > 5 * 1024 * 1024) {
        return Err(AppError::Network(crate::i18n::tf(
            "error.article_too_large",
            &[],
        )));
    }
    let html = response
        .text()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;
    if html.len() > 5 * 1024 * 1024 {
        return Err(AppError::Network(crate::i18n::tf(
            "error.article_too_large",
            &[],
        )));
    }

    let mut readability = Readability::new(html, Some(url.as_str()), None)
        .map_err(|err| AppError::Network(format!("readability init failed: {err}")))?;
    let article = readability
        .parse()
        .map_err(|err| AppError::Network(format!("readability parse failed: {err}")))?;

    let sanitized_html = ammonia::clean(&article.content);
    Ok(ExtractedArticle {
        title: article.title,
        sanitized_html,
        text_content: article.text_content.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_external_url_should_reject_localhost() {
        assert!(validate_external_url("http://localhost:8080/test").is_err());
        assert!(validate_external_url("http://127.0.0.1/test").is_err());
    }

    #[test]
    fn validate_external_url_should_accept_https_public_url() {
        assert!(validate_external_url("https://standard.site/docs/introduction/").is_ok());
    }
}
