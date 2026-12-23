//! Renderers for the open-union `content` formats embedded in `site.standard.document`
//! records: Leaflet (`pub.leaflet.content`), PCKT (`blog.pckt.content`), and Offprint
//! (`app.offprint.content`).
//!
//! All three annotate plain text with UTF-8 byte-indexed facets (`index.byteStart`/
//! `byteEnd` + `features[]`). Blocks live in `pages[].blocks[].block` (Leaflet) or
//! `items[]` (PCKT/Offprint).

use serde_json::Value;

/// Renders a `site.standard.document.content` union value to sanitized HTML when it is a
/// known non-markdown format. Returns `None` for unknown or markdown content.
#[must_use]
pub fn render_standard_content(
    content: &Value,
    pds_url: &str,
    did: &str,
) -> Option<String> {
    let content_type = content.get("$type").and_then(Value::as_str)?;
    let raw = match content_type {
        "pub.leaflet.content" => render_leaflet(content, pds_url, did),
        "blog.pckt.content" => render_pckt(content, pds_url, did),
        "app.offprint.content" => render_offprint(content, pds_url, did),
        "is.logue.content" => render_logue(content, pds_url, did),
        "blog.skypress.content.gutenberg" => render_skypress(content),
        "pub.lemma.blog.entry" => render_lemma(content),
        _ => return None,
    };
    Some(sanitize(&raw))
}

fn sanitize(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(["figure", "figcaption", "mark", "del", "u", "table", "thead", "tbody", "tr", "th", "td"])
        .add_tag_attributes("img", ["width", "height", "loading", "alt", "src", "title"])
        .add_tag_attributes("div", ["class"])
        .add_tag_attributes("a", ["class", "target", "href"])
        .add_tag_attributes("span", ["class"])
        .add_tag_attributes("p", ["style"])
        .add_tag_attributes("ol", ["start"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("th", ["align"])
        .add_tag_attributes("td", ["align"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tags(["input"]);
    builder.clean(html).to_string()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn blob_url(blob: &Value, pds_url: &str, did: &str) -> Option<String> {
    let cid = blob
        .get("ref")
        .and_then(|r| r.get("$link"))
        .and_then(Value::as_str)
        .or_else(|| blob.get("cid").and_then(Value::as_str))?;
    Some(format!(
        "{}/xrpc/com.atproto.sync.getBlob?did={}&cid={cid}",
        pds_url.trim_end_matches('/'),
        did
    ))
}

/// Renders plaintext with byte-indexed facet annotations into HTML.
///
/// Splits the text at every facet boundary and wraps each segment with its active marks in a
/// fixed nesting order (link outside, emphasis inside), so overlapping facets stay balanced.
fn render_faceted(plaintext: &str, facets: Option<&Value>) -> String {
    let bytes = plaintext.as_bytes();
    // Active mark kinds per byte range: (start, end, kind, href).
    let mut marks: Vec<(usize, usize, &'static str, Option<String>)> = Vec::new();
    if let Some(facets) = facets.and_then(Value::as_array) {
        for facet in facets {
            let Some(start) = facet
                .pointer("/index/byteStart")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
            else {
                continue;
            };
            let Some(end) = facet
                .pointer("/index/byteEnd")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
            else {
                continue;
            };
            if start >= end || end > bytes.len() {
                continue;
            }
            if let Some(features) = facet.get("features").and_then(Value::as_array) {
                for feature in features {
                    let ftype = feature.get("$type").and_then(Value::as_str).unwrap_or("");
                    let kind = ftype.rsplit('#').next().unwrap_or("");
                    match kind {
                        "link" => {
                            if let Some(uri) = feature.get("uri").and_then(Value::as_str) {
                                marks.push((start, end, "link", Some(uri.to_string())));
                            }
                        }
                        "bold" => marks.push((start, end, "bold", None)),
                        "italic" => marks.push((start, end, "italic", None)),
                        "underline" => marks.push((start, end, "underline", None)),
                        "strikethrough" => marks.push((start, end, "strikethrough", None)),
                        "code" => marks.push((start, end, "code", None)),
                        "highlight" => marks.push((start, end, "highlight", None)),
                        "webMention" | "mention" | "didMention" | "atMention" => {
                            let uri = feature
                                .get("uri")
                                .and_then(Value::as_str)
                                .or_else(|| feature.get("did").and_then(Value::as_str));
                            if let Some(uri) = uri {
                                let href = if uri.starts_with("http") || uri.starts_with("did:") {
                                    if uri.starts_with("did:") {
                                        format!("https://bsky.app/profile/{uri}")
                                    } else {
                                        uri.to_string()
                                    }
                                } else {
                                    format!("https://bsky.app/profile/{uri}")
                                };
                                marks.push((start, end, "link", Some(href)));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if marks.is_empty() {
        return escape(plaintext);
    }
    // Boundaries include 0, len, and all facet edges; segment per pair.
    let mut bounds: Vec<usize> = marks.iter().flat_map(|(s, e, _, _)| [*s, *e]).collect();
    bounds.push(0);
    bounds.push(bytes.len());
    bounds.sort_unstable();
    bounds.dedup();
    let mut out = String::new();
    for pair in bounds.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if from >= to {
            continue;
        }
        let segment = std::str::from_utf8(&bytes[from..to]).unwrap_or("");
        let mut links: Option<&str> = None;
        let mut has = [false; 6]; // bold, italic, underline, strike, code, mark
        for (s, e, kind, href) in &marks {
            if *s <= from && *e >= to {
                match *kind {
                    "link" => links = Some(href.as_deref().unwrap_or("")),
                    "bold" => has[0] = true,
                    "italic" => has[1] = true,
                    "underline" => has[2] = true,
                    "strikethrough" => has[3] = true,
                    "code" => has[4] = true,
                    "highlight" => has[5] = true,
                    _ => {}
                }
            }
        }
        let mut piece = escape(segment);
        if has[4] {
            piece = format!("<code>{piece}</code>");
        }
        if has[3] {
            piece = format!("<del>{piece}</del>");
        }
        if has[2] {
            piece = format!("<u>{piece}</u>");
        }
        if has[1] {
            piece = format!("<em>{piece}</em>");
        }
        if has[0] {
            piece = format!("<strong>{piece}</strong>");
        }
        if has[5] {
            piece = format!("<mark>{piece}</mark>");
        }
        if let Some(href) = links.filter(|h| !h.is_empty()) {
            piece = format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{piece}</a>",
                escape(href)
            );
        }
        out.push_str(&piece);
    }
    out
}

fn render_leaflet(content: &Value, pds_url: &str, did: &str) -> String {
    let mut html = String::new();
    let pages = content
        .get("pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for page in pages {
        let doc = if page.get("blocks").is_some() {
            page
        } else {
            continue;
        };
        if let Some(blocks) = doc.get("blocks").and_then(Value::as_array) {
            for wrapper in blocks {
                let block = wrapper.get("block").unwrap_or(wrapper);
                html.push_str(&render_leaflet_block(block, pds_url, did));
            }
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
            format!("<h{level}>{}</h{level}>", render_faceted(text, block.get("facets")))
        }
        "blockquote" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<blockquote><p>{}</p></blockquote>", render_faceted(text, block.get("facets")))
        }
        "horizontalRule" => "<hr>".to_string(),
        "code" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            let lang = block
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or("");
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
            let description = block.get("description").and_then(Value::as_str).unwrap_or("");
            let image = block.get("previewImage").and_then(Value::as_str).unwrap_or("");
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

fn dims(ratio: Option<&Value>) -> (Option<u64>, Option<u64>) {
    let Some(ratio) = ratio else {
        return (None, None);
    };
    (
        ratio.get("width").and_then(Value::as_u64),
        ratio.get("height").and_then(Value::as_u64),
    )
}

fn render_link_card(url: &str, title: &str, description: &str, site_name: &str, image: &str) -> String {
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

fn render_pckt(content: &Value, pds_url: &str, did: &str) -> String {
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
            let level = block.get("level").and_then(Value::as_u64).unwrap_or(2).clamp(1, 6);
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<h{level}>{}</h{level}>", render_faceted(text, block.get("facets")))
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
            let description = block.get("description").and_then(Value::as_str).unwrap_or("");
            let image = block.get("previewImage").and_then(Value::as_str).unwrap_or("");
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
                    let checked = item.get("checked").and_then(Value::as_bool).unwrap_or(false);
                    let mut inner = String::new();
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for c in content {
                            inner.push_str(&render_pckt_block(c, pds_url, did));
                        }
                    }
                    out.push_str(&format!("<li>{} {inner}</li>", if checked { "☑" } else { "☐" }));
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
        "tableHeader" => format!("<th>{}</th>", block.get("plaintext").and_then(Value::as_str).unwrap_or("")),
        "tableCell" => format!("<td>{}</td>", block.get("plaintext").and_then(Value::as_str).unwrap_or("")),
        _ => String::new(),
    }
}

fn render_offprint(content: &Value, pds_url: &str, did: &str) -> String {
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
            let level = block.get("level").and_then(Value::as_u64).unwrap_or(2).clamp(1, 6);
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<h{level}>{}</h{level}>", render_faceted(text, block.get("facets")))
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
            format!("<pre><code class=\"language-math\">{}</code></pre>", escape(tex))
        }
        "horizontalRule" => "<hr>".to_string(),
        "callout" => {
            let emoji = block.get("emoji").and_then(Value::as_str).unwrap_or("");
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            let faceted = render_faceted(text, block.get("facets"));
            format!("<blockquote><p>{} {faceted}</p></blockquote>", escape(emoji))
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
                        Some(other) => inner.push_str(&render_offprint_block(other, pds_url, did)),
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
            let description = block.get("description").and_then(Value::as_str).unwrap_or("");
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

// ── Logue (`is.logue.content`) ───────────────────────────────────────────────

fn render_logue(content: &Value, pds_url: &str, did: &str) -> String {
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
            format!("<h{level}>{}</h{level}>", render_faceted(text, block.get("facets")))
        }
        "blockquote" => {
            let text = block.get("plaintext").and_then(Value::as_str).unwrap_or("");
            format!("<blockquote><p>{}</p></blockquote>", render_faceted(text, block.get("facets")))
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

// ── SkyPress (`blog.skypress.content.gutenberg`) ─────────────────────────────

fn render_skypress(content: &Value) -> String {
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
            let ordered = attrs.get("ordered").and_then(Value::as_bool).unwrap_or(false);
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
                format!("<blockquote>{inner}<footer>— {}</footer></blockquote>", escape(citation))
            }
        }
        "core/code" | "core/preformatted" => {
            let content = attrs.get("content").and_then(Value::as_str).unwrap_or("");
            let text = content.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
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

// ── Lemma (`pub.lemma.blog.entry`) ───────────────────────────────────────────

fn render_lemma(content: &Value) -> String {
    let text = content.get("content").and_then(Value::as_str).unwrap_or("");
    if text.trim().is_empty() {
        return String::new();
    }
    minimal_markdown_html(text)
}

/// Public entry for content stored as plain Markdown (Lemma, GreenGale). Returns sanitized HTML.
#[must_use]
pub fn render_markdown_text(markdown: &str) -> String {
    let raw = minimal_markdown_html(markdown);
    sanitize(&raw)
}

/// Small Markdown→HTML converter for content fields stored as Markdown (Lemma posts).
/// Covers headings, paragraphs, fenced code, blockquotes, ordered/unordered lists, horizontal
/// rules, and inline bold/italic/code/link/strikethrough.
fn minimal_markdown_html(source: &str) -> String {
    let mut html = String::new();
    let mut lines = source.lines().peekable();
    let mut paragraph: Vec<String> = Vec::new();
    let flush = |paragraph: &mut Vec<String>, html: &mut String| {
        if !paragraph.is_empty() {
            html.push_str(&format!("<p>{}</p>", inline_markdown(&paragraph.join(" "))));
            paragraph.clear();
        }
    };
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut paragraph, &mut html);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("```") {
            flush(&mut paragraph, &mut html);
            let lang = rest.trim();
            let class = if lang.is_empty() {
                String::new()
            } else {
                format!(" class=\"language-{}\"", escape(lang))
            };
            let mut code = String::new();
            for code_line in lines.by_ref() {
                if code_line.trim().starts_with("```") {
                    break;
                }
                code.push_str(code_line);
                code.push('\n');
            }
            html.push_str(&format!("<pre><code{class}>{}</code></pre>", escape(&code)));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            flush(&mut paragraph, &mut html);
            html.push_str(&format!("<h3>{}</h3>", inline_markdown(rest)));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            flush(&mut paragraph, &mut html);
            html.push_str(&format!("<h2>{}</h2>", inline_markdown(rest)));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            flush(&mut paragraph, &mut html);
            html.push_str(&format!("<h1>{}</h1>", inline_markdown(rest)));
            continue;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            flush(&mut paragraph, &mut html);
            html.push_str("<hr>");
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("> ") {
            flush(&mut paragraph, &mut html);
            html.push_str(&format!("<blockquote><p>{}</p></blockquote>", inline_markdown(rest)));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            flush(&mut paragraph, &mut html);
            html.push_str("<ul>");
            html.push_str(&format!("<li>{}</li>", inline_markdown(rest)));
            while let Some(next) = lines.peek() {
                let next_trimmed = next.trim();
                if let Some(item) = next_trimmed.strip_prefix("- ").or_else(|| next_trimmed.strip_prefix("* ")) {
                    html.push_str(&format!("<li>{}</li>", inline_markdown(item)));
                    lines.next();
                } else {
                    break;
                }
            }
            html.push_str("</ul>");
            continue;
        }
        // Ordered list item
        if let Some((marker, rest)) = trimmed.split_once(". ") {
            if marker.chars().all(|c| c.is_ascii_digit()) && !marker.is_empty() {
                flush(&mut paragraph, &mut html);
                html.push_str("<ol>");
                html.push_str(&format!("<li>{}</li>", inline_markdown(rest)));
                while let Some(next) = lines.peek() {
                    let next_trimmed = next.trim();
                    if let Some((m, r)) = next_trimmed.split_once(". ") {
                        if m.chars().all(|c| c.is_ascii_digit()) && !m.is_empty() {
                            html.push_str(&format!("<li>{}</li>", inline_markdown(r)));
                            lines.next();
                            continue;
                        }
                    }
                    break;
                }
                html.push_str("</ol>");
                continue;
            }
        }
        paragraph.push(trimmed.to_string());
    }
    flush(&mut paragraph, &mut html);
    html
}

fn inline_markdown(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => {
                let mut code = String::new();
                while let Some(&n) = chars.peek() {
                    if n == '`' {
                        chars.next();
                        break;
                    }
                    code.push(n);
                    chars.next();
                }
                out.push_str(&format!("<code>{}</code>", escape(&code)));
            }
            '[' => {
                // [text](url)
                let mut label = String::new();
                let mut closed = false;
                while let Some(n) = chars.next() {
                    if n == ']' {
                        closed = true;
                        break;
                    }
                    label.push(n);
                }
                if closed && chars.peek() == Some(&'(') {
                    chars.next();
                    let mut url = String::new();
                    while let Some(n) = chars.next() {
                        if n == ')' {
                            break;
                        }
                        url.push(n);
                    }
                    out.push_str(&format!(
                        "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{}</a>",
                        escape(&url),
                        inline_markdown(&label)
                    ));
                } else {
                    out.push('[');
                    out.push_str(&escape(&label));
                }
            }
            '*' | '_' => {
                let marker = c;
                let double = chars.peek() == Some(&marker);
                if double {
                    chars.next();
                    let mut inner = String::new();
                    let mut found = false;
                    while let Some(n) = chars.next() {
                        if n == marker && chars.peek() == Some(&marker) {
                            chars.next();
                            found = true;
                            break;
                        }
                        inner.push(n);
                    }
                    if found {
                        out.push_str(&format!("<strong>{}</strong>", escape(&inner)));
                    } else {
                        out.push_str(&escape(&format!("{marker}{marker}{inner}")));
                    }
                } else {
                    let mut inner = String::new();
                    let mut found = false;
                    while let Some(n) = chars.next() {
                        if n == marker {
                            found = true;
                            break;
                        }
                        inner.push(n);
                    }
                    if found && !inner.is_empty() {
                        out.push_str(&format!("<em>{}</em>", escape(&inner)));
                    } else {
                        out.push(marker);
                        out.push_str(&escape(&inner));
                    }
                }
            }
            '~' if chars.peek() == Some(&'~') => {
                chars.next();
                let mut inner = String::new();
                let mut found = false;
                while let Some(n) = chars.next() {
                    if n == '~' && chars.peek() == Some(&'~') {
                        chars.next();
                        found = true;
                        break;
                    }
                    inner.push(n);
                }
                if found {
                    out.push_str(&format!("<del>{}</del>", escape(&inner)));
                } else {
                    out.push_str("~~");
                    out.push_str(&escape(&inner));
                }
            }
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_leaflet_blocks_with_facets_and_blob_images() {
        let content = json!({
            "$type": "pub.leaflet.content",
            "pages": [{
                "$type": "pub.leaflet.pages.linearDocument",
                "blocks": [
                    {"block": {"$type": "pub.leaflet.blocks.header", "level": 2, "plaintext": "見出し"}},
                    {"block": {"$type": "pub.leaflet.blocks.text", "plaintext": "Hello World",
                        "facets": [{"index": {"byteStart": 0, "byteEnd": 5}, "features": [{"$type": "pub.leaflet.richtext.facet#bold"}]}]}},
                    {"block": {"$type": "pub.leaflet.blocks.image", "image": {"ref": {"$link": "bafkreiabc"}, "size": 1, "mimeType": "image/webp"}, "aspectRatio": {"width": 10, "height": 5}, "alt": "pic"}}
                ]
            }]
        });
        let html = render_standard_content(&content, "https://pds.example", "did:plc:test").unwrap();
        assert!(html.contains("<h2>見出し</h2>"));
        assert!(html.contains("<strong>Hello</strong> World"));
        assert!(html.contains("getBlob?did=did:plc:test&amp;cid=bafkreiabc"));
    }

    #[test]
    fn renders_pckt_and_offprint_text_with_links() {
        let pckt = json!({
            "$type": "blog.pckt.content",
            "items": [{"$type": "blog.pckt.block.text", "plaintext": "See site",
                "facets": [{"index": {"byteStart": 4, "byteEnd": 8}, "features": [{"$type": "blog.pckt.richtext.facet#link", "uri": "https://example.com"}]}]}]
        });
        let html = render_standard_content(&pckt, "https://pds.example", "did:plc:test").unwrap();
        assert!(html.contains("<a href=\"https://example.com\""));
        assert!(html.contains(">site</a>"));

        let offprint = json!({
            "$type": "app.offprint.content",
            "items": [
                {"$type": "app.offprint.block.heading", "level": 1, "plaintext": "Title"},
                {"$type": "app.offprint.block.bulletList", "children": [
                    {"content": {"$type": "app.offprint.block.text", "plaintext": "one"}},
                    {"content": {"$type": "app.offprint.block.text", "plaintext": "two"}}
                ]}
            ]
        });
        let html = render_standard_content(&offprint, "https://pds.example", "did:plc:test").unwrap();
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<li><p>one</p></li>"));
    }

    #[test]
    fn returns_none_for_markdown_content() {
        let content = json!({"$type": "at.markpub.markdown"});
        assert!(render_standard_content(&content, "u", "d").is_none());
    }

    #[test]
    fn renders_logue_content_with_lists_and_image() {
        let content = json!({
            "$type": "is.logue.content",
            "items": [
                {"$type": "is.logue.block.image", "image": {"ref": {"$link": "bafkrei"}, "size": 1, "mimeType": "image/jpeg"}, "aspectRatio": {"width": 10, "height": 5}},
                {"$type": "is.logue.block.text", "plaintext": "Hello", "facets": [{"index": {"byteStart": 0, "byteEnd": 5}, "features": [{"$type": "is.logue.richtext.facet#bold"}]}]},
                {"$type": "is.logue.block.unorderedList", "content": [{"$type": "is.logue.block.listItem", "content": [{"$type": "is.logue.block.text", "plaintext": "Item"}]}]}
            ]
        });
        let html = render_standard_content(&content, "https://pds.example", "did:plc:x").unwrap();
        assert!(html.contains("<strong>Hello</strong>"));
        assert!(html.contains("<ul><li><p>Item</p></li></ul>"));
        assert!(html.contains("com.atproto.sync.getBlob?did=did:plc:x&amp;cid=bafkrei"));
    }

    #[test]
    fn renders_skypress_gutenberg_blocks() {
        let content = json!({
            "$type": "blog.skypress.content.gutenberg",
            "blocks": [
                {"name": "core/heading", "attributes": {"level": 2, "content": "Heading"}},
                {"name": "core/paragraph", "attributes": {"content": "<strong>Bold</strong>"}},
                {"name": "core/list", "attributes": {"ordered": true}, "innerBlocks": [
                    {"name": "core/list-item", "attributes": {"content": "One"}}
                ]},
                {"name": "core/quote", "attributes": {"citation": "Author"}, "innerBlocks": [
                    {"name": "core/paragraph", "attributes": {"content": "Quoted"}}
                ]},
                {"name": "core/code", "attributes": {"content": "line1<br>line2"}},
                {"name": "core/image", "attributes": {"url": "https://img.example/a.png", "alt": "A", "caption": "Cap"}},
                {"name": "core/separator"}
            ]
        });
        let html = render_standard_content(&content, "u", "d").unwrap();
        assert!(html.contains("<h2>Heading</h2>"));
        assert!(html.contains("<strong>Bold</strong>"));
        assert!(html.contains("<ol><li>One</li></ol>"));
        assert!(html.contains("<blockquote><p>Quoted</p><footer>— Author</footer></blockquote>"));
        assert!(html.contains("<pre><code>line1\nline2</code></pre>"));
        assert!(html.contains("<figcaption>Cap</figcaption>"));
        assert!(html.contains("<hr>"));
    }

    #[test]
    fn renders_lemma_markdown() {
        let content = json!({
            "$type": "pub.lemma.blog.entry",
            "content": "# Title\n\nSome **bold** and [a link](https://example.com).\n\n- one\n- two\n\n```rust\nfn main() {}\n```"
        });
        let html = render_standard_content(&content, "u", "d").unwrap();
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<strong>bold</strong>") || html.contains("<em>bold</em>"));
        assert!(html.contains("<a href=\"https://example.com\""));
        assert!(html.contains("<ul><li>one</li><li>two</li></ul>"));
        assert!(html.contains("<code class=\"language-rust\">"));
    }
}

