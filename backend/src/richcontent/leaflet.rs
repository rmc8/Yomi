use serde_json::Value;

use super::{blob_url, dims, escape, render_faceted, render_link_card};

pub(super) fn render_leaflet(content: &Value, pds_url: &str, did: &str) -> String {
    let mut html = String::new();
    let Some(pages) = content.get("pages").and_then(Value::as_array) else {
        return html;
    };
    for page in pages {
        let Some(blocks) = page.get("blocks").and_then(Value::as_array) else {
            continue;
        };
        for wrapper in blocks {
            let block = wrapper.get("block").unwrap_or(wrapper);
            html.push_str(&render_leaflet_block(block, pds_url, did));
        }
    }
    html
}

fn render_leaflet_block(block: &Value, pds_url: &str, did: &str) -> String {
    let kind = block.get("$type").and_then(Value::as_str).unwrap_or("");
    let short = kind.rsplit('.').next().unwrap_or(kind);
    match short {
        "text" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<p>{}</p>", render_faceted(text, block.get("facets")))
        }
        "header" => {
            let level = block
                .get("level")
                .and_then(Value::as_u64)
                .unwrap_or(2)
                .clamp(1, 6);
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!(
                "<h{level}>{}</h{level}>",
                render_faceted(text, block.get("facets"))
            )
        }
        "blockquote" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!(
                "<blockquote><p>{}</p></blockquote>",
                render_faceted(text, block.get("facets"))
            )
        }
        "horizontalRule" => "<hr>".to_string(),
        "code" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            let lang = block.get("language").and_then(Value::as_str).unwrap_or("");
            let class = if lang.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(lang))
            };
            format!("<pre><code{class}>{}</code></pre>", escape(text))
        }
        "image" => {
            let Some(blob) = block.get("image") else {
                return String::new();
            };
            let Some(url) = blob_url(blob, pds_url, did) else {
                return String::new();
            };
            let alt = block.get("alt").and_then(Value::as_str).unwrap_or("");
            let ratio = block.get("aspectRatio");
            let (w, h) = dims(ratio);
            let dims_attr = match (w, h) {
                (Some(w), Some(h)) => format!(" width=\"{w}\" height=\"{h}\""),
                _ => String::new(),
            };
            format!(
                "<figure><img src=\"{}\" alt=\"{}\"{dims_attr} loading=\"lazy\"></figure>",
                escape(&url),
                escape(alt)
            )
        }
        "unorderedList" | "orderedList" => {
            let tag = if short == "orderedList" { "ol" } else { "ul" };
            let mut out = format!("<{tag}>");
            if let Some(children) = block.get("children").and_then(Value::as_array) {
                for item in children {
                    let checked = item.get("checked").and_then(Value::as_bool);
                    let mut inner = String::new();
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for c in content {
                            inner.push_str(&render_leaflet_block(c, pds_url, did));
                        }
                    }
                    match checked {
                        Some(true) => out.push_str(&format!("<li>☑ {inner}</li>")),
                        Some(false) => out.push_str(&format!("<li>☐ {inner}</li>")),
                        None => out.push_str(&format!("<li>{inner}</li>")),
                    }
                }
            }
            out.push_str(&format!("</{tag}>"));
            out
        }
        "website" => {
            let url = block.get("src").and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let title = block.get("title").and_then(Value::as_str).unwrap_or(url);
            let description = block
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let image = block
                .get("previewImage")
                .and_then(Value::as_str)
                .unwrap_or("");
            render_link_card(url, title, description, "", image)
        }
        "iframe" => {
            // Skip embedded iframes for safety; link to the URL if provided.
            if let Some(url) = block.get("src").and_then(Value::as_str) {
                if url.starts_with("http") {
                    return format!(
                        "<p><a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{}</a></p>",
                        escape(url),
                        escape(url)
                    );
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}
