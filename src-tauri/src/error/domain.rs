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
pub enum RpcError {
    #[error("unknown action: {0}")]
    UnknownAction(String),

    #[error("invalid payload: {0}")]
    InvalidPayload(String),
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
