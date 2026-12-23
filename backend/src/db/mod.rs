mod schema;

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use self::schema::SCHEMA_SQL;
use crate::error::AppError;

/// Thread-safe SQLite database wrapper managed by Tauri state.
pub struct Database {
    conn: Mutex<Connection>,
}

/// Summary and content record for a local draft stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftRecord {
    pub id: String,
    pub account_did: String,
    pub target_site_ref: Option<String>,
    pub remote_uri: Option<String>,
    pub title: String,
    pub slug: Option<String>,
    pub body_markdown: String,
    pub tags_json: Option<String>,
    pub description: Option<String>,
    pub cover_image_json: Option<String>,
    pub scheduled_at: Option<String>,
    pub updated_at: String,
}

/// A saved snapshot of a draft for local version history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftVersion {
    pub id: String,
    pub draft_id: String,
    pub title: String,
    pub slug: Option<String>,
    pub body_markdown: String,
    pub tags_json: Option<String>,
    pub created_at: String,
}

/// Input payload for creating or updating a local draft.
#[derive(Debug, Clone, Deserialize)]
pub struct DraftInput {
    pub id: Option<String>,
    pub account_did: String,
    pub target_site_ref: Option<String>,
    pub title: String,
    pub slug: Option<String>,
    pub body_markdown: String,
    pub tags_json: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_image_json: Option<String>,
    #[serde(default)]
    pub scheduled_at: Option<String>,
}

/// Summary and content record for a cached `site.standard.document`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentRecord {
    pub uri: String,
    pub author_did: String,
    pub author_handle: Option<String>,
    pub site_ref: String,
    pub source_domain: Option<String>,
    pub title: String,
    pub canonical_url: Option<String>,
    pub description: Option<String>,
    pub text_content: Option<String>,
    pub extracted_html: Option<String>,
    pub published_at: String,
    pub lang: Option<String>,
    pub tags_json: Option<String>,
    pub cover_image_url: Option<String>,
    pub is_read: bool,
    pub is_bookmarked: bool,
    pub bookmarked_at: Option<String>,
    pub scroll_position: f64,
    pub synced_at: String,
    pub content_length: i64,
    pub content_type: Option<String>,
    pub labels_json: Option<String>,
}

/// A locally muted actor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MutedActor {
    pub did: String,
    pub handle: Option<String>,
    pub muted_at: String,
    pub source: String,
}

/// Filter options for listing or searching cached documents.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct DocumentFilter {
    pub scope: Option<String>,
    pub author_did: Option<String>,
    pub only_unread: Option<bool>,
    pub only_bookmarked: Option<bool>,
    pub lang: Option<String>,
    pub include_future: Option<bool>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// Cached `site.standard.publication` record exposed to the frontend.
#[derive(Debug, Clone, Serialize)]
pub struct PublicationRecord {
    pub uri: String,
    pub author_did: String,
    pub url: String,
    pub name: String,
    pub description: Option<String>,
    pub show_in_discover: Option<bool>,
    pub synced_at: String,
}

impl Database {
    /// Opens (or creates) a SQLite database at the given file path and initializes the schema.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Database`] if opening the file or running migrations fails.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| AppError::Io(err.to_string()))?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init()?;
        Ok(db)
    }

    /// Opens an in-memory SQLite database (useful for tests).
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Database`] if initialization fails.
    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init()?;
        Ok(db)
    }

    fn init(&self) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute_batch(SCHEMA_SQL)?;
        // Safe migration for existing databases created before `author_handle`.
        let _ = conn.execute("ALTER TABLE documents ADD COLUMN author_handle TEXT", []);
        // Safe migration for existing databases created before `cover_image_url`.
        let _ = conn.execute("ALTER TABLE documents ADD COLUMN cover_image_url TEXT", []);
        // Safe migrations for existing drafts tables.
        let _ = conn.execute("ALTER TABLE drafts ADD COLUMN description TEXT", []);
        let _ = conn.execute("ALTER TABLE drafts ADD COLUMN cover_image_json TEXT", []);
        Ok(())
    }
}

mod accounts;
mod documents;
mod drafts;
mod mutes;
mod publications;
mod seed;
mod settings;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_should_populate_mock_documents_once() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        db.seed_mock_data_if_empty()?;
        let docs = db.list_documents(&DocumentFilter::default())?;
        assert_eq!(docs.len(), 3);
        Ok(())
    }

    #[test]
    fn search_should_use_fts5_for_three_or_more_chars() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let hits = db.search_documents("FTS5", &DocumentFilter::default())?;
        assert_eq!(hits.len(), 2);
        Ok(())
    }

    #[test]
    fn search_should_fallback_to_like_for_short_japanese_query() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let hits = db.search_documents("本", &DocumentFilter::default())?;
        assert_eq!(hits.len(), 2);
        Ok(())
    }

    #[test]
    fn search_should_apply_document_filter() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let uri = "at://did:plc:mock1/site.standard.document/3yomi00001";
        db.set_bookmark(uri, true)?;
        let hits = db.search_documents(
            "FTS5",
            &DocumentFilter {
                only_bookmarked: Some(true),
                ..DocumentFilter::default()
            },
        )?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].uri, uri);
        Ok(())
    }

    #[test]
    fn search_should_escape_like_wildcards() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let hits = db.search_documents("%", &DocumentFilter::default())?;
        assert!(hits.is_empty());
        let hits = db.search_documents("_", &DocumentFilter::default())?;
        assert!(hits.is_empty());
        Ok(())
    }

    #[test]
    fn list_documents_by_uris_should_preserve_order_and_filter() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let uris = vec![
            "at://did:plc:mock3/site.standard.document/3yomi00003".to_string(),
            "at://did:plc:mock2/site.standard.document/3yomi00002".to_string(),
            "at://did:plc:mock1/site.standard.document/3yomi00001".to_string(),
            "at://did:plc:mock1/site.standard.document/missing".to_string(),
        ];
        let ordered = db.list_documents_by_uris(&uris, &DocumentFilter::default())?;
        assert_eq!(ordered.len(), 3);
        assert_eq!(ordered[0].uri, uris[0]);
        assert_eq!(ordered[1].uri, uris[1]);
        assert_eq!(ordered[2].uri, uris[2]);

        let japanese = db.list_documents_by_uris(
            &uris,
            &DocumentFilter {
                lang: Some("ja".to_string()),
                ..DocumentFilter::default()
            },
        )?;
        assert_eq!(japanese.len(), 2);
        assert_eq!(japanese[0].uri, uris[1]);
        assert_eq!(japanese[1].uri, uris[2]);
        Ok(())
    }

    #[test]
    fn set_bookmark_should_record_and_clear_timestamp() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let uri = "at://did:plc:mock1/site.standard.document/3yomi00001";
        let added = db.set_bookmark(uri, true)?;
        assert!(added.is_some());
        let cleared = db.set_bookmark(uri, false)?;
        assert!(cleared.is_none());
        Ok(())
    }

    #[test]
    fn set_scroll_position_should_clamp_to_unit_interval() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.seed_mock_data_if_empty()?;
        let uri = "at://did:plc:mock1/site.standard.document/3yomi00001";
        db.set_scroll_position(uri, 1.5)?;
        let doc = db.get_document(uri)?;
        assert!((doc.scroll_position - 1.0).abs() < f64::EPSILON);
        Ok(())
    }
}
