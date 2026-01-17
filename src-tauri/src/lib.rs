mod db;
mod download;
mod error;
mod scrap;
mod utils;

use crate::download::download_helper;
use crate::download::downloader::{Downloader, DownloaderConfig};
use crate::error::command::CommandError;
use crate::scrap::rules::SiteRule;
use crate::utils::set_log_enabled;
use db::{connection::Db, rpc::handle, schema};
use serde_json::Value;
use std::fs;
use tauri::{Emitter, Manager};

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
fn rpc(app: tauri::AppHandle, action: String, payload: Value) -> Result<Value, CommandError> {
    handle(&app, &action, payload).map_err(CommandError::from)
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

#[tauri::command]
async fn download_chapter(
    app: tauri::AppHandle,
    local_path: String,
    pages: Vec<String>,
) -> anyhow::Result<String, CommandError> {
    let items = download_helper::pages_to_items(&pages, &local_path);
    let downloader = Downloader::new(DownloaderConfig {
        concurrency: 5,
        retry: 3,
        timeout_secs: 30,
    })
    .map_err(CommandError::from)?;
    downloader
        .download_all(items, |progress| {
            println!("progress: {:?}", progress);
            app.emit("download_progress", progress).unwrap();
        })
        .await
        .map_err(CommandError::from)?;
    Ok("download_chapter".to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let db_dir = app.path().app_data_dir().unwrap();
            fs::create_dir_all(&db_dir).unwrap();

            let db_path = db_dir.join("app.db");
            let db = Db::new(db_path.to_str().unwrap()).unwrap();
            schema::init(&db).unwrap();

            app.manage(db);
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            rpc,
            greet,
            set_logging,
            scrap_by_rules,
            download_chapter
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
