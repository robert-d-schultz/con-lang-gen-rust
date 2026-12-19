//! The engine's error type.

use std::path::PathBuf;

/// Everything that can go wrong in the engine. Generation itself is total;
/// errors come from reading data.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("bad data in {path}: {message}")]
    Data { path: PathBuf, message: String },
    #[error("cannot serialize the record: {0}")]
    Serialize(#[from] serde_json::Error),
}
