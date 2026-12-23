use tauri::{Manager, State};

use crate::db::{Database, DocumentRecord};
use crate::error::AppError;

fn hash_url(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn touch_file(path: &std::path::Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

/// Evicts least-recently-used cached images until the directory fits under `max_bytes`.
fn evict_image_cache(dir: &std::path::Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = Vec::new();
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        total = total.saturating_add(meta.len());
        files.push((modified, meta.len(), entry.path()));
    }
    if total <= max_bytes {
        return;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, size, path) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// Downloads and caches an image in the app cache directory with a 200MB LRU cap.
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] for disallowed URLs, or [`AppError`] on network/IO failure.
#[tauri::command]
pub async fn image_cache_fetch(
    app: tauri::AppHandle,
    http: State<'_, reqwest::Client>,
    url: String,
) -> Result<String, AppError> {
    crate::reader::validate_external_url(&url)?;
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("images");
    std::fs::create_dir_all(&dir).map_err(|err| AppError::Io(err.to_string()))?;
    let hash = hash_url(&url);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&hash) {
                let path = entry.path();
                touch_file(&path);
                return Ok(path.to_string_lossy().into_owned());
            }
        }
    }
    let response = http
        .get(&url)
        .send()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| AppError::Network(err.to_string()))?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = response
        .bytes()
        .await
        .map_err(|err| AppError::Network(err.to_string()))?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::InvalidInput(crate::i18n::tf(
            "error.image_too_large_10mb",
            &[],
        )));
    }
    let ext = match content_type.as_str() {
        t if t.contains("image/jpeg") => "jpg",
        t if t.contains("image/png") => "png",
        t if t.contains("image/webp") => "webp",
        t if t.contains("image/gif") => "gif",
        t if t.contains("image/avif") => "avif",
        t if t.contains("image/svg") => "svg",
        _ => "img",
    };
    let path = dir.join(format!("{hash}.{ext}"));
    std::fs::write(&path, &bytes).map_err(|err| AppError::Io(err.to_string()))?;
    evict_image_cache(&dir, 200 * 1024 * 1024);
    Ok(path.to_string_lossy().into_owned())
}

/// Fetches Open Graph link preview metadata for an external URL (OGP cards).
///
/// # Errors
///
/// Returns [`AppError::InvalidUrl`] for disallowed URLs, or [`AppError::Network`] on failure.
#[tauri::command]
pub async fn link_preview(
    http: State<'_, reqwest::Client>,
    url: String,
) -> Result<crate::reader::LinkPreview, AppError> {
    crate::reader::fetch_link_preview(http.inner(), &url).await
}

/// Fetches and extracts reader content for a URL-only document using `dom_smoothie` + `ammonia`.
///
/// # Errors
///
/// Returns [`AppError`] if the document lacks a valid URL, network fetch fails, or parsing fails.
#[tauri::command]
pub async fn documents_fetch_reader(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    uri: String,
) -> Result<DocumentRecord, AppError> {
    let doc = db.get_document(&uri)?;
    let url = doc
        .canonical_url
        .as_deref()
        .ok_or_else(|| AppError::InvalidUrl(crate::i18n::tf("error.no_canonical_url", &[])))?;
    let extracted = crate::reader::fetch_and_extract(&http, url).await?;
    db.update_extracted_content(&uri, &extracted.sanitized_html, &extracted.text_content)?;
    db.get_document(&uri)
}
