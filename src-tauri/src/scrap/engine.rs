use crate::scrap::rules::{SiteRule, Strategy};
use crate::scrap::{api, browser, static_html};
use anyhow::Result;
use serde_json::Value;

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    match rule.strategy {
        Strategy::Api => api::scrape(rule, input).await,
        Strategy::Static => static_html::scrape(rule, input).await,
        Strategy::Browser => browser::scrape(rule, input).await,
        Strategy::Auto => {
            if let Ok(res) = api::scrape(rule, input).await {
                return Ok(res);
            }
            if let Ok(res) = static_html::scrape(rule, input).await {
                return Ok(res);
            }
            browser::scrape(rule, input).await
        }
    }
}
