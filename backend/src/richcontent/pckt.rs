use serde_json::Value;

use super::{blob_url, escape, render_faceted, render_link_card};

pub(super) fn render_pckt(content: &Value, pds_url: &str, did: &str) -> String {
    let mut html = String::new();
    if let Some(items) = content.get("items").and_then(Value::as_array) {
        for item in items {
            html.push_str(&render_pckt_block(item, pds_url, did));
        }
    }
    html
}

fn render_pckt_block(block: &Value, pds_url: &str, did: &str) -> String {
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
                    inner.push_str(&render_pckt_block(c, pds_url, did));
                }
            }
            format!("<blockquote>{inner}</blockquote>")
        }
        "codeBlock" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            let lang = block.get("language").and_then(Value::as_str).unwrap_or("");
            let class = if lang.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(lang))
            };
            format!("<pre><code{class}>{}</code></pre>", escape(text))
        }
        "horizontalRule" => "<hr>".to_string(),
        "hardBreak" => "<br>".to_string(),
        "image" => {
            let attrs = block.get("attrs").cloned().unwrap_or(Value::Null);
            let url = attrs
                .get("blob")
                .and_then(|b| blob_url(b, pds_url, did))
                .or_else(|| {
                    let src = attrs.get("src").and_then(Value::as_str).unwrap_or("");
                    if src.starts_with("blob:") {
                        Some(format!(
                            "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={}",
                            pds_url.trim_end_matches('/'),
                            did,
                            src.trim_start_matches("blob:")
                        ))
                    } else if src.starts_with("http") {
                        Some(src.to_string())
                    } else {
                        None
                    }
                });
            let Some(url) = url else {
                return String::new();
            };
            let alt = attrs.get("alt").and_then(Value::as_str).unwrap_or("");
            format!(
                "<figure><img src=\"{}\" alt=\"{}\" loading=\"lazy\"></figure>",
                escape(&url),
                escape(alt)
            )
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
        "bulletList" | "orderedList" => {
            let tag = if short == "orderedList" { "ol" } else { "ul" };
            let mut out = format!("<{tag}>");
            if let Some(items) = block.get("content").and_then(Value::as_array) {
                for item in items {
                    out.push_str("<li>");
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for c in content {
                            out.push_str(&render_pckt_block(c, pds_url, did));
                        }
                    }
                    out.push_str("</li>");
                }
            }
            out.push_str(&format!("</{tag}>"));
            out
        }
        "listItem" | "taskItem" => {
            let mut out = String::new();
            if let Some(content) = block.get("content").and_then(Value::as_array) {
                for c in content {
                    out.push_str(&render_pckt_block(c, pds_url, did));
                }
            }
            out
        }
        "taskList" => {
            let mut out = String::from("<ul>");
            if let Some(items) = block.get("content").and_then(Value::as_array) {
                for item in items {
                    let checked = item
                        .get("checked")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let mut inner = String::new();
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for c in content {
                            inner.push_str(&render_pckt_block(c, pds_url, did));
                        }
                    }
                    out.push_str(&format!(
                        "<li>{} {inner}</li>",
                        if checked { "☑" } else { "☐" }
                    ));
                }
            }
            out.push_str("</ul>");
            out
        }
        "gallery" => {
            let mut out = String::new();
            if let Some(images) = block.get("images").and_then(Value::as_array) {
                for img in images {
                    out.push_str(&render_pckt_block(img, pds_url, did));
                }
            }
            out
        }
        "table" => {
            let mut out = String::from("<table>");
            if let Some(rows) = block.get("rows").and_then(Value::as_array) {
                for row in rows {
                    out.push_str(&render_pckt_block(row, pds_url, did));
                }
            }
            out.push_str("</table>");
            out
        }
        "tableRow" => {
            let mut out = String::from("<tr>");
            if let Some(cells) = block.get("cells").and_then(Value::as_array) {
                for c in cells {
                    out.push_str(&render_pckt_block(c, pds_url, did));
                }
            }
            out.push_str("</tr>");
            out
        }
        "tableHeader" => format!(
            "<th>{}</th>",
            block.get("plaintext").and_then(Value::as_str).unwrap_or("")
        ),
        "tableCell" => format!(
            "<td>{}</td>",
            block.get("plaintext").and_then(Value::as_str).unwrap_or("")
        ),
        _ => String::new(),
    }
}
