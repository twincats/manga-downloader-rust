use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use crate::scrap::scraper_helper::browser_scrape;
use anyhow::Result;
use scraper::Html;
use serde_json::Value;

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    // set url
    let url = rule.entry.as_ref().unwrap().url.replace("{id}", input);
    let wait_config = rule.wait_config.as_ref().cloned();

    // custom scrape browser
    let html_page = browser_scrape(url, wait_config, |page| async move {
        let html = page.content().await?;
        Ok(html)
    })
    .await?;

    let doc = Html::parse_document(&html_page);

    extract::from_html(&doc, &rule.extract)
}
