//! Parser and TipTap-JSON → HTML renderer for Mochott (`site.mochott.*`) records.

mod markdown;
mod render;

pub use markdown::markdown_to_tiptap;
pub use render::{render_tiptap_html, tiptap_plain_text};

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
        let html = render_tiptap_html(
            &doc,
            "https://pds.example",
            "did:plc:test",
            "https://mochott.site/k",
        );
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
        let html = render_tiptap_html(
            &doc,
            "https://pds.example/",
            "did:plc:abc",
            "https://mochott.site",
        );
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
