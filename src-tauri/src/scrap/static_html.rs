use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use anyhow::{anyhow, Result};
use reqwest::Client;
use scraper::Html;
use serde_json::Value;

const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    let entry = rule.entry.as_ref().ok_or(anyhow!("Missing entry rule"))?;
    let url = entry.url.replace("{id}", input);
    let client = Client::new();

    let method_str = entry.method.as_deref().unwrap_or("GET");
    let method = reqwest::Method::from_bytes(method_str.as_bytes())
        .map_err(|_| anyhow!("Invalid HTTP method: {}", method_str))?;

    let mut req = client.request(method, url);

    let mut has_user_agent = false;
    if let Some(headers) = &entry.headers {
        for (k, v) in headers {
            if k.eq_ignore_ascii_case("user-agent") {
                has_user_agent = true;
            }
            req = req.header(k, v);
        }
    }
    if !has_user_agent {
        req = req.header("User-Agent", DEFAULT_USER_AGENT);
    }

    let body = req.send().await?.text().await?;
    let doc = Html::parse_document(&body);

    extract::from_html(&doc, &rule.extract)
}
