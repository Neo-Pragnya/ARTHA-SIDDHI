//! `StoreError`, convertible into `CoreError` (docs/03 §12).

use artha_core::CoreError;

/// An error of the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite failed.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A stored JSON value could not be written or read back.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// The requested row does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The row already exists.
    #[error("conflict: {0}")]
    Conflict(String),
    /// A pagination cursor is malformed or belongs to another list.
    #[error("invalid cursor: {0}")]
    InvalidCursor(String),
    /// The database was written by an unknown schema version.
    #[error("schema version {found} is newer than this build ({supported})")]
    SchemaTooNew {
        /// Version found in the file.
        found: i64,
        /// Highest version this build knows.
        supported: i64,
    },
    /// The database could not be set up as required (for example WAL mode refused).
    #[error("setup: {0}")]
    Setup(String),
    /// A value does not fit the column type (for example a `u64` above `i64::MAX`).
    #[error("value out of range: {0}")]
    OutOfRange(String),
}

/// Result alias of the store.
pub type StoreResult<T> = Result<T, StoreError>;

impl From<StoreError> for CoreError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound(m) => CoreError::NotFound(m),
            StoreError::InvalidCursor(m) => CoreError::InvalidInput(format!("cursor: {m}")),
            other => CoreError::Store(other.to_string()),
        }
    }
}
