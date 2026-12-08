//! One error type for the whole crate, so callers never match on raw sqlx errors.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),

    #[error("migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),

    #[error("bad JSON in stored data: {0}")]
    Json(#[from] serde_json::Error),

    #[error("tag reading failed: {0}")]
    Tag(String),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;