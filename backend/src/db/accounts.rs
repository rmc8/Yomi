use super::*;
use chrono::Utc;
use rusqlite::params;

impl Database {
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

    /// Updates the cached handle for an account without changing its active state.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] on lock or SQLite failure.
    pub fn update_account_handle(&self, did: &str, handle: &str) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        conn.execute(
            "UPDATE accounts SET handle = ?1 WHERE did = ?2",
            params![handle, did],
        )?;
        Ok(())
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
}
