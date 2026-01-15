use crate::scrap::rules::SiteRule;
use std::time::{SystemTime, UNIX_EPOCH};

/// Validasi ringan untuk rule scraping
/// - JSON harus valid
/// - Root harus object
/// - Field minimal harus ada
pub fn rule(json: &str) -> Result<(), String> {
    serde_json::from_str::<SiteRule>(json)
        .map(|_| ())
        .map_err(|e| format!("Invalid scraping rule JSON: {}", e))
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time went backwards")
        .as_secs() as i64
}
