use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Not found: {0}")]
    NotFound(String),

    #[allow(dead_code)]
    #[error("{0}")]
    Other(String),
}

impl From<concept_pack::error::AppError> for AppError {
    fn from(error: concept_pack::error::AppError) -> Self {
        Self::Other(error.to_string())
    }
}
