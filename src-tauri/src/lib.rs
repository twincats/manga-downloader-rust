mod error;
mod scrap;
mod utils;

use crate::error::command::CommandError;
use crate::scrap::rules::SiteRule;
use crate::utils::set_log_enabled;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

/// Mengatur status log timer (on/off)
#[tauri::command]
fn set_logging(enabled: bool) {
    set_log_enabled(enabled);
}

#[tauri::command]
async fn scrap_by_rules(id: String, site_rule: SiteRule) -> anyhow::Result<String, CommandError> {
    println!("scrap_by_rules invoked");

    let data = crate::scrap::engine::scrape(&site_rule, &id)
        .await
        .map_err(CommandError::from)?;

    println!("data : {}", data);
    Ok(data.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, set_logging, scrap_by_rules])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
