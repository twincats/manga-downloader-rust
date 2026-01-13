use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use futures::{stream, StreamExt};
use reqwest::Client;
use tokio::{fs::File, io::AsyncWriteExt};

/// Konfigurasi Downloader
#[derive(Clone)]
pub struct DownloaderConfig {
    pub concurrency: usize,
    pub retry: usize,
    pub timeout_secs: u64,
}

/// Progress info (cocok untuk emit ke Tauri)
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DownloadProgress {
    pub finished: usize,
    pub total: usize,
    pub current_url: String,
}

/// Item download
#[derive(Clone)]
pub struct DownloadItem {
    pub url: String,
    pub output: String,
}

/// Downloader utama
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

    /// Download banyak file sekaligus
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

                on_progress(DownloadProgress {
                    finished,
                    total,
                    current_url: String::new(),
                });

                async {}
            })
            .await;

        Ok(())
    }
}

/// =====================
/// INTERNAL FUNCTIONS
/// =====================

async fn download_with_retry(client: &Client, item: &DownloadItem, retry: usize) -> Result<()> {
    let mut attempt = 0;

    loop {
        attempt += 1;

        match download_one(client, item).await {
            Ok(_) => return Ok(()),
            Err(e) if attempt <= retry => {
                tokio::time::sleep(Duration::from_millis(300 * attempt as u64)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn download_one(client: &Client, item: &DownloadItem) -> Result<()> {
    let tmp_path = format!("{}.tmp", item.output);

    if let Some(parent) = Path::new(&item.output).parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let resp = client.get(&item.url).send().await?.error_for_status()?;

    let expected_size = resp.content_length();

    let mut file = File::create(&tmp_path).await?;
    let mut stream = resp.bytes_stream();

    let mut written: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let data = chunk?;
        written += data.len() as u64;
        file.write_all(&data).await?;
    }

    file.flush().await?;
    drop(file);

    if let Some(expected) = expected_size {
        if expected != written {
            tokio::fs::remove_file(&tmp_path).await.ok();
            anyhow::bail!("size mismatch");
        }
    }

    tokio::fs::rename(tmp_path, &item.output).await?;
    Ok(())
}
