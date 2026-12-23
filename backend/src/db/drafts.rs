use super::*;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};

impl Database {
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
}
