use serde_json::Value;

use super::escape;

pub(super) fn render_skypress(content: &Value) -> String {
    let mut html = String::new();
    if let Some(blocks) = content.get("blocks").and_then(Value::as_array) {
        for block in blocks {
            html.push_str(&render_skypress_block(block));
        }
    }
    html
}

fn skypress_inner(block: &Value) -> String {
    let mut out = String::new();
    if let Some(inner) = block.get("innerBlocks").and_then(Value::as_array) {
        for child in inner {
            out.push_str(&render_skypress_block(child));
        }
    }
    out
}

fn render_skypress_block(block: &Value) -> String {
    let name = block.get("name").and_then(Value::as_str).unwrap_or("");
    let attrs = block.get("attributes").cloned().unwrap_or(Value::Null);
    match name {
        "core/paragraph" => {
            let content = attrs.get("content").and_then(Value::as_str).unwrap_or("");
            if content.trim().is_empty() {
                String::new()
            } else {
                format!("<p>{content}</p>")
            }
        }
        "core/heading" => {
            let level = attrs
                .get("level")
                .and_then(Value::as_u64)
                .unwrap_or(2)
                .clamp(1, 6);
            let content = attrs.get("content").and_then(Value::as_str).unwrap_or("");
            format!("<h{level}>{content}</h{level}>")
        }
        "core/list" => {
            let ordered = attrs
                .get("ordered")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tag = if ordered { "ol" } else { "ul" };
            format!("<{tag}>{}</{tag}>", skypress_inner(block))
        }
        "core/list-item" => {
            let content = attrs.get("content").and_then(Value::as_str).unwrap_or("");
            format!("<li>{content}{}</li>", skypress_inner(block))
        }
        "core/quote" | "core/pullquote" => {
            let value = attrs.get("value").and_then(Value::as_str).unwrap_or("");
            let citation = attrs.get("citation").and_then(Value::as_str).unwrap_or("");
            let mut inner = if value.trim().is_empty() {
                String::new()
            } else {
                format!("<p>{value}</p>")
            };
            inner.push_str(&skypress_inner(block));
            if citation.is_empty() {
                format!("<blockquote>{inner}</blockquote>")
            } else {
                format!(
                    "<blockquote>{inner}<footer>— {}</footer></blockquote>",
                    escape(citation)
                )
            }
        }
        "core/code" | "core/preformatted" => {
            let content = attrs.get("content").and_then(Value::as_str).unwrap_or("");
            let text = content
                .replace("<br>", "\n")
                .replace("<br/>", "\n")
                .replace("<br />", "\n");
            let lang = attrs.get("language").and_then(Value::as_str).unwrap_or("");
            let class = if lang.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(lang))
            };
            format!("<pre><code{class}>{}</code></pre>", escape(&text))
        }
        "core/separator" => "<hr>".to_string(),
        "core/image" => {
            let url = attrs.get("url").and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let alt = attrs.get("alt").and_then(Value::as_str).unwrap_or("");
            let caption = attrs.get("caption").and_then(Value::as_str).unwrap_or("");
            let mut figure = format!(
                "<figure><img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                escape(url),
                escape(alt)
            );
            if !caption.is_empty() {
                figure.push_str(&format!("<figcaption>{caption}</figcaption>"));
            }
            figure.push_str("</figure>");
            figure
        }
        "core/embed" => {
            let url = attrs.get("url").and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let caption = attrs.get("caption").and_then(Value::as_str).unwrap_or("");
            let mut out = format!(
                "<p><a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{}</a></p>",
                escape(url),
                escape(url)
            );
            if !caption.is_empty() {
                out.push_str(&format!("<p><small>{caption}</small></p>"));
            }
            out
        }
        "core/gallery" => {
            if let Some(images) = attrs.get("images").and_then(Value::as_array) {
                let mut out = String::from("<figure>");
                for img in images {
                    let url = img.get("url").and_then(Value::as_str).unwrap_or("");
                    let alt = img.get("alt").and_then(Value::as_str).unwrap_or("");
                    if !url.is_empty() {
                        out.push_str(&format!(
                            "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                            escape(url),
                            escape(alt)
                        ));
                    }
                }
                out.push_str("</figure>");
                return out;
            }
            skypress_inner(block)
        }
        _ => skypress_inner(block),
    }
}
