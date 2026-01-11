use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use anyhow::Result;
use serde_json::Value;

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    let api = rule.api.as_ref().unwrap();
    let url = api.url.replace("{id}", input);
    let client = reqwest::Client::new();

    let mut req = client.get(url);
    if let Some(headers) = &api.headers {
        for (k, v) in headers {
            req = req.header(k, v);
        }
    }

    let res = req.send().await?;
    
    if !res.status().is_success() {
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        return Err(anyhow::anyhow!("API Error {}: {}", status, text));
    }

    let json: Value = res.json().await.map_err(|e| anyhow::anyhow!("Failed to parse JSON: {}", e))?;
    extract::from_json(&json, &rule.extract)
}
