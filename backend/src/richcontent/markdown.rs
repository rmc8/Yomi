use serde_json::Value;

use super::{escape, sanitize};

pub(super) fn render_lemma(content: &Value) -> String {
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
            html.push_str(&format!(
                "<blockquote><p>{}</p></blockquote>",
                inline_markdown(rest)
            ));
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            flush(&mut paragraph, &mut html);
            html.push_str("<ul>");
            html.push_str(&format!("<li>{}</li>", inline_markdown(rest)));
            while let Some(next) = lines.peek() {
                let next_trimmed = next.trim();
                if let Some(item) = next_trimmed
                    .strip_prefix("- ")
                    .or_else(|| next_trimmed.strip_prefix("* "))
                {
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
            if !marker.is_empty() && marker.chars().all(|c| c.is_ascii_digit()) {
                flush(&mut paragraph, &mut html);
                html.push_str("<ol>");
                html.push_str(&format!("<li>{}</li>", inline_markdown(rest)));
                while let Some(next) = lines.peek() {
                    let next_trimmed = next.trim();
                    if let Some((m, r)) = next_trimmed.split_once(". ") {
                        if !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()) {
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
