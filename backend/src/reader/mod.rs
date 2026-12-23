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

/// Open Graph link preview metadata fetched from an external page.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkPreview {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
    pub site_name: Option<String>,
}

/// Fetches `<meta property="og:*">` tags from an external URL for link cards.
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] for disallowed URLs, or [`AppError::Network`] on fetch failure.
pub async fn fetch_link_preview(
    client: &reqwest::Client,
    raw_url: &str,
) -> Result<LinkPreview, AppError> {
    let url = validate_external_url(raw_url)?;
    let response = client
        .get(url.as_str())
        .timeout(Duration::from_secs(10))
        .header("user-agent", "Yomi/0.1")
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?;
    let html = response
        .text()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;
    let take = |limit: usize| -> String { html.chars().take(limit).collect() };
    let head = take(200_000);
    let preview = parse_og_meta(&head, url.as_str());
    Ok(preview)
}

/// Extracts Open Graph metadata from an HTML head snippet.
fn parse_og_meta(html: &str, url: &str) -> LinkPreview {
    let mut title = None;
    let mut description = None;
    let mut image = None;
    let mut site_name = None;
    let pattern = regex_lite_meta(html);
    for (property, content) in pattern {
        match property.as_str() {
            "og:title" => title = Some(content),
            "og:description" => description = Some(content),
            "og:image" | "twitter:image" => image = Some(content),
            "og:site_name" => site_name = Some(content),
            _ => {}
        }
    }
    if title.is_none() {
        if let Some(start) = html.find("<title") {
            if let Some(gt) = html[start..].find('>') {
                let rest = &html[start + gt + 1..];
                if let Some(end) = rest.find("</title>") {
                    let text = rest[..end].trim().to_string();
                    if !text.is_empty() {
                        title = Some(text);
                    }
                }
            }
        }
    }
    LinkPreview {
        url: url.to_string(),
        title,
        description,
        image,
        site_name,
    }
}

/// Very small meta-tag scraper returning `(property, content)` pairs without extra dependencies.
fn regex_lite_meta(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(idx) = rest.find("<meta") {
        let tag_start = &rest[idx..];
        let Some(end) = tag_start.find('>') else {
            break;
        };
        let tag = &tag_start[..end];
        let prop = attr(tag, "property").or_else(|| attr(tag, "name"));
        let content = attr(tag, "content");
        if let (Some(prop), Some(content)) = (prop, content) {
            out.push((prop, content));
        }
        rest = &tag_start[end + 1..];
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let lower = tag.to_ascii_lowercase();
    let idx = lower.find(&needle)?;
    let rest = &tag[idx + needle.len()..];
    let rest = rest.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let after = &rest[1..];
        let end = after.find(quote)?;
        Some(after[..end].trim().to_string())
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_og_meta_extracts_open_graph_tags() {
        let html = r#"<html><head><meta property="og:title" content="Yomi &amp; co"><meta property="og:description" content="Desc"><meta property="og:image" content="https://example.com/a.png"></head></html>"#;
        let preview = parse_og_meta(html, "https://example.com");
        assert_eq!(preview.title.as_deref(), Some("Yomi &amp; co"));
        assert_eq!(preview.description.as_deref(), Some("Desc"));
        assert_eq!(preview.image.as_deref(), Some("https://example.com/a.png"));
    }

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
