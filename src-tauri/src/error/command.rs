use crate::error::domain::{ChapterError, RpcError};
use serde::Serialize;
use tracing::error;

#[derive(Debug, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum CommandError {
    IO(String),
    NETWORK(String),
    BROWSER(String),
    VALIDATION(String),
    INTERNAL(String),
}

impl From<anyhow::Error> for CommandError {
    fn from(err: anyhow::Error) -> Self {
        error!(error = ?err, "command failed");

        if let Some(e) = err.downcast_ref::<ChapterError>() {
            match e {
                ChapterError::NotFound => CommandError::VALIDATION("Chapter not found".into()),
                ChapterError::InvalidFormat => {
                    CommandError::VALIDATION("Invalid chapter format".into())
                }
            }
        } else if let Some(e) = err.downcast_ref::<RpcError>() {
            match e {
                RpcError::UnknownAction(_) => {
                    CommandError::INTERNAL("Unknown RPC action".into())
                }
                RpcError::InvalidPayload(msg) => CommandError::VALIDATION(msg.clone()),
            }
        } else if err.is::<std::io::Error>() {
            CommandError::IO("File system error".into())
        } else {
            // Heuristic string matching for errors from scraper (since we use anyhow! strings there)
            let err_str = err.to_string();
            if err_str.contains("Failed to launch browser") {
                return CommandError::BROWSER(
                    "Gagal membuka browser. Pastikan Chrome/Edge terinstall.".into(),
                );
            }
            if err_str.contains("Timeout") || err_str.contains("Navigation timeout") {
                return CommandError::NETWORK(
                    "Koneksi timeout atau website terlalu lambat.".into(),
                );
            }

            CommandError::INTERNAL(format!("Internal error: {}", err))
        }
    }
}
