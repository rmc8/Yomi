use serde_json::Value;

use super::{blob_url, dims, escape, render_faceted, render_link_card};

pub(super) fn render_offprint(content: &Value, pds_url: &str, did: &str) -> String {
    let mut html = String::new();
    if let Some(items) = content.get("items").and_then(Value::as_array) {
        for item in items {
            html.push_str(&render_offprint_block(item, pds_url, did));
        }
    }
    html
}

fn render_offprint_block(block: &Value, pds_url: &str, did: &str) -> String {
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
            let mut inner = String::new();
            if let Some(children) = block.get("content").and_then(Value::as_array) {
                for c in children {
                    inner.push_str(&render_offprint_block(c, pds_url, did));
                }
            }
            format!("<blockquote>{inner}</blockquote>")
        }
        "codeBlock" => {
            let text = block.get("code").and_then(Value::as_str).unwrap_or("");
            let lang = block.get("language").and_then(Value::as_str).unwrap_or("");
            let class = if lang.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(lang))
            };
            format!("<pre><code{class}>{}</code></pre>", escape(text))
        }
        "mathBlock" => {
            let tex = block.get("tex").and_then(Value::as_str).unwrap_or("");
            format!(
                "<pre><code class=\"language-math\">{}</code></pre>",
                escape(tex)
            )
        }
        "horizontalRule" => "<hr>".to_string(),
        "callout" => {
            let emoji = block.get("emoji").and_then(Value::as_str).unwrap_or("");
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            let faceted = render_faceted(text, block.get("facets"));
            format!(
                "<blockquote><p>{} {faceted}</p></blockquote>",
                escape(emoji)
            )
        }
        "image" => {
            let Some(blob) = block.get("image") else {
                return String::new();
            };
            let Some(url) = blob_url(blob, pds_url, did) else {
                return String::new();
            };
            let alt = block.get("alt").and_then(Value::as_str).unwrap_or("");
            let caption = block.get("caption").and_then(Value::as_str);
            let ratio = block.get("aspectRatio");
            let (w, h) = dims(ratio);
            let dims_attr = match (w, h) {
                (Some(w), Some(h)) => format!(" width=\"{w}\" height=\"{h}\""),
                _ => String::new(),
            };
            let mut out = format!(
                "<figure><img src=\"{}\" alt=\"{}\"{dims_attr} loading=\"lazy\">",
                escape(&url),
                escape(alt)
            );
            if let Some(caption) = caption.filter(|c| !c.is_empty()) {
                out.push_str(&format!("<figcaption>{}</figcaption>", escape(caption)));
            }
            out.push_str("</figure>");
            out
        }
        "imageGrid" => {
            let mut out = String::from("<figure>");
            if let Some(images) = block.get("images").and_then(Value::as_array) {
                for img in images {
                    if let Some(blob) = img.get("image") {
                        if let Some(url) = blob_url(blob, pds_url, did) {
                            let alt = img.get("alt").and_then(Value::as_str).unwrap_or("");
                            out.push_str(&format!(
                                "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                                escape(&url),
                                escape(alt)
                            ));
                        }
                    }
                }
            }
            out.push_str("</figure>");
            out
        }
        "bulletList" | "orderedList" | "taskList" => {
            let tag = if short == "bulletList" { "ul" } else { "ol" };
            let mut out = format!("<{tag}>");
            if let Some(children) = block.get("children").and_then(Value::as_array) {
                for item in children {
                    let checked = item.get("checked").and_then(Value::as_bool);
                    let mut inner = String::new();
                    match item.get("content") {
                        Some(Value::Array(arr)) => {
                            for c in arr {
                                inner.push_str(&render_offprint_block(c, pds_url, did));
                            }
                        }
                        Some(other) => {
                            inner.push_str(&render_offprint_block(other, pds_url, did));
                        }
                        None => {}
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
        "webBookmark" => {
            let url = block.get("href").and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let title = block.get("title").and_then(Value::as_str).unwrap_or(url);
            let description = block
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let site_name = block.get("siteName").and_then(Value::as_str).unwrap_or("");
            render_link_card(url, title, description, site_name, "")
        }
        "webEmbed" => {
            let url = block.get("href").and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let title = block.get("title").and_then(Value::as_str).unwrap_or(url);
            let site_name = block.get("siteName").and_then(Value::as_str).unwrap_or("");
            render_link_card(url, title, "", site_name, "")
        }
        _ => String::new(),
    }
}
