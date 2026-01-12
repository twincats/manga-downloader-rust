use crate::scrap::extract;
use crate::scrap::rules::SiteRule;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::HashMap;

pub type Context = HashMap<String, Value>;

const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

pub async fn scrape(rule: &SiteRule, input: &str) -> Result<Value> {
    let workflow = rule.api.as_ref().ok_or(anyhow!("Missing api workflow"))?;
    let client = reqwest::Client::new();
    let mut ctx: Context = HashMap::new();

    ctx.insert("id".into(), Value::String(input.to_string()));

    for step in &workflow.steps {
        let url = resolve_template(&step.request.url, &ctx);

        let method_str = step.request.method.as_deref().unwrap_or("GET");
        let method = reqwest::Method::from_bytes(method_str.as_bytes())
            .map_err(|_| anyhow!("Invalid HTTP method: {}", method_str))?;

        let mut req = client.request(method, url);

        let mut has_user_agent = false;
        if let Some(headers) = &step.request.headers {
            for (k, v) in headers {
                if k.eq_ignore_ascii_case("user-agent") {
                    has_user_agent = true;
                }
                req = req.header(k, resolve_template(v, &ctx));
            }
        }
        if !has_user_agent {
            req = req.header("User-Agent", DEFAULT_USER_AGENT);
        }

        let json: Value = req.send().await?.json().await?;
        ctx.insert(step.id.clone(), json);
    }

    extract::from_json_ctx(&ctx, &rule.extract)
}

fn resolve_template(tpl: &str, ctx: &Context) -> String {
    let mut out = tpl.to_string();
    for (k, v) in ctx {
        if let Some(s) = v.as_str() {
            out = out.replace(&format!("{{{}}}", k), s);
        }
    }
    out
}
