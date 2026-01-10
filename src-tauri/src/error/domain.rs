use thiserror::Error;

#[derive(Debug, Error)]
#[allow(dead_code)]
pub enum ChapterError {
    #[error("chapter file not found")]
    NotFound,

    #[error("invalid chapter format")]
    InvalidFormat,
}
