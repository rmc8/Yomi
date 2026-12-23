use super::*;
use rusqlite::{params, OptionalExtension};

impl Database {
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
        serde_json::from_str::<Vec<String>>(&raw)
            .map_err(|err| AppError::InvalidInput(format!("invalid hidden_labels setting: {err}")))
    }
}
