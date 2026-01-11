use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use anyhow::Result;
use reqwest::Client;
use scraper::Html;
use serde_json::Value;

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    let url = rule.entry.as_ref().unwrap().url.replace("{id}", input);
    let body = Client::new().get(url).send().await?.text().await?;
    let doc = Html::parse_document(&body);

    extract::from_html(&doc, &rule.extract)
}
