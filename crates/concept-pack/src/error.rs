#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Other(String),
}
