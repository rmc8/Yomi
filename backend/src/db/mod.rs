mod schema;

use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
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

    /// Seeds initial mock articles when the database is empty so Phase 1 UI can be exercised.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the database cannot be locked or written.
    pub fn seed_mock_data_if_empty(&self) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        let mocks = [
            (
                "at://did:plc:mock1/site.standard.document/3yomi00001",
                "did:plc:mock1",
                "at://did:plc:mock1/site.standard.publication/pub1",
                "mochott.site",
                "Yomi の開発をはじめました",
                "https://mochott.site/k.rmc-8.com/yomi-start",
                "AT Protocol の Standard.site に向けたデスクトップリーダー＆エディタの設計メモ。",
                "Yomi は Tauri v2 + Rust + SvelteKit で構築しているデスクトップアプリです。API 通信や SQLite キャッシュ、FTS5 全文検索を Rust 側に集約し、フロントエンドは美しい読み書き体験に専念します。\n\n本記事は Phase 1 のローカル SQLite + FTS5 動作確認用のモックデータです。",
                "2026-12-20T09:00:00Z",
                "ja",
                r#"["tauri","rust","standard.site"]"#,
            ),
            (
                "at://did:plc:mock2/site.standard.document/3yomi00002",
                "did:plc:mock2",
                "at://did:plc:mock2/site.standard.publication/pub2",
                "rmc-8.com",
                "日本語全文検索と FTS5 trigram の使いどころ",
                "https://rmc-8.com/diary/fts5-trigram",
                "2文字以下のキーワードを LIKE 検索へフォールバックする実践パターン。",
                "SQLite の FTS5 trigram トークナイザは 3 文字以上の日本語部分一致に非常に強力です。一方で「本」「AI」「Go」のような 1〜2 文字の検索語にはヒットしません。\n\nYomi ではトリム後の文字数が 3 文字以上なら FTS5、2 文字以下なら LIKE 検索へ自動分岐するシンプルなルールを採用しています。",
                "2026-12-21T12:30:00Z",
                "ja",
                r#"["sqlite","fts5","search"]"#,
            ),
            (
                "at://did:plc:mock3/site.standard.document/3yomi00003",
                "did:plc:mock3",
                "at://did:plc:mock3/site.standard.publication/pub3",
                "standard.site",
                "Designing interoperable long-form writing on AT Protocol",
                "https://standard.site/docs/introduction/",
                "How site.standard.publication and site.standard.document enable portable blogs.",
                "Standard.site splits responsibilities between core metadata and open content unions. Any client can read records directly from a user's PDS, whether the author publishes through Leaflet, pckt.blog, Offprint, mochott, or a static site generator.",
                "2026-12-22T15:00:00Z",
                "en",
                r#"["atproto","standard.site","lexicon"]"#,
            ),
        ];

        for (uri, did, site_ref, domain, title, url, desc, body, published_at, lang, tags) in mocks
        {
            conn.execute(
                "INSERT INTO documents (
                    uri, author_did, site_ref, source_domain, title, canonical_url,
                    description, text_content, published_at, lang, tags_json, synced_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    uri,
                    did,
                    site_ref,
                    domain,
                    title,
                    url,
                    desc,
                    body,
                    published_at,
                    lang,
                    tags,
                    now
                ],
            )?;
            conn.execute(
                "INSERT INTO documents_fts (uri, title, description, text_content, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![uri, title, desc, body, tags],
            )?;
        }

        Ok(())
    }

    /// Lists cached documents with optional filtering.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_documents(&self, filter: &DocumentFilter) -> Result<Vec<DocumentRecord>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let limit = i64::from(filter.limit.unwrap_or(200));
        let offset = i64::from(filter.offset.unwrap_or(0));

        let mut sql = String::from(
            "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                    description, NULL AS text_content, NULL AS extracted_html, published_at, lang, tags_json,
                    is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                    COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                    cover_image_url, content_type, labels_json
             FROM documents WHERE 1=1 AND author_did NOT IN (SELECT did FROM muted_actors)",
        );

        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if filter.only_unread.unwrap_or(false) {
            sql.push_str(" AND is_read = 0");
        }
        if filter.only_bookmarked.unwrap_or(false) {
            sql.push_str(" AND is_bookmarked = 1");
        }
        match filter.scope.as_deref() {
            Some("following") => {
                sql.push_str(" AND author_did IN (SELECT author_did FROM publications)");
            }
            Some("discover") => {
                sql.push_str(" AND author_did NOT IN (SELECT author_did FROM publications)");
            }
            _ => {}
        }
        if !filter.include_future.unwrap_or(false) {
            sql.push_str(" AND published_at <= ?");
            params_vec.push(Box::new(Utc::now().to_rfc3339()));
        }
        if let Some(ref author_did) = filter.author_did {
            if !author_did.trim().is_empty() {
                sql.push_str(" AND author_did = ?");
                params_vec.push(Box::new(author_did.trim().to_string()));
            }
        }
        if let Some(ref lang) = filter.lang {
            if !lang.trim().is_empty() {
                sql.push_str(" AND lang = ?");
                params_vec.push(Box::new(lang.trim().to_string()));
            }
        }

        sql.push_str(" ORDER BY datetime(published_at) DESC LIMIT ? OFFSET ?");
        params_vec.push(Box::new(limit));
        params_vec.push(Box::new(offset));

        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(std::convert::AsRef::as_ref).collect();

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(param_refs.as_slice(), map_document)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Fetches cached document summaries for the given URIs, preserving the input order.
    ///
    /// Applies the same filters as [`Self::list_documents`] but leaves ordering to the caller
    /// (used to preserve remote search relevance order).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_documents_by_uris(
        &self,
        uris: &[String],
        filter: &DocumentFilter,
    ) -> Result<Vec<DocumentRecord>, AppError> {
        if uris.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let placeholders = std::iter::repeat("?")
            .take(uris.len())
            .collect::<Vec<_>>()
            .join(",");
        let mut sql = format!(
            "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                    description, NULL AS text_content, NULL AS extracted_html, published_at, lang, tags_json,
                    is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                    COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                    cover_image_url, content_type, labels_json
             FROM documents WHERE uri IN ({placeholders})
               AND author_did NOT IN (SELECT did FROM muted_actors)"
        );

        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = uris
            .iter()
            .map(|uri| Box::new(uri.clone()) as Box<dyn rusqlite::ToSql>)
            .collect();

        if filter.only_unread.unwrap_or(false) {
            sql.push_str(" AND is_read = 0");
        }
        if filter.only_bookmarked.unwrap_or(false) {
            sql.push_str(" AND is_bookmarked = 1");
        }
        match filter.scope.as_deref() {
            Some("following") => {
                sql.push_str(" AND author_did IN (SELECT author_did FROM publications)");
            }
            Some("discover") => {
                sql.push_str(" AND author_did NOT IN (SELECT author_did FROM publications)");
            }
            _ => {}
        }
        if !filter.include_future.unwrap_or(false) {
            sql.push_str(" AND published_at <= ?");
            params_vec.push(Box::new(Utc::now().to_rfc3339()));
        }
        if let Some(author_did) = &filter.author_did {
            if !author_did.trim().is_empty() {
                sql.push_str(" AND author_did = ?");
                params_vec.push(Box::new(author_did.trim().to_string()));
            }
        }
        if let Some(lang) = &filter.lang {
            if !lang.trim().is_empty() {
                sql.push_str(" AND lang = ?");
                params_vec.push(Box::new(lang.trim().to_string()));
            }
        }

        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(std::convert::AsRef::as_ref).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(param_refs.as_slice(), map_document)?;
        let mut by_uri = std::collections::HashMap::new();
        for row in rows {
            let doc = row?;
            by_uri.insert(doc.uri.clone(), doc);
        }
        Ok(uris
            .iter()
            .filter_map(|uri| by_uri.remove(uri))
            .collect())
    }

    /// Searches cached documents using FTS5 trigram for queries >= 3 chars and `LIKE` otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn search_documents(
        &self,
        raw_query: &str,
        filter: &DocumentFilter,
    ) -> Result<Vec<DocumentRecord>, AppError> {
        let query = raw_query.trim();
        if query.is_empty() {
            return self.list_documents(filter);
        }

        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let limit = i64::from(filter.limit.unwrap_or(200));
        let now_cutoff = if filter.include_future.unwrap_or(false) {
            None
        } else {
            Some(Utc::now().to_rfc3339())
        };

        let rows = if query.chars().count() >= 3 {
            let escaped = format!("\"{}\"", query.replace('"', "\"\""));
            let sql = if now_cutoff.is_some() {
                "SELECT d.uri, d.author_did, d.author_handle, d.site_ref, d.source_domain, d.title, d.canonical_url,
                        d.description, NULL AS text_content, NULL AS extracted_html, d.published_at, d.lang, d.tags_json,
                        d.is_read, d.is_bookmarked, d.bookmarked_at, d.scroll_position, d.synced_at,
                        COALESCE(LENGTH(d.text_content), LENGTH(d.extracted_html), 0) AS content_length,
                        NULL AS cover_image_url, d.content_type, d.labels_json
                 FROM documents d
                 INNER JOIN documents_fts f ON d.uri = f.uri
                 WHERE documents_fts MATCH ?1 AND d.published_at <= ?2
                   AND d.author_did NOT IN (SELECT did FROM muted_actors)
                 ORDER BY datetime(d.published_at) DESC
                 LIMIT ?3"
            } else {
                "SELECT d.uri, d.author_did, d.author_handle, d.site_ref, d.source_domain, d.title, d.canonical_url,
                        d.description, NULL AS text_content, NULL AS extracted_html, d.published_at, d.lang, d.tags_json,
                        d.is_read, d.is_bookmarked, d.bookmarked_at, d.scroll_position, d.synced_at,
                        COALESCE(LENGTH(d.text_content), LENGTH(d.extracted_html), 0) AS content_length,
                        NULL AS cover_image_url, d.content_type, d.labels_json
                 FROM documents d
                 INNER JOIN documents_fts f ON d.uri = f.uri
                 WHERE documents_fts MATCH ?1
                   AND d.author_did NOT IN (SELECT did FROM muted_actors)
                 ORDER BY datetime(d.published_at) DESC
                 LIMIT ?2"
            };
            let mut stmt = conn.prepare(sql)?;
            if let Some(ref cutoff) = now_cutoff {
                let mapped = stmt.query_map(params![escaped, cutoff, limit], map_document)?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![escaped, limit], map_document)?;
                mapped.collect::<Result<Vec<_>, _>>()?
            }
        } else {
            let pattern = format!("%{query}%");
            let sql = if now_cutoff.is_some() {
                "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                        description, NULL AS text_content, NULL AS extracted_html, published_at, lang, tags_json,
                        is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                        COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                        NULL AS cover_image_url, content_type, labels_json
                 FROM documents
                 WHERE (title LIKE ?1
                    OR description LIKE ?1
                    OR text_content LIKE ?1
                    OR tags_json LIKE ?1)
                   AND published_at <= ?2
                   AND author_did NOT IN (SELECT did FROM muted_actors)
                 ORDER BY datetime(published_at) DESC
                 LIMIT ?3"
            } else {
                "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                        description, NULL AS text_content, NULL AS extracted_html, published_at, lang, tags_json,
                        is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                        COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                        NULL AS cover_image_url, content_type, labels_json
                 FROM documents
                 WHERE (title LIKE ?1
                    OR description LIKE ?1
                    OR text_content LIKE ?1
                    OR tags_json LIKE ?1)
                   AND author_did NOT IN (SELECT did FROM muted_actors)
                 ORDER BY datetime(published_at) DESC
                 LIMIT ?2"
            };
            let mut stmt = conn.prepare(sql)?;
            if let Some(ref cutoff) = now_cutoff {
                let mapped = stmt.query_map(params![pattern, cutoff, limit], map_document)?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![pattern, limit], map_document)?;
                mapped.collect::<Result<Vec<_>, _>>()?
            }
        };

        Ok(rows)
    }

    /// Retrieves a single document by its AT URI.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the document does not exist.
    pub fn get_document(&self, uri: &str) -> Result<DocumentRecord, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let record = conn
            .query_row(
                "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                        description, text_content, extracted_html, published_at, lang, tags_json,
                        is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                        COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                        cover_image_url, content_type, labels_json
                 FROM documents WHERE uri = ?1",
                params![uri],
                map_document,
            )
            .optional()?;

        record.ok_or_else(|| AppError::NotFound(uri.to_string()))
    }

    /// Returns one random document from the cache.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if no documents exist.
    pub fn random_document(&self) -> Result<DocumentRecord, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let record = conn
            .query_row(
                "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                        description, text_content, extracted_html, published_at, lang, tags_json,
                        is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                        COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                        cover_image_url, content_type, labels_json
                 FROM documents
                 WHERE author_did NOT IN (SELECT did FROM muted_actors)
                 ORDER BY RANDOM() LIMIT 1",
                [],
                map_document,
            )
            .optional()?;

        record.ok_or_else(|| {
            AppError::NotFound(crate::i18n::tf("error.no_documents_cached", &[]))
        })
    }

    /// Updates read state for a document.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the document does not exist.
    pub fn set_read(&self, uri: &str, is_read: bool) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let changed = conn.execute(
            "UPDATE documents SET is_read = ?1 WHERE uri = ?2",
            params![i32::from(is_read), uri],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(uri.to_string()));
        }
        Ok(())
    }

    /// Updates bookmark state and timestamp for a document.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the document does not exist.
    pub fn set_bookmark(&self, uri: &str, is_bookmarked: bool) -> Result<Option<String>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let bookmarked_at = if is_bookmarked {
            Some(Utc::now().to_rfc3339())
        } else {
            None
        };
        let changed = conn.execute(
            "UPDATE documents SET is_bookmarked = ?1, bookmarked_at = ?2 WHERE uri = ?3",
            params![i32::from(is_bookmarked), bookmarked_at, uri],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(uri.to_string()));
        }
        Ok(bookmarked_at)
    }

    /// Updates normalized scroll position (`0.0..=1.0`) for a document.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the document does not exist.
    pub fn set_scroll_position(&self, uri: &str, position: f64) -> Result<(), AppError> {
        let clamped = position.clamp(0.0, 1.0);
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let changed = conn.execute(
            "UPDATE documents SET scroll_position = ?1 WHERE uri = ?2",
            params![clamped, uri],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(uri.to_string()));
        }
        Ok(())
    }

    /// Saves an authenticated account metadata row (without tokens) and marks it active.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn upsert_account(
        &self,
        did: &str,
        handle: &str,
        pds_url: &str,
        auth_type: &str,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let tx = conn.transaction()?;
        tx.execute("UPDATE accounts SET is_active = 0", [])?;
        tx.execute(
            "INSERT INTO accounts (did, handle, pds_url, auth_type, is_active, created_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)
             ON CONFLICT(did) DO UPDATE SET
                handle = excluded.handle,
                pds_url = excluded.pds_url,
                auth_type = excluded.auth_type,
                is_active = 1",
            params![did, handle, pds_url, auth_type, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Lists saved accounts.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_accounts(&self) -> Result<Vec<crate::auth::AccountSummary>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let mut stmt = conn.prepare(
            "SELECT did, handle, pds_url, auth_type, is_active
             FROM accounts ORDER BY is_active DESC, created_at ASC",
        )?;
        let mapped = stmt.query_map([], |row| {
            let is_active: i32 = row.get(4)?;
            Ok(crate::auth::AccountSummary {
                did: row.get(0)?,
                handle: row.get(1)?,
                pds_url: row.get(2)?,
                auth_type: row.get(3)?,
                is_active: is_active != 0,
            })
        })?;
        mapped.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Marks the given account DID as active and deactivates others.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock, SQLite failure, or if the account does not exist.
    pub fn switch_active_account(&self, did: &str) -> Result<(), AppError> {
        let mut conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let tx = conn.transaction()?;
        tx.execute("UPDATE accounts SET is_active = 0", [])?;
        let changed = tx.execute(
            "UPDATE accounts SET is_active = 1 WHERE did = ?1",
            params![did],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(did.to_string()));
        }
        tx.commit()?;
        Ok(())
    }

    /// Removes an account metadata row from SQLite.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn delete_account(&self, did: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute("DELETE FROM accounts WHERE did = ?1", params![did])?;
        Ok(())
    }

    /// Lists locally muted actors.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_muted_actors(&self) -> Result<Vec<MutedActor>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let mut stmt = conn.prepare(
            "SELECT did, handle, muted_at, source
             FROM muted_actors ORDER BY muted_at DESC",
        )?;
        let mapped = stmt.query_map([], |row| {
            Ok(MutedActor {
                did: row.get(0)?,
                handle: row.get(1)?,
                muted_at: row.get(2)?,
                source: row.get(3)?,
            })
        })?;
        mapped.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Adds an actor to the mute list.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn add_muted_actor(&self, did: &str, handle: Option<&str>) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "INSERT INTO muted_actors (did, handle, muted_at, source)
             VALUES (?1, ?2, ?3, 'local')
             ON CONFLICT(did) DO UPDATE SET
                handle = COALESCE(excluded.handle, muted_actors.handle),
                muted_at = excluded.muted_at",
            params![did, handle, now],
        )?;
        Ok(())
    }

    /// Returns the number of unread cached documents (excluding muted actors and future posts).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn count_unread_documents(&self) -> Result<u32, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let cutoff = Utc::now().to_rfc3339();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM documents
             WHERE is_read = 0 AND published_at <= ?1
               AND author_did NOT IN (SELECT did FROM muted_actors)",
            params![cutoff],
            |row| row.get(0),
        )?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// Returns a setting value by key, if present.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let value = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    /// Upserts a setting value.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Persists the set of hidden content labels (JSON array of lowercase label names).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn set_hidden_labels(&self, labels: &[String]) -> Result<(), AppError> {
        let normalized: Vec<String> = labels
            .iter()
            .map(|l| l.trim().to_ascii_lowercase())
            .filter(|l| !l.is_empty())
            .collect();
        let json = serde_json::to_string(&normalized)
            .map_err(|err| AppError::Io(format!("label rules serialize error: {err}")))?;
        self.set_setting("hidden_labels", &json)
    }

    /// Returns the configured hidden labels.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn hidden_labels(&self) -> Result<Vec<String>, AppError> {
        let Some(raw) = self.get_setting("hidden_labels")? else {
            return Ok(Vec::new());
        };
        serde_json::from_str::<Vec<String>>(&raw).map_err(|err| {
            AppError::InvalidInput(format!("invalid hidden_labels setting: {err}"))
        })
    }

    /// Returns a list of `site.standard.document` records published by `author_did` whose
    /// canonical URL or text contains `url` (used to find unreferenced image blobs).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn documents_referencing(&self, needle: &str) -> Result<Vec<DocumentRecord>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let pattern = format!("%{needle}%");
        let mut stmt = conn.prepare(
            "SELECT uri, author_did, author_handle, site_ref, source_domain, title, canonical_url,
                    description, NULL AS text_content, NULL AS extracted_html, published_at, lang, tags_json,
                    is_read, is_bookmarked, bookmarked_at, scroll_position, synced_at,
                    COALESCE(LENGTH(text_content), LENGTH(extracted_html), 0) AS content_length,
                    cover_image_url, content_type, labels_json
             FROM documents
             WHERE (text_content LIKE ?1 OR extracted_html LIKE ?1 OR canonical_url LIKE ?1)",
        )?;
        let rows = stmt.query_map(params![pattern], map_document)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Removes locally cached documents for the given DIDs whose records no longer exist on
    /// their PDS, and prunes their FTS rows.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn prune_documents_not_in(
        &self,
        author_did: &str,
        keep_uris: &[String],
    ) -> Result<usize, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let mut stmt = conn.prepare("SELECT uri FROM documents WHERE author_did = ?1")?;
        let existing = stmt
            .query_map(params![author_did], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let keep: std::collections::HashSet<&str> =
            keep_uris.iter().map(String::as_str).collect();
        let mut removed = 0;
        for uri in existing {
            if keep.contains(uri.as_str()) {
                continue;
            }
            conn.execute("DELETE FROM documents WHERE uri = ?1", params![uri])?;
            conn.execute("DELETE FROM documents_fts WHERE uri = ?1", params![uri])?;
            removed += 1;
        }
        Ok(removed)
    }

    /// Removes a cached subscription row.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn remove_publication_subscription(&self, uri: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "UPDATE publications SET is_subscribed = 0 WHERE uri = ?1",
            params![uri],
        )?;
        Ok(())
    }

    /// Removes all cached documents belonging to an author (used when unsubscribing).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn clear_author_documents(&self, author_did: &str) -> Result<usize, AppError> {
        self.prune_documents_not_in(author_did, &[])
    }

    /// Removes an actor from the mute list.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn remove_muted_actor(&self, did: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute("DELETE FROM muted_actors WHERE did = ?1", params![did])?;
        Ok(())
    }

    /// Lists all local drafts ordered by most recently updated.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_drafts(&self) -> Result<Vec<DraftRecord>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let active: Option<String> = conn
            .query_row(
                "SELECT did FROM accounts WHERE is_active = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let filter = active.unwrap_or_else(|| "local".to_string());
        let mut stmt = conn.prepare(
            "SELECT id, account_did, target_site_ref, remote_uri, title, slug,
                    body_markdown, tags_json, description, cover_image_json, scheduled_at, updated_at
             FROM drafts WHERE account_did = ?1 OR account_did = 'local'
             ORDER BY updated_at DESC",
        )?;
        let mapped = stmt.query_map(params![filter], |row| {
            Ok(DraftRecord {
                id: row.get(0)?,
                account_did: row.get(1)?,
                target_site_ref: row.get(2)?,
                remote_uri: row.get(3)?,
                title: row.get(4)?,
                slug: row.get(5)?,
                body_markdown: row.get(6)?,
                tags_json: row.get(7)?,
                description: row.get(8)?,
                cover_image_json: row.get(9)?,
                scheduled_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })?;
        mapped.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Creates or updates a local draft, records a version snapshot, and returns the saved record.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn save_draft(&self, input: &DraftInput) -> Result<DraftRecord, AppError> {
        let id = input
            .id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let tx = conn.transaction()?;
        let remote_uri: Option<String> = tx
            .query_row(
                "SELECT remote_uri FROM drafts WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        tx.execute(
            "INSERT INTO drafts (
                id, account_did, target_site_ref, remote_uri, title, slug, body_markdown, tags_json,
                description, cover_image_json, scheduled_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                account_did = excluded.account_did,
                target_site_ref = excluded.target_site_ref,
                title = excluded.title,
                slug = excluded.slug,
                body_markdown = excluded.body_markdown,
                tags_json = excluded.tags_json,
                description = excluded.description,
                cover_image_json = excluded.cover_image_json,
                scheduled_at = excluded.scheduled_at,
                updated_at = excluded.updated_at",
            params![
                id,
                input.account_did,
                input.target_site_ref,
                remote_uri,
                input.title,
                input.slug,
                input.body_markdown,
                input.tags_json,
                input.description,
                input.cover_image_json,
                input.scheduled_at,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO draft_versions (
                id, draft_id, title, slug, body_markdown, tags_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                uuid::Uuid::new_v4().to_string(),
                id,
                input.title,
                input.slug,
                input.body_markdown,
                input.tags_json,
                now
            ],
        )?;
        tx.commit()?;
        Ok(DraftRecord {
            id,
            account_did: input.account_did.clone(),
            target_site_ref: input.target_site_ref.clone(),
            remote_uri,
            title: input.title.clone(),
            slug: input.slug.clone(),
            body_markdown: input.body_markdown.clone(),
            tags_json: input.tags_json.clone(),
            description: input.description.clone(),
            cover_image_json: input.cover_image_json.clone(),
            scheduled_at: input.scheduled_at.clone(),
            updated_at: now,
        })
    }

    /// Lists version snapshots for a draft, newest first.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_draft_versions(&self, draft_id: &str) -> Result<Vec<DraftVersion>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let mut stmt = conn.prepare(
            "SELECT id, draft_id, title, slug, body_markdown, tags_json, created_at
             FROM draft_versions WHERE draft_id = ?1
             ORDER BY created_at DESC LIMIT 50",
        )?;
        let mapped = stmt.query_map(params![draft_id], |row| {
            Ok(DraftVersion {
                id: row.get(0)?,
                draft_id: row.get(1)?,
                title: row.get(2)?,
                slug: row.get(3)?,
                body_markdown: row.get(4)?,
                tags_json: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        mapped.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Restores a draft from a saved version snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the version or draft no longer exists.
    pub fn restore_draft_version(&self, version_id: &str) -> Result<DraftRecord, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let version = conn
            .query_row(
                "SELECT draft_id, title, slug, body_markdown, tags_json
                 FROM draft_versions WHERE id = ?1",
                params![version_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(version_id.to_string()))?;
        let changed = conn.execute(
            "UPDATE drafts SET title = ?1, slug = ?2, body_markdown = ?3, tags_json = ?4, updated_at = ?5
             WHERE id = ?6",
            params![
                version.1,
                version.2,
                version.3,
                version.4,
                Utc::now().to_rfc3339(),
                version.0
            ],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(version.0));
        }
        let draft_id = version.0;
        conn.query_row(
            "SELECT id, account_did, target_site_ref, remote_uri, title, slug,
                    body_markdown, tags_json, description, cover_image_json, scheduled_at, updated_at
             FROM drafts WHERE id = ?1",
            params![draft_id],
            |row| {
                Ok(DraftRecord {
                    id: row.get(0)?,
                    account_did: row.get(1)?,
                    target_site_ref: row.get(2)?,
                    remote_uri: row.get(3)?,
                    title: row.get(4)?,
                    slug: row.get(5)?,
                    body_markdown: row.get(6)?,
                    tags_json: row.get(7)?,
                    description: row.get(8)?,
                    cover_image_json: row.get(9)?,
                    scheduled_at: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            },
        )
        .map_err(Into::into)
    }

    /// Deletes a local draft by ID.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn delete_draft(&self, id: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute("DELETE FROM drafts WHERE id = ?1", params![id])?;
        conn.execute(
            "DELETE FROM draft_versions WHERE draft_id = ?1",
            params![id],
        )?;
        Ok(())
    }

    /// Inserts or updates a synced `site.standard.publication` record.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn upsert_publication(
        &self,
        pub_rec: &crate::atproto::RemotePublication,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "INSERT INTO publications (
                uri, author_did, url, name, description, show_in_discover, synced_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(uri) DO UPDATE SET
                url = excluded.url,
                name = excluded.name,
                description = excluded.description,
                show_in_discover = excluded.show_in_discover,
                synced_at = excluded.synced_at",
            params![
                pub_rec.uri,
                pub_rec.author_did,
                pub_rec.url,
                pub_rec.name,
                pub_rec.description,
                pub_rec.show_in_discover.map(i32::from),
                now
            ],
        )?;
        Ok(())
    }

    /// Lists cached `site.standard.publication` records for an author DID.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn list_publications(&self, author_did: &str) -> Result<Vec<PublicationRecord>, AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let mut stmt = conn.prepare(
            "SELECT uri, author_did, url, name, description, show_in_discover, synced_at
             FROM publications
             WHERE author_did = ?1
             ORDER BY name ASC",
        )?;
        let rows = stmt.query_map(params![author_did], |row| {
            let show: Option<i32> = row.get(5)?;
            Ok(PublicationRecord {
                uri: row.get(0)?,
                author_did: row.get(1)?,
                url: row.get(2)?,
                name: row.get(3)?,
                description: row.get(4)?,
                show_in_discover: show.map(|v| v != 0),
                synced_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Inserts or updates multiple synced documents in a single SQLite transaction.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn upsert_documents_batch(
        &self,
        docs: &[crate::atproto::RemoteDocument],
    ) -> Result<(), AppError> {
        if docs.is_empty() {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let tx = conn.transaction()?;
        for doc in docs {
            tx.execute(
                "INSERT INTO documents (
                    uri, cid, author_did, author_handle, site_ref, source_domain, title, path, canonical_url,
                    description, content_type, content_json, text_content, published_at, lang,
                    tags_json, labels_json, cover_image_url, synced_at, extracted_html
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                 ON CONFLICT(uri) DO UPDATE SET
                    cid = excluded.cid,
                    author_handle = COALESCE(excluded.author_handle, documents.author_handle),
                    site_ref = excluded.site_ref,
                    source_domain = excluded.source_domain,
                    title = excluded.title,
                    path = excluded.path,
                    canonical_url = excluded.canonical_url,
                    description = excluded.description,
                    content_type = excluded.content_type,
                    content_json = excluded.content_json,
                    text_content = COALESCE(excluded.text_content, documents.text_content),
                    extracted_html = COALESCE(excluded.extracted_html, documents.extracted_html),
                    published_at = excluded.published_at,
                    lang = COALESCE(excluded.lang, documents.lang),
                    tags_json = excluded.tags_json,
                    labels_json = COALESCE(excluded.labels_json, documents.labels_json),
                    cover_image_url = COALESCE(excluded.cover_image_url, documents.cover_image_url),
                    synced_at = excluded.synced_at",
                params![
                    doc.uri,
                    doc.cid,
                    doc.author_did,
                    doc.author_handle,
                    doc.site_ref,
                    doc.source_domain,
                    doc.title,
                    doc.path,
                    doc.canonical_url,
                    doc.description,
                    doc.content_type,
                    doc.content_json,
                    doc.text_content,
                    doc.published_at,
                    doc.lang,
                    doc.tags_json,
                    doc.labels_json,
                    doc.cover_image_url,
                    now,
                    doc.extracted_html
                ],
            )?;
            tx.execute("DELETE FROM documents_fts WHERE uri = ?1", params![doc.uri])?;
            tx.execute(
                "INSERT INTO documents_fts (uri, title, description, text_content, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    doc.uri,
                    doc.title,
                    doc.description,
                    doc.text_content,
                    doc.tags_json
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Inserts or updates a synced `site.standard.document` record and keeps FTS5 in sync.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn upsert_document(&self, doc: &crate::atproto::RemoteDocument) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "INSERT INTO documents (
                uri, cid, author_did, site_ref, source_domain, title, path, canonical_url,
                description, content_type, content_json, text_content, published_at, lang,
                tags_json, labels_json, synced_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(uri) DO UPDATE SET
                cid = excluded.cid,
                site_ref = excluded.site_ref,
                source_domain = excluded.source_domain,
                title = excluded.title,
                path = excluded.path,
                canonical_url = excluded.canonical_url,
                description = excluded.description,
                content_type = excluded.content_type,
                content_json = excluded.content_json,
                text_content = COALESCE(excluded.text_content, documents.text_content),
                published_at = excluded.published_at,
                lang = COALESCE(excluded.lang, documents.lang),
                tags_json = excluded.tags_json,
                labels_json = COALESCE(excluded.labels_json, documents.labels_json),
                synced_at = excluded.synced_at",
            params![
                doc.uri,
                doc.cid,
                doc.author_did,
                doc.site_ref,
                doc.source_domain,
                doc.title,
                doc.path,
                doc.canonical_url,
                doc.description,
                doc.content_type,
                doc.content_json,
                doc.text_content,
                doc.published_at,
                doc.lang,
                doc.tags_json,
                doc.labels_json,
                now
            ],
        )?;
        conn.execute("DELETE FROM documents_fts WHERE uri = ?1", params![doc.uri])?;
        conn.execute(
            "INSERT INTO documents_fts (uri, title, description, text_content, tags_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                doc.uri,
                doc.title,
                doc.description,
                doc.text_content,
                doc.tags_json
            ],
        )?;
        Ok(())
    }

    /// Saves extracted reader HTML and plain text fallback for a document.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the document does not exist.
    pub fn update_extracted_content(
        &self,
        uri: &str,
        sanitized_html: &str,
        text_content: &str,
    ) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let changed = conn.execute(
            "UPDATE documents
             SET extracted_html = ?1,
                 text_content = COALESCE(NULLIF(text_content, ''), ?2)
             WHERE uri = ?3",
            params![sanitized_html, text_content, uri],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(uri.to_string()));
        }
        Ok(())
    }
}

fn map_document(row: &Row<'_>) -> rusqlite::Result<DocumentRecord> {
    let is_read: i32 = row.get(13)?;
    let is_bookmarked: i32 = row.get(14)?;
    Ok(DocumentRecord {
        uri: row.get(0)?,
        author_did: row.get(1)?,
        author_handle: row.get(2)?,
        site_ref: row.get(3)?,
        source_domain: row.get(4)?,
        title: row.get(5)?,
        canonical_url: row.get(6)?,
        description: row.get(7)?,
        text_content: row.get(8)?,
        extracted_html: row.get(9)?,
        published_at: row.get(10)?,
        lang: row.get(11)?,
        tags_json: row.get(12)?,
        is_read: is_read != 0,
        is_bookmarked: is_bookmarked != 0,
        bookmarked_at: row.get(15)?,
        scroll_position: row.get(16)?,
        synced_at: row.get(17)?,
        content_length: row.get(18)?,
        cover_image_url: row.get(19).ok().flatten(),
        content_type: row.get(20).ok().flatten(),
        labels_json: row.get(21).ok().flatten(),
    })
}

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
