use crate::download::downloader::DownloadItem;
use anyhow::Result;
use serde_json::Value;
use std::path::Path;

/// pages JSON → DownloadItem[]
#[allow(dead_code)]
/// JSON { pages: [...] } → DownloadItem[]
pub fn pages_value_to_items(value: &Value, base_dir: &str) -> Result<Vec<DownloadItem>> {
    let pages = value
        .get("pages")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow::anyhow!("invalid pages json"))?;

    let total = pages.len();
    let pad = total.to_string().len();

    let mut items = Vec::with_capacity(total);

    for (idx, page) in pages.iter().enumerate() {
        let url = page
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("page url not string"))?;

        let filename = format!("{:0width$}", idx + 1, width = pad);

        let output_stem = Path::new(base_dir)
            .join(filename)
            .to_string_lossy()
            .to_string();

        items.push(DownloadItem {
            url: url.to_string(),
            output_stem,
        });
    }

    Ok(items)
}

/// pages[] → DownloadItem[]
#[allow(dead_code)]
pub fn pages_to_items(pages: &[String], base_dir: &str) -> Vec<DownloadItem> {
    let total = pages.len();
    let pad = total.to_string().len();

    pages
        .iter()
        .enumerate()
        .map(|(i, url)| {
            let filename = format!("{:0width$}", i + 1, width = pad);

            DownloadItem {
                url: url.clone(),
                output_stem: format!("{}/{}", base_dir, filename),
            }
        })
        .collect()
}
