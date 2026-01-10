use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChapterError {
    #[error("chapter file not found")]
    NotFound,

    #[error("invalid chapter format")]
    InvalidFormat,
}
