//! Renderers for the open-union `content` formats embedded in `site.standard.document`
//! records: Leaflet (`pub.leaflet.content`), PCKT (`blog.pckt.content`), Offprint
//! (`app.offprint.content`), Logue (`is.logue.content`), SkyPress
//! (`blog.skypress.content.gutenberg`), and Lemma (`pub.lemma.blog.entry`).
//!
//! All of them annotate plain text with UTF-8 byte-indexed facets (`index.byteStart`/
//! `byteEnd` + `features[]`). Blocks live in `pages[].blocks[].block` (Leaflet) or
//! `items[]` (PCKT/Offprint/Logue), or `blocks[]` (SkyPress).

mod leaflet;
mod logue;
mod markdown;
mod offprint;
mod pckt;
mod skypress;

pub use markdown::render_markdown_text;

use serde_json::Value;

use leaflet::render_leaflet;
use logue::render_logue;
use markdown::render_lemma;
use offprint::render_offprint;
use pckt::render_pckt;
use skypress::render_skypress;

/// Renders a `site.standard.document.content` union value to sanitized HTML when it is a
/// known non-markdown format. Returns `None` for unknown or markdown content.
#[must_use]
pub fn render_standard_content(content: &Value, pds_url: &str, did: &str) -> Option<String> {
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

pub(super) fn sanitize(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags([
            "figure",
            "figcaption",
            "mark",
            "del",
            "u",
            "table",
            "thead",
            "tbody",
            "tr",
            "th",
            "td",
        ])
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

pub(super) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(super) fn blob_url(blob: &Value, pds_url: &str, did: &str) -> Option<String> {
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
            let (Some(start), Some(end)) = (
                facet
                    .pointer("/index/byteStart")
                    .and_then(Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok()),
                facet
                    .pointer("/index/byteEnd")
                    .and_then(Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok()),
            ) else {
                continue;
            };
            if start >= end
                || end > bytes.len()
                || !plaintext.is_char_boundary(start)
                || !plaintext.is_char_boundary(end)
            {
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
        let Some(segment) = plaintext.get(from..to) else {
            continue;
        };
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

fn dims(ratio: Option<&Value>) -> (Option<u64>, Option<u64>) {
    let Some(ratio) = ratio else {
        return (None, None);
    };
    (
        ratio.get("width").and_then(Value::as_u64),
        ratio.get("height").and_then(Value::as_u64),
    )
}

fn render_link_card(
    url: &str,
    title: &str,
    description: &str,
    site_name: &str,
    image: &str,
) -> String {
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
        let html =
            render_standard_content(&content, "https://pds.example", "did:plc:test").unwrap();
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
        let html =
            render_standard_content(&offprint, "https://pds.example", "did:plc:test").unwrap();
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
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<a href=\"https://example.com\""));
        assert!(html.contains("<ul><li>one</li><li>two</li></ul>"));
        assert!(html.contains("<code class=\"language-rust\">"));
    }
}
