use crate::scrap::scraper_helper::WaitConfig;
use regex::Regex;
use serde::{Deserialize, Deserializer};

#[derive(Debug, Deserialize)]
pub struct SiteRule {
    #[allow(dead_code)]
    pub site: String,
    #[allow(dead_code)]
    pub domains: Vec<String>,
    pub strategy: Strategy,
    pub wait_config: Option<WaitConfig>,
    pub entry: Option<EntryRule>,
    pub api: Option<ApiWorkflow>,
    pub extract: Vec<FieldRule>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Static,
    Browser,
    Api,
    Auto,
}

#[derive(Debug, Deserialize)]
pub struct EntryRule {
    pub url: String,
    #[allow(dead_code)]
    pub method: Option<String>,
    #[allow(dead_code)]
    pub headers: Option<std::collections::HashMap<String, String>>,
}

// ================================
// API Workflow (multi-step)
// ================================
#[derive(Debug, Deserialize)]
pub struct ApiWorkflow {
    pub steps: Vec<ApiStep>,
}

#[derive(Debug, Deserialize)]
pub struct ApiStep {
    pub id: String,
    pub request: ApiRequest,
    #[serde(default)]
    pub response: Option<ResponseType>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ResponseType {
    Json,
    Html,
}

#[derive(Debug, Deserialize)]
pub struct ApiRequest {
    pub url: String,
    #[allow(dead_code)]
    pub method: Option<String>,
    #[allow(dead_code)]
    pub headers: Option<std::collections::HashMap<String, String>>,
}

// ================================
// Extract rules
// ================================
#[derive(Debug, Deserialize)]
pub struct FieldRule {
    pub name: String,
    #[serde(default)]
    pub multiple: bool,
    #[serde(flatten)]
    pub kind: ExtractRule,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CssFilterMode {
    Has,
    Not,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum ExtractRule {
    #[serde(rename = "css")]
    Css {
        #[serde(default)]
        selector: Option<String>,
        #[serde(default)]
        attr: Option<Vec<String>>,
        #[serde(default)]
        from: Option<String>, // Support "from" for CSS rules
        #[serde(default)]
        children: Option<Vec<FieldRule>>,
        #[serde(default)]
        trim: bool,
        #[serde(default, deserialize_with = "deserialize_regex")]
        regex: Option<Regex>,
        #[serde(default)]
        filter: Option<String>,
        #[serde(default)]
        filter_mode: Option<CssFilterMode>,
    },
    #[serde(rename = "json")]
    Json {
        path: String,
        #[serde(default)]
        from: Option<String>,
        #[serde(default)]
        children: Option<Vec<FieldRule>>,
        #[serde(default)]
        trim: bool,
        #[serde(default, deserialize_with = "deserialize_regex")]
        regex: Option<Regex>,
    },
    #[serde(rename = "template")]
    Template {
        template: String,
        #[serde(default)]
        children: Option<Vec<FieldRule>>,
    },
}

fn deserialize_regex<'de, D>(deserializer: D) -> Result<Option<Regex>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: Option<String> = Option::deserialize(deserializer)?;
    match s {
        Some(s) => Regex::new(&s).map(Some).map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}
