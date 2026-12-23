use serde_json::Value;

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
