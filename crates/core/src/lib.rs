//! Library core: schema, models, and persistence.
//!
//! Business logic for scanning, metadata, and the database lives here. No UI
//! crate may touch SQLite directly (see AGENTS.md).

pub mod db;
pub mod error;
pub mod models;
pub mod scan;
pub mod settings;

pub use error::{Error, Result};