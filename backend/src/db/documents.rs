use super::{AppError, Database, DocumentFilter, DocumentRecord};
use chrono::Utc;
use rusqlite::{params, OptionalExtension, Row};

impl Database {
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
        let placeholders = vec!["?"; uris.len()].join(",");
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
        Ok(uris.iter().filter_map(|uri| by_uri.remove(uri)).collect())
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
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        let mut sql = String::from(
            "SELECT d.uri, d.author_did, d.author_handle, d.site_ref, d.source_domain, d.title, d.canonical_url,
                    d.description, NULL AS text_content, NULL AS extracted_html, d.published_at, d.lang, d.tags_json,
                    d.is_read, d.is_bookmarked, d.bookmarked_at, d.scroll_position, d.synced_at,
                    COALESCE(LENGTH(d.text_content), LENGTH(d.extracted_html), 0) AS content_length,
                    NULL AS cover_image_url, d.content_type, d.labels_json
             FROM documents d",
        );
        if query.chars().count() >= 3 {
            sql.push_str(
                " INNER JOIN documents_fts f ON d.uri = f.uri
                 WHERE documents_fts MATCH ?",
            );
            params_vec.push(Box::new(format!("\"{}\"", query.replace('"', "\"\""))));
        } else {
            sql.push_str(
                " WHERE (d.title LIKE ? ESCAPE '\\'
                    OR d.description LIKE ? ESCAPE '\\'
                    OR d.text_content LIKE ? ESCAPE '\\'
                    OR d.tags_json LIKE ? ESCAPE '\\')",
            );
            let pattern = like_pattern(query);
            for _ in 0..4 {
                params_vec.push(Box::new(pattern.clone()));
            }
        }
        sql.push_str(" AND d.author_did NOT IN (SELECT did FROM muted_actors)");
        push_search_filter(&mut sql, &mut params_vec, filter);
        sql.push_str(" ORDER BY datetime(d.published_at) DESC LIMIT ?");
        params_vec.push(Box::new(limit));

        let param_refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(std::convert::AsRef::as_ref).collect();
        let mut stmt = conn.prepare(&sql)?;
        let mapped = stmt.query_map(param_refs.as_slice(), map_document)?;
        mapped.collect::<Result<Vec<_>, _>>().map_err(Into::into)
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

        record.ok_or_else(|| AppError::NotFound(crate::i18n::tf("error.no_documents_cached", &[])))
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
        let keep: std::collections::HashSet<&str> = keep_uris.iter().map(String::as_str).collect();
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

    /// Removes all cached documents belonging to an author (used when unsubscribing).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn clear_author_documents(&self, author_did: &str) -> Result<usize, AppError> {
        self.prune_documents_not_in(author_did, &[])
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

fn push_search_filter(
    sql: &mut String,
    params: &mut Vec<Box<dyn rusqlite::ToSql>>,
    filter: &DocumentFilter,
) {
    if filter.only_unread.unwrap_or(false) {
        sql.push_str(" AND d.is_read = 0");
    }
    if filter.only_bookmarked.unwrap_or(false) {
        sql.push_str(" AND d.is_bookmarked = 1");
    }
    match filter.scope.as_deref() {
        Some("following") => {
            sql.push_str(" AND d.author_did IN (SELECT author_did FROM publications)");
        }
        Some("discover") => {
            sql.push_str(" AND d.author_did NOT IN (SELECT author_did FROM publications)");
        }
        _ => {}
    }
    if !filter.include_future.unwrap_or(false) {
        sql.push_str(" AND d.published_at <= ?");
        params.push(Box::new(Utc::now().to_rfc3339()));
    }
    if let Some(author_did) = filter
        .author_did
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sql.push_str(" AND d.author_did = ?");
        params.push(Box::new(author_did.to_string()));
    }
    if let Some(lang) = filter
        .lang
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sql.push_str(" AND d.lang = ?");
        params.push(Box::new(lang.to_string()));
    }
}

fn like_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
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
