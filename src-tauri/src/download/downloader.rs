use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use futures::{stream, StreamExt};
use reqwest::{header, Client};
use serde::Serialize;
use tokio::{fs::File, io::AsyncWriteExt};

/// =======================
/// CONFIG & DATA STRUCT
/// =======================

#[derive(Clone)]
pub struct DownloaderConfig {
    pub concurrency: usize,
    pub retry: usize,
    pub timeout_secs: u64,
}

#[derive(Clone)]
pub struct DownloadItem {
    pub url: String,
    /// output tanpa extension
    /// contoh: d:/manga/ch1/001
    pub output_stem: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct DownloadProgress {
    pub finished: usize,
    pub total: usize,
}

/// =======================
/// DOWNLOADER
/// =======================

pub struct Downloader {
    client: Client,
    config: DownloaderConfig,
}

impl Downloader {
    pub fn new(config: DownloaderConfig) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;

        Ok(Self { client, config })
    }

    pub async fn download_all<F>(&self, items: Vec<DownloadItem>, mut on_progress: F) -> Result<()>
    where
        F: FnMut(DownloadProgress) + Send,
    {
        let total = items.len();
        let mut finished = 0;

        stream::iter(items)
            .map(|item| {
                let client = self.client.clone();
                let retry = self.config.retry;
                async move { download_with_retry(&client, &item, retry).await }
            })
            .buffer_unordered(self.config.concurrency)
            .for_each(|res| {
                finished += 1;

                if let Err(e) = &res {
                    eprintln!("download error: {e}");
                }

                on_progress(DownloadProgress { finished, total });
                async {}
            })
            .await;

        Ok(())
    }
}

/// =======================
/// INTERNAL LOGIC
/// =======================

async fn download_with_retry(client: &Client, item: &DownloadItem, retry: usize) -> Result<()> {
    let mut attempt = 0;

    loop {
        attempt += 1;

        match download_one_detect_ext(client, item).await {
            Ok(_) => return Ok(()),
            Err(e) if attempt <= retry => {
                tokio::time::sleep(Duration::from_millis(300 * attempt as u64)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Download + auto detect extension
async fn download_one_detect_ext(client: &Client, item: &DownloadItem) -> Result<()> {
    if let Some(parent) = Path::new(&item.output_stem).parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let resp = client.get(&item.url).send().await?.error_for_status()?;

    // 1️⃣ Content-Type
    let ct_ext = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(extension_from_content_type);

    let mut stream = resp.bytes_stream();

    // 2️⃣ First chunk (magic bytes)
    let first_chunk = stream
        .next()
        .await
        .ok_or_else(|| anyhow::anyhow!("empty body"))??;

    let magic_ext = extension_from_magic(&first_chunk);

    // 3️⃣ Final extension decision
    let ext = ct_ext.or(magic_ext).unwrap_or("bin");

    let output = format!("{}.{}", item.output_stem, ext);
    let tmp = format!("{}.tmp", output);

    let mut file = File::create(&tmp).await?;
    file.write_all(&first_chunk).await?;

    while let Some(chunk) = stream.next().await {
        file.write_all(&chunk?).await?;
    }

    file.flush().await?;
    drop(file);

    tokio::fs::rename(tmp, output).await?;
    Ok(())
}

/// =======================
/// FORMAT DETECTION
/// =======================

fn extension_from_content_type(ct: &str) -> Option<&'static str> {
    let ct = ct.split(';').next()?.trim();

    match ct {
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "image/avif" => Some("avif"),
        "image/gif" => Some("gif"),
        _ => None,
    }
}

fn extension_from_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some("png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.windows(8).any(|w| w == b"ftypavif") {
        Some("avif")
    } else {
        None
    }
}
