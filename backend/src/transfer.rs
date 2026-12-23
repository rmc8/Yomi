use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::json;

use crate::db::{Database, DocumentFilter, DraftInput, DraftRecord};
use crate::error::AppError;

fn sanitize_filename(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn frontmatter_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn document_markdown(doc: &crate::db::DocumentRecord) -> String {
    let tags = serde_json::from_str::<Vec<String>>(doc.tags_json.as_deref().unwrap_or("[]"))
        .unwrap_or_default();
    let tags_value = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".to_string());
    format!(
        "---\ntitle: \"{}\"\nuri: \"{}\"\nurl: \"{}\"\npublished_at: \"{}\"\nlang: \"{}\"\ntags: {}\n---\n\n{}\n",
        frontmatter_string(&doc.title),
        frontmatter_string(&doc.uri),
        frontmatter_string(doc.canonical_url.as_deref().unwrap_or("")),
        frontmatter_string(&doc.published_at),
        frontmatter_string(doc.lang.as_deref().unwrap_or("")),
        tags_value,
        doc.text_content
            .as_deref()
            .or(doc.extracted_html.as_deref())
            .unwrap_or("")
    )
}

fn draft_markdown(draft: &DraftRecord) -> String {
    let tags = draft.tags_json.clone().unwrap_or_else(|| "[]".to_string());
    format!(
        "---\ntitle: \"{}\"\nslug: \"{}\"\ntags: {}\n---\n\n{}\n",
        frontmatter_string(&draft.title),
        frontmatter_string(draft.slug.as_deref().unwrap_or("")),
        tags,
        draft.body_markdown
    )
}

/// Exports cached documents and drafts to JSON or a Markdown ZIP archive in `dir`.
///
/// # Errors
///
/// Returns [`AppError`] if database reads or file writes fail.
pub fn export_data(db: &Database, dir: &Path, format: &str) -> Result<String, AppError> {
    std::fs::create_dir_all(dir).map_err(|err| AppError::Io(err.to_string()))?;
    let docs = db.list_documents(&DocumentFilter {
        scope: Some("all".to_string()),
        include_future: Some(true),
        limit: Some(5000),
        ..DocumentFilter::default()
    })?;
    let drafts = db.list_drafts()?;
    let stamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let full_docs: Vec<crate::db::DocumentRecord> = docs
        .iter()
        .filter_map(|doc| db.get_document(&doc.uri).ok())
        .collect();

    if format.eq_ignore_ascii_case("json") {
        let path = dir.join(format!("yomi-export-{stamp}.json"));
        let payload = json!({
            "exportedAt": Utc::now().to_rfc3339(),
            "documents": full_docs.iter().map(|doc| json!({
                "uri": doc.uri,
                "author_did": doc.author_did,
                "author_handle": doc.author_handle,
                "title": doc.title,
                "canonical_url": doc.canonical_url,
                "description": doc.description,
                "published_at": doc.published_at,
                "lang": doc.lang,
                "tags_json": doc.tags_json,
                "is_read": doc.is_read,
                "is_bookmarked": doc.is_bookmarked,
                "bookmarked_at": doc.bookmarked_at,
                "text_content": doc.text_content,
                "extracted_html": doc.extracted_html,
            })).collect::<Vec<_>>(),
            "drafts": drafts,
        });
        let text = serde_json::to_string_pretty(&payload)
            .map_err(|err| AppError::Io(format!("export json error: {err}")))?;
        std::fs::write(&path, text).map_err(|err| AppError::Io(err.to_string()))?;
        return Ok(path.to_string_lossy().into_owned());
    }

    let path = dir.join(format!("yomi-export-{stamp}.zip"));
    let file = std::fs::File::create(&path).map_err(|err| AppError::Io(err.to_string()))?;
    let mut archive = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for (idx, doc) in full_docs.iter().enumerate() {
        let name = format!(
            "documents/{:03}-{}.md",
            idx + 1,
            sanitize_filename(&doc.title)
        );
        archive
            .start_file(name, options)
            .map_err(|err| AppError::Io(err.to_string()))?;
        archive
            .write_all(document_markdown(doc).as_bytes())
            .map_err(|err| AppError::Io(err.to_string()))?;
    }
    for draft in &drafts {
        let name = format!(
            "drafts/{}-{}.md",
            sanitize_filename(&draft.title),
            draft.id
        );
        archive
            .start_file(name, options)
            .map_err(|err| AppError::Io(err.to_string()))?;
        archive
            .write_all(draft_markdown(draft).as_bytes())
            .map_err(|err| AppError::Io(err.to_string()))?;
    }
    let data = serde_json::to_string_pretty(&json!({
        "exportedAt": Utc::now().to_rfc3339(),
        "documents": full_docs.iter().map(|doc| json!({
            "uri": doc.uri,
            "title": doc.title,
            "canonical_url": doc.canonical_url,
            "published_at": doc.published_at,
            "tags_json": doc.tags_json,
        })).collect::<Vec<_>>(),
        "drafts": drafts,
    }))
    .map_err(|err| AppError::Io(format!("export data error: {err}")))?;
    archive
        .start_file("data.json", options)
        .map_err(|err| AppError::Io(err.to_string()))?;
    archive
        .write_all(data.as_bytes())
        .map_err(|err| AppError::Io(err.to_string()))?;
    archive
        .finish()
        .map_err(|err| AppError::Io(err.to_string()))?;
    Ok(path.to_string_lossy().into_owned())
}

struct ParsedMarkdown {
    title: Option<String>,
    slug: Option<String>,
    tags: Vec<String>,
    body: String,
}

fn parse_markdown(text: &str) -> ParsedMarkdown {
    let mut title = None;
    let mut slug = None;
    let mut tags = Vec::new();
    let mut body = text.to_string();
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some((front, content)) = rest.split_once("\n---\n") {
            body = content.to_string();
            for line in front.lines() {
                if let Some(value) = line.strip_prefix("title:") {
                    title = Some(value.trim().trim_matches('"').to_string());
                } else if let Some(value) = line.strip_prefix("slug:") {
                    slug = Some(value.trim().trim_matches('"').to_string());
                } else if let Some(value) = line.strip_prefix("tags:") {
                    let trimmed = value.trim().trim_start_matches('[').trim_end_matches(']');
                    tags = trimmed
                        .split(',')
                        .map(|t| t.trim().trim_matches('"').to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                }
            }
        }
    }
    if title.is_none() {
        let first_heading = body
            .lines()
            .find_map(|line| line.strip_prefix("# ").map(str::trim))
            .filter(|line| !line.is_empty())
            .map(str::to_string);
        title = first_heading;
    }
    ParsedMarkdown {
        title,
        slug,
        tags,
        body,
    }
}

fn collect_markdown_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), AppError> {
    let meta = std::fs::metadata(path).map_err(|err| AppError::Io(err.to_string()))?;
    if meta.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    for entry in std::fs::read_dir(path).map_err(|err| AppError::Io(err.to_string()))? {
        let entry = entry.map_err(|err| AppError::Io(err.to_string()))?;
        let child = entry.path();
        if child.is_dir() {
            collect_markdown_files(&child, out)?;
        } else if child
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
        {
            out.push(child);
        }
    }
    Ok(())
}

fn save_imported_draft(
    db: &Database,
    account_did: &str,
    title: &str,
    body: &str,
    slug: Option<&str>,
    tags: Vec<String>,
) -> Result<(), AppError> {
    let tags_json = if tags.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&tags).map_err(|err| AppError::Io(err.to_string()))?)
    };
    db.save_draft(&DraftInput {
        id: None,
        account_did: account_did.to_string(),
        target_site_ref: None,
        title: title.to_string(),
        slug: slug.map(str::to_string),
        body_markdown: body.to_string(),
        tags_json,
        description: None,
        cover_image_json: None,
        scheduled_at: None,
    })?;
    Ok(())
}

/// Imports Markdown files (single file or directory tree) as local drafts.
///
/// # Errors
///
/// Returns [`AppError`] if the path cannot be read or drafts cannot be saved.
pub fn import_markdown(db: &Database, path: &Path, account_did: &str) -> Result<usize, AppError> {
    let mut files = Vec::new();
    collect_markdown_files(path, &mut files)?;
    let mut count = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|err| AppError::Io(err.to_string()))?;
        let parsed = parse_markdown(&text);
        let untitled = crate::i18n::tf("error.untitled_draft", &[]);
        let fallback_title = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&untitled)
            .to_string();
        save_imported_draft(
            db,
            account_did,
            parsed.title.as_deref().unwrap_or(&fallback_title),
            &parsed.body,
            parsed.slug.as_deref(),
            parsed.tags,
        )?;
        count += 1;
    }
    Ok(count)
}

struct FeedEntry {
    title: String,
    content: String,
    link: Option<String>,
    date: Option<String>,
}

fn strip_html(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push('\n');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split("\n\n\n")
        .collect::<Vec<_>>()
        .join("\n\n")
        .trim()
        .to_string()
}

fn parse_feed(xml: &str) -> Vec<FeedEntry> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut entries = Vec::new();
    let mut in_item = false;
    let mut current_tag = String::new();
    let mut title = String::new();
    let mut content = String::new();
    let mut link = String::new();
    let mut date = String::new();
    let mut description = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "item" || name == "entry" {
                    in_item = true;
                    title.clear();
                    content.clear();
                    link.clear();
                    date.clear();
                    description.clear();
                }
                current_tag = name;
            }
            Ok(Event::Text(e)) if in_item => {
                let text = e.unescape().map(|c| c.into_owned()).unwrap_or_default();
                match current_tag.as_str() {
                    "title" => title.push_str(&text),
                    "content" | "encoded" => content.push_str(&text),
                    "description" | "summary" => description.push_str(&text),
                    "pubDate" | "published" | "updated" => date.push_str(&text),
                    "link" => {
                        if link.is_empty() {
                            link = text;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::CData(e)) if in_item => {
                let text = String::from_utf8_lossy(&e);
                if current_tag == "content" || current_tag == "encoded" || current_tag == "description" {
                    content.push_str(&text);
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "item" || name == "entry" {
                    if !title.trim().is_empty() || !content.trim().is_empty() {
                        let raw_content = if content.trim().is_empty() {
                            description.clone()
                        } else {
                            content.clone()
                        };
                        entries.push(FeedEntry {
                            title: title.trim().to_string(),
                            content: strip_html(&raw_content),
                            link: (!link.trim().is_empty()).then(|| link.trim().to_string()),
                            date: (!date.trim().is_empty()).then(|| date.trim().to_string()),
                        });
                    }
                    in_item = false;
                }
                current_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    entries
}

/// Imports WordPress WXR / RSS / Atom XML entries as local drafts.
///
/// # Errors
///
/// Returns [`AppError`] if the XML file cannot be read or drafts cannot be saved.
pub fn import_feed(db: &Database, path: &Path, account_did: &str) -> Result<usize, AppError> {
    let xml = std::fs::read_to_string(path).map_err(|err| AppError::Io(err.to_string()))?;
    let entries = parse_feed(&xml);
    let untitled = crate::i18n::tf("error.untitled_draft", &[]);
    let mut count = 0;
    for entry in entries {
        let slug = entry.link.as_deref().and_then(|url| {
            url::Url::parse(url)
                .ok()
                .and_then(|parsed| parsed.path_segments().and_then(|mut seg| seg.next_back()).map(str::to_string))
                .filter(|s| !s.is_empty())
        });
        let title = if entry.title.is_empty() {
            untitled.as_str()
        } else {
            &entry.title
        };
        let mut body = entry.content;
        if let Some(date) = entry.date.as_deref() {
            body.push_str(&format!("\n\n<!-- imported: {date} -->\n"));
        }
        save_imported_draft(db, account_did, title, &body, slug.as_deref(), Vec::new())?;
        count += 1;
    }
    Ok(count)
}

/// Imports WhiteWind blog entries from an actor's PDS as local drafts.
///
/// # Errors
///
/// Returns [`AppError`] if the PDS cannot be read or drafts cannot be saved.
pub async fn import_whitewind(
    db: &Database,
    client: &reqwest::Client,
    handle_or_did: &str,
    account_did: &str,
) -> Result<usize, AppError> {
    let entries = crate::atproto::list_whitewind_entries(client, handle_or_did).await?;
    let untitled = crate::i18n::tf("error.untitled_draft", &[]);
    let mut count = 0;
    for (title, content, created_at) in entries {
        let mut body = content;
        if !created_at.is_empty() {
            body.push_str(&format!("\n\n<!-- whitewind: {created_at} -->\n"));
        }
        let title = if title.trim().is_empty() {
            untitled.as_str()
        } else {
            title.trim()
        };
        save_imported_draft(db, account_did, title, &body, None, Vec::new())?;
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_import_and_export_should_work() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("yomi-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).map_err(|err| AppError::Io(err.to_string()))?;
        let md_path = dir.join("sample.md");
        std::fs::write(
            &md_path,
            "---\ntitle: \"取り込みテスト\"\nslug: \"imported\"\ntags: [\"diary\"]\n---\n\n本文です\n",
        )
        .map_err(|err| AppError::Io(err.to_string()))?;

        let db = Database::open_in_memory()?;
        let count = import_markdown(&db, &md_path, "local")?;
        assert_eq!(count, 1);
        let drafts = db.list_drafts()?;
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].title, "取り込みテスト");
        assert_eq!(drafts[0].slug.as_deref(), Some("imported"));
        assert!(drafts[0].body_markdown.contains("本文です"));
        let versions = db.list_draft_versions(&drafts[0].id)?;
        assert_eq!(versions.len(), 1);

        db.seed_mock_data_if_empty()?;
        let json_path = export_data(&db, &dir, "json")?;
        assert!(std::path::Path::new(&json_path).exists());
        let zip_path = export_data(&db, &dir, "zip")?;
        assert!(std::path::Path::new(&zip_path).exists());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn feed_import_should_parse_rss_entries() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("yomi-feed-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).map_err(|err| AppError::Io(err.to_string()))?;
        let xml_path = dir.join("feed.xml");
        std::fs::write(
            &xml_path,
            "<rss><channel><item><title>RSS記事</title><link>https://example.com/post-1</link><description>本文テキスト</description></item></channel></rss>",
        )
        .map_err(|err| AppError::Io(err.to_string()))?;
        let db = Database::open_in_memory()?;
        let count = import_feed(&db, &xml_path, "local")?;
        assert_eq!(count, 1);
        let drafts = db.list_drafts()?;
        assert_eq!(drafts[0].title, "RSS記事");
        assert!(drafts[0].body_markdown.contains("本文テキスト"));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
