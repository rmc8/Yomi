use super::*;
use chrono::Utc;
use rusqlite::params;

impl Database {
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
}
