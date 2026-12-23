use serde::Serialize;
use thiserror::Error;

/// Unified application error returned across the Tauri IPC boundary.
#[derive(Debug, Error)]
pub enum AppError {
    /// SQLite database error.
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// Requested record was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// Mutex lock was poisoned.
    #[error("internal state lock error")]
    Lock,

    /// Filesystem or path resolution error.
    #[error("io error: {0}")]
    Io(String),

    /// Network / XRPC request error.
    #[error("network error: {0}")]
    Network(String),

    /// Invalid or disallowed URL.
    #[error("invalid url: {0}")]
    InvalidUrl(String),

    /// Invalid user input or unsupported record state.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// OS desktop notification error.
    #[error("notification error: {0}")]
    Notification(String),
}

/// Serializable IPC error payload (`{ code, message }`).
#[derive(Debug, Serialize)]
pub struct IpcError {
    /// Machine-readable error code.
    pub code: &'static str,
    /// Human-readable error message.
    pub message: String,
}

impl AppError {
    /// Returns a stable machine-readable code for this error variant.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DATABASE_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Lock => "LOCK_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Network(_) => "NETWORK_ERROR",
            Self::InvalidUrl(_) => "INVALID_URL",
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::Notification(_) => "NOTIFICATION_ERROR",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        IpcError {
            code: self.code(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}
