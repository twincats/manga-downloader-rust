use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use anyhow::Result;
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use scraper::Html;
use serde_json::Value;

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    let (browser, mut handler) = Browser::launch(
        BrowserConfig::builder()
            .build()
            .map_err(|e| anyhow::anyhow!(e))?,
    )
    .await?;
    tokio::spawn(async move { while let Some(_) = handler.next().await {} });

    let page = browser.new_page("about:blank").await?;
    let url = rule.entry.as_ref().unwrap().url.replace("{id}", input);

    page.goto(&url).await?;

    if let Some(sel) = &rule.wait_for {
        // Simple wait implementation using find_element
        // Ideally should loop with timeout
        page.find_element(sel).await?;
    }

    let html = page.content().await?;
    let doc = Html::parse_document(&html);

    extract::from_html(&doc, &rule.extract)
}
