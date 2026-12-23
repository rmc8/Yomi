//! Parser and TipTap-JSON → HTML renderer for Mochott (`site.mochott.*`) records.

use serde_json::Value;

/// Escapes text for safe HTML output.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn attr_str<'a>(attrs: Option<&'a Value>, key: &str) -> Option<&'a str> {
    attrs
        .and_then(|a| a.get(key))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn image_url(src: &str, pds_url: &str, base_url: &str) -> Option<String> {
    // Mochott in-editor images are `/api/image/<did>/<cid>` on the mochott host; the blob
    // itself lives on the author's PDS and is served via com.atproto.sync.getBlob.
    if let Some(rest) = src.strip_prefix("/api/image/") {
        let mut parts = rest.split('/');
        let did_part = parts.next().unwrap_or_default();
        let cid = parts.next().unwrap_or_default();
        if !did_part.is_empty() && !cid.is_empty() {
            return Some(format!(
                "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={cid}",
                pds_url.trim_end_matches('/'),
                did_part
            ));
        }
    }
    if src.starts_with("http://") || src.starts_with("https://") {
        return Some(src.to_string());
    }
    if src.starts_with('/') && !base_url.is_empty() {
        return Some(format!("{}{}", base_url.trim_end_matches('/'), src));
    }
    None
}

fn render_text(node: &Value) -> String {
    let raw = node.get("text").and_then(Value::as_str).unwrap_or("");
    let mut html = escape(raw);
    if let Some(marks) = node.get("marks").and_then(Value::as_array) {
        for mark in marks {
            let kind = mark.get("type").and_then(Value::as_str).unwrap_or("");
            let attrs = mark.get("attrs");
            match kind {
                "link" => {
                    if let Some(href) = attr_str(attrs, "href") {
                        let href = escape(href);
                        html = format!(
                            "<a href=\"{href}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{html}</a>"
                        );
                    }
                }
                "bold" => html = format!("<strong>{html}</strong>"),
                "italic" => html = format!("<em>{html}</em>"),
                "code" => html = format!("<code>{html}</code>"),
                "strike" => html = format!("<del>{html}</del>"),
                _ => {}
            }
        }
    }
    html
}

fn render_children(
    node: &Value,
    pds_url: &str,
    did: &str,
    base_url: &str,
) -> String {
    let mut out = String::new();
    if let Some(children) = node.get("content").and_then(Value::as_array) {
        for child in children {
            out.push_str(&render_node(child, pds_url, did, base_url));
        }
    }
    out
}

fn render_node(node: &Value, pds_url: &str, did: &str, base_url: &str) -> String {
    let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
    let attrs = node.get("attrs");
    match kind {
        "doc" => render_children(node, pds_url, did, base_url),
        "paragraph" => {
            let inner = render_children(node, pds_url, did, base_url);
            if inner.is_empty() {
                String::new()
            } else {
                let align = attr_str(attrs, "textAlign");
                match align {
                    Some(a) if a != "left" => {
                        format!("<p style=\"text-align:{};\">{inner}</p>", escape(a))
                    }
                    _ => format!("<p>{inner}</p>"),
                }
            }
        }
        "heading" => {
            let level = attrs
                .and_then(|a| a.get("level"))
                .and_then(Value::as_u64)
                .unwrap_or(2)
                .clamp(1, 6);
            let inner = render_children(node, pds_url, did, base_url);
            format!("<h{level}>{inner}</h{level}>")
        }
        "text" => render_text(node),
        "hardBreak" => "<br>".to_string(),
        "horizontalRule" => "<hr>".to_string(),
        "bulletList" => format!(
            "<ul>{}</ul>",
            render_children(node, pds_url, did, base_url)
        ),
        "orderedList" => {
            let start = attrs
                .and_then(|a| a.get("start"))
                .and_then(Value::as_u64)
                .unwrap_or(1);
            let start_attr = if start != 1 {
                format!(" start=\"{start}\"")
            } else {
                String::new()
            };
            format!(
                "<ol{start_attr}>{}</ol>",
                render_children(node, pds_url, did, base_url)
            )
        }
        "listItem" => format!(
            "<li>{}</li>",
            render_children(node, pds_url, did, base_url)
        ),
        "blockquote" => format!(
            "<blockquote>{}</blockquote>",
            render_children(node, pds_url, did, base_url)
        ),
        "codeBlock" => {
            let language = attrs
                .and_then(|a| a.get("language"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let mut code = String::new();
            if let Some(children) = node.get("content").and_then(Value::as_array) {
                for child in children {
                    code.push_str(child.get("text").and_then(Value::as_str).unwrap_or(""));
                }
            }
            let class = if language.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(language))
            };
            format!("<pre><code{class}>{}</code></pre>", escape(&code))
        }
        "image" => {
            let src = attr_str(attrs, "src");
            let Some(url) = src.and_then(|s| image_url(s, pds_url, base_url)) else {
                return String::new();
            };
            let alt = attr_str(attrs, "alt").unwrap_or("");
            let title = attr_str(attrs, "title");
            let title_attr = title
                .map(|t| format!(" title=\"{}\"", escape(t)))
                .unwrap_or_default();
            let width = attrs.and_then(|a| a.get("width")).and_then(Value::as_u64);
            let height = attrs.and_then(|a| a.get("height")).and_then(Value::as_u64);
            let dims = match (width, height) {
                (Some(w), Some(h)) if w > 0 && h > 0 => {
                    format!(" width=\"{w}\" height=\"{h}\"")
                }
                _ => String::new(),
            };
            format!(
                "<figure><img src=\"{}\" alt=\"{}\"{title_attr}{dims} loading=\"lazy\"></figure>",
                escape(&url),
                escape(alt)
            )
        }
        "linkCard" => {
            let url = attr_str(attrs, "url").unwrap_or("");
            if url.is_empty() {
                return String::new();
            }
            let title = attr_str(attrs, "title").unwrap_or(url);
            let description = attr_str(attrs, "description").unwrap_or("");
            let site_name = attr_str(attrs, "siteName").unwrap_or("");
            let image = attr_str(attrs, "image").unwrap_or("");
            let mut html = format!(
                "<div class=\"yomi-og-card yomi-og-loaded\"><a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">",
                escape(url)
            );
            if !image.is_empty() {
                html.push_str(&format!(
                    "<img class=\"yomi-og-image\" src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                    escape(image),
                    escape(title)
                ));
            }
            html.push_str(&format!(
                "<span class=\"yomi-og-title\">{}</span>",
                escape(title)
            ));
            if !description.is_empty() {
                html.push_str(&format!(
                    "<span class=\"yomi-og-desc\">{}</span>",
                    escape(description)
                ));
            }
            html.push_str(&format!(
                "<span class=\"yomi-og-url\">{}</span></a></div>",
                escape(if site_name.is_empty() { url } else { site_name })
            ));
            html
        }
        _ => render_children(node, pds_url, did, base_url),
    }
}

/// Renders a Mochott TipTap document (`content`) to sanitized HTML.
///
/// Image `src`s pointing to `/api/image/<did>/<cid>` are rewritten to the author's PDS
/// `com.atproto.sync.getBlob` URL so the reader can load them directly.
#[must_use]
pub fn render_tiptap_html(
    content: &Value,
    pds_url: &str,
    did: &str,
    base_url: &str,
) -> String {
    let raw = render_node(content, pds_url, did, base_url);
    sanitize(&raw)
}

fn sanitize(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(["figure", "figcaption"])
        .add_tag_attributes("img", ["width", "height", "loading", "alt", "src", "title"])
        .add_tag_attributes("div", ["class"])
        .add_tag_attributes("a", ["class", "target", "href"])
        .add_tag_attributes("span", ["class"])
        .add_tag_attributes("p", ["style"])
        .add_tag_attributes("ol", ["start"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("h1", ["id"])
        .add_tag_attributes("h2", ["id"])
        .add_tag_attributes("h3", ["id"])
        .add_tag_attributes("h4", ["id"]);
    builder.clean(html).to_string()
}

/// Extracts plain text from a Mochott TipTap document (for search and language detection).
#[must_use]
pub fn tiptap_plain_text(content: &Value) -> String {
    let mut out = String::new();
    collect_text(content, &mut out);
    out
}

fn collect_text(node: &Value, out: &mut String) {
    if node.get("type").and_then(Value::as_str) == Some("text") {
        if let Some(text) = node.get("text").and_then(Value::as_str) {
            out.push_str(text);
        }
        return;
    }
    let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
    let mut child_out = String::new();
    if let Some(children) = node.get("content").and_then(Value::as_array) {
        for child in children {
            collect_text(child, &mut child_out);
        }
    }
    out.push_str(&child_out);
    if matches!(
        kind,
        "paragraph" | "heading" | "listItem" | "blockquote" | "codeBlock"
    ) {
        out.push('\n');
    }
}

/// Converts a limited Markdown subset (as produced by Yomi's editor) into a TipTap document
/// compatible with Mochott's `site.mochott.article.content`.
///
/// Supports headings, paragraphs, bullet/ordered lists, blockquotes, fenced code blocks,
/// horizontal rules, images, links, bold/italic/strike/inline code. Unknown syntax is kept
/// as plain paragraph text.
#[must_use]
pub fn markdown_to_tiptap(markdown: &str) -> Value {
    use serde_json::json;
    let mut blocks: Vec<Value> = Vec::new();
    let lines: Vec<&str> = markdown.lines().collect();
    let mut idx = 0;
    let mut paragraph: Vec<String> = Vec::new();
    let flush_paragraph = |paragraph: &mut Vec<String>, blocks: &mut Vec<Value>| {
        if paragraph.is_empty() {
            return;
        }
        let text = paragraph.join("\n");
        paragraph.clear();
        let content = inline_nodes(&text);
        blocks.push(json!({
            "type": "paragraph",
            "content": if content.is_empty() { json!([]) } else { Value::Array(content) },
        }));
    };
    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks);
            idx += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("```") {
            flush_paragraph(&mut paragraph, &mut blocks);
            let language = rest.trim().to_string();
            idx += 1;
            let mut code = String::new();
            while idx < lines.len() && !lines[idx].trim().starts_with("```") {
                code.push_str(lines[idx]);
                code.push('\n');
                idx += 1;
            }
            idx += 1; // skip closing fence
            let mut attrs = serde_json::Map::new();
            if !language.is_empty() {
                attrs.insert("language".to_string(), json!(language));
            }
            blocks.push(json!({
                "type": "codeBlock",
                "attrs": attrs,
                "content": [{"type": "text", "text": code}],
            }));
            continue;
        }
        if let Some(level) = heading_level(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            let text = trimmed.trim_start_matches('#').trim();
            let content = inline_nodes(text);
            blocks.push(json!({
                "type": "heading",
                "attrs": {"level": level},
                "content": content,
            }));
            idx += 1;
            continue;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(json!({"type": "horizontalRule"}));
            idx += 1;
            continue;
        }
        if trimmed.starts_with('>') {
            flush_paragraph(&mut paragraph, &mut blocks);
            let mut quote: Vec<String> = Vec::new();
            while idx < lines.len() {
                let t = lines[idx].trim();
                if let Some(rest) = t.strip_prefix('>') {
                    quote.push(rest.trim_start().to_string());
                    idx += 1;
                } else if t.is_empty() {
                    idx += 1;
                } else {
                    break;
                }
            }
            let content = inline_nodes(&quote.join("\n"));
            blocks.push(json!({
                "type": "blockquote",
                "content": [{"type": "paragraph", "content": content}],
            }));
            continue;
        }
        if let Some(item_text) = bullet_item(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            let mut items: Vec<Value> = Vec::new();
            let mut cursor = idx;
            let mut current = Some(item_text.to_string());
            while let Some(text) = current.take() {
                items.push(json!({
                    "type": "listItem",
                    "content": [{"type": "paragraph", "content": inline_nodes(&text)}],
                }));
                cursor += 1;
                if cursor < lines.len() {
                    let next = lines[cursor].trim();
                    if let Some(rest) = bullet_item(next) {
                        current = Some(rest.to_string());
                    }
                } else {
                    break;
                }
            }
            idx = cursor;
            blocks.push(json!({"type": "bulletList", "content": items}));
            continue;
        }
        if let Some((start, item_text)) = ordered_item(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            let mut items: Vec<Value> = Vec::new();
            let mut cursor = idx;
            let mut next_start = start;
            let mut current = Some(item_text.to_string());
            while let Some(text) = current.take() {
                items.push(json!({
                    "type": "listItem",
                    "content": [{"type": "paragraph", "content": inline_nodes(&text)}],
                }));
                cursor += 1;
                if cursor < lines.len() {
                    if let Some((_n, rest)) = ordered_item(lines[cursor].trim()) {
                        current = Some(rest.to_string());
                    }
                } else {
                    break;
                }
            }
            idx = cursor;
            blocks.push(json!({
                "type": "orderedList",
                "attrs": {"start": next_start},
                "content": items,
            }));
            next_start += 1;
            let _ = next_start;
            continue;
        }
        if let Some(alt_src) = standalone_image(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            let (alt, src) = alt_src;
            blocks.push(json!({
                "type": "image",
                "attrs": {"src": src, "alt": alt, "title": null},
            }));
            idx += 1;
            continue;
        }
        paragraph.push(trimmed.to_string());
        idx += 1;
    }
    flush_paragraph(&mut paragraph, &mut blocks);
    if blocks.is_empty() {
        blocks.push(json!({"type": "paragraph", "content": [{"type": "text", "text": ""}]}));
    }
    json!({"type": "doc", "content": blocks})
}

fn heading_level(line: &str) -> Option<u8> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line.chars().nth(hashes) == Some(' ') {
        Some(hashes as u8)
    } else {
        None
    }
}

fn bullet_item(line: &str) -> Option<&str> {
    for prefix in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some(rest.trim());
        }
    }
    None
}

fn ordered_item(line: &str) -> Option<(u64, &str)> {
    let digits_end = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_end == 0 {
        return None;
    }
    let rest = line.get(digits_end..)?;
    let rest = rest.strip_suffix(')').or_else(|| rest.strip_prefix('.'))?;
    let rest = rest.strip_prefix(' ')?;
    let num = line[..digits_end].parse().ok()?;
    Some((num, rest.trim()))
}

fn standalone_image(line: &str) -> Option<(String, String)> {
    let inner = line.strip_prefix("![")?.strip_suffix(')')?;
    let (alt, rest) = inner.split_once("](")?;
    let src = rest.trim();
    if !src.starts_with("http://") && !src.starts_with("https://") {
        return None;
    }
    Some((alt.to_string(), src.to_string()))
}

fn inline_nodes(text: &str) -> Vec<Value> {
    let mut nodes: Vec<Value> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut buffer = String::new();
    let flush_text = |buffer: &mut String, nodes: &mut Vec<Value>| {
        if !buffer.is_empty() {
            nodes.push(serde_json::json!({"type": "text", "text": buffer.clone()}));
            buffer.clear();
        }
    };
    while i < chars.len() {
        let c = chars[i];
        // Image inline is treated as link text fallback (block images are handled before).
        if c == '[' {
            if let Some(close) = find_char(&chars, i + 1, ']') {
                if close + 1 < chars.len() && chars[close + 1] == '(' {
                    if let Some(end) = find_char(&chars, close + 2, ')') {
                        let label: String = chars[i + 1..close].iter().collect();
                        let href: String = chars[close + 2..end].iter().collect();
                        flush_text(&mut buffer, &mut nodes);
                        nodes.push(serde_json::json!({
                            "type": "text",
                            "text": if label.is_empty() { href.clone() } else { label },
                            "marks": [{"type": "link", "attrs": {"href": href}}],
                        }));
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        if c == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if let Some(end) = find_pair(&chars, i + 2, '*') {
                flush_text(&mut buffer, &mut nodes);
                let inner: String = chars[i + 2..end].iter().collect();
                nodes.push(serde_json::json!({
                    "type": "text",
                    "text": inner,
                    "marks": [{"type": "bold"}],
                }));
                i = end + 2;
                continue;
            }
        }
        if c == '`' {
            if let Some(end) = find_pair(&chars, i + 1, '`') {
                flush_text(&mut buffer, &mut nodes);
                let inner: String = chars[i + 1..end].iter().collect();
                nodes.push(serde_json::json!({
                    "type": "text",
                    "text": inner,
                    "marks": [{"type": "code"}],
                }));
                i = end + 1;
                continue;
            }
        }
        if c == '~' && i + 1 < chars.len() && chars[i + 1] == '~' {
            if let Some(end) = find_pair(&chars, i + 2, '~') {
                flush_text(&mut buffer, &mut nodes);
                let inner: String = chars[i + 2..end].iter().collect();
                nodes.push(serde_json::json!({
                    "type": "text",
                    "text": inner,
                    "marks": [{"type": "strike"}],
                }));
                i = end + 2;
                continue;
            }
        }
        if c == '_' {
            if let Some(end) = find_pair(&chars, i + 1, '_') {
                if end > i + 1 {
                    flush_text(&mut buffer, &mut nodes);
                    let inner: String = chars[i + 1..end].iter().collect();
                    nodes.push(serde_json::json!({
                        "type": "text",
                        "text": inner,
                        "marks": [{"type": "italic"}],
                    }));
                    i = end + 1;
                    continue;
                }
            }
        }
        buffer.push(c);
        i += 1;
    }
    flush_text(&mut buffer, &mut nodes);
    nodes
}

fn find_char(chars: &[char], from: usize, target: char) -> Option<usize> {
    (from..chars.len()).find(|i| chars[*i] == target)
}

fn find_pair(chars: &[char], from: usize, target: char) -> Option<usize> {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == target && chars[i + 1] == target {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn render_tiptap_renders_basic_nodes_and_marks() {
        let doc = json!({
            "type": "doc",
            "content": [
                {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "見出し"}]},
                {"type": "paragraph", "content": [
                    {"type": "text", "text": "リンク"},
                    {"type": "text", "text": "Mion", "marks": [{"type": "link", "attrs": {"href": "https://example.com"}}]}
                ]},
                {"type": "linkCard", "attrs": {
                    "url": "https://github.com/rmc8/Mion",
                    "title": "GitHub - rmc8/Mion",
                    "description": "Contribute",
                    "siteName": "GitHub",
                    "image": "https://opengraph.githubassets.com/x"
                }}
            ]
        });
        let html = render_tiptap_html(&doc, "https://pds.example", "did:plc:test", "https://mochott.site/k");
        assert!(html.contains("<h2>見出し</h2>"));
        assert!(html.contains("href=\"https://example.com\""));
        assert!(html.contains("yomi-og-card"));
        assert!(html.contains("yomi-og-title"));
    }

    #[test]
    fn render_tiptap_rewrites_local_image_to_pds_blob() {
        let doc = json!({
            "type": "doc",
            "content": [{
                "type": "image",
                "attrs": {"src": "/api/image/did:plc:abc/bafkrei123", "alt": "alt", "width": 2000, "height": 1000}
            }]
        });
        let html = render_tiptap_html(&doc, "https://pds.example/", "did:plc:abc", "https://mochott.site");
        assert!(html.contains(
            "https://pds.example/xrpc/com.atproto.sync.getBlob?did=did:plc:abc&amp;cid=bafkrei123"
        ));
        assert!(html.contains("width=\"2000\""));
    }

    #[test]
    fn markdown_to_tiptap_converts_blocks_and_inlines() {
        let md = "# 見出し\n\n本文 **太字** と [リンク](https://example.com)\n\n- 一\n- 二\n\n```rust\nfn main() {}\n```\n\n![alt](https://example.com/a.png)\n";
        let doc = markdown_to_tiptap(md);
        let blocks = doc["content"].as_array().unwrap();
        assert_eq!(blocks[0]["type"], "heading");
        assert_eq!(blocks[0]["attrs"]["level"], 1);
        assert_eq!(blocks[1]["type"], "paragraph");
        assert_eq!(blocks[2]["type"], "bulletList");
        assert_eq!(blocks[2]["content"].as_array().unwrap().len(), 2);
        assert_eq!(blocks[3]["type"], "codeBlock");
        assert_eq!(blocks[3]["attrs"]["language"], "rust");
        assert_eq!(blocks[4]["type"], "image");
        assert_eq!(blocks[4]["attrs"]["src"], "https://example.com/a.png");
        let para = blocks[1]["content"].as_array().unwrap();
        assert!(para.iter().any(|n| n["marks"][0]["type"] == "bold"));
        assert!(para.iter().any(|n| n["marks"][0]["type"] == "link"));
    }

    #[test]
    fn tiptap_plain_text_keeps_text_and_line_breaks() {
        let doc = json!({
            "type": "doc",
            "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "一文目"}]},
                {"type": "paragraph", "content": [{"type": "text", "text": "二文目"}]}
            ]
        });
        assert_eq!(tiptap_plain_text(&doc), "一文目\n二文目\n");
    }
}
