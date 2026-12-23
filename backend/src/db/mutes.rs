use super::*;
use chrono::Utc;
use rusqlite::params;

impl Database {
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
}
