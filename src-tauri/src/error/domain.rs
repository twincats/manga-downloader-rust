use thiserror::Error;

#[derive(Debug, Error)]
#[allow(dead_code)]
pub enum ChapterError {
    #[error("chapter file not found")]
    NotFound,

    #[error("invalid chapter format")]
    InvalidFormat,
}

#[derive(Debug, Error)]
#[allow(dead_code)]
pub enum DownloadError {
    #[error("request failed: {0}")]
    Request(String),

    #[error("io error: {0}")]
    Io(String),

    #[error("retry limit reached")]
    RetryLimit,

    #[error("file size mismatch")]
    SizeMismatch,
}
