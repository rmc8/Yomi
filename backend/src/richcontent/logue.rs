use serde_json::Value;

use super::{blob_url, dims, escape, render_faceted};

pub(super) fn render_logue(content: &Value, pds_url: &str, did: &str) -> String {
    let mut html = String::new();
    if let Some(items) = content.get("items").and_then(Value::as_array) {
        for item in items {
            html.push_str(&render_logue_block(item, pds_url, did));
        }
    }
    html
}

fn render_logue_block(block: &Value, pds_url: &str, did: &str) -> String {
    let kind = block.get("$type").and_then(Value::as_str).unwrap_or("");
    let short = kind.rsplit('.').next().unwrap_or(kind);
    match short {
        "text" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<p>{}</p>", render_faceted(text, block.get("facets")))
        }
        "heading" => {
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
            let (w, h) = dims(block.get("aspectRatio"));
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
            if let Some(children) = block.get("content").and_then(Value::as_array) {
                for item in children {
                    let item_kind = item.get("$type").and_then(Value::as_str).unwrap_or("");
                    if item_kind.ends_with("listItem") {
                        let mut inner = String::new();
                        if let Some(items) = item.get("content").and_then(Value::as_array) {
                            for c in items {
                                inner.push_str(&render_logue_block(c, pds_url, did));
                            }
                        }
                        out.push_str(&format!("<li>{inner}</li>"));
                    }
                }
            }
            out.push_str(&format!("</{tag}>"));
            out
        }
        _ => String::new(),
    }
}
