mod scraper;
mod utils;

use crate::scraper::browser_scrape;
use crate::utils::{log_with_timer, set_log_enabled};
use std::time::Instant;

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
async fn scrap(name: &str, wait_config: Option<String>) -> Result<String, String> {
    let url = name.to_string();
    browser_scrape(url.clone(), wait_config, |page| async move {
        // --- Custom Logic: Ambil text dari div[data-slot="card-title"] ---
        let selector = "div[data-slot=\"card-title\"]";
        log_with_timer(
            &Instant::now(),
            &format!("Mencari elemen dengan selector: {}", selector),
        );

        // Cari elemen pertama yang cocok
        match page.find_element(selector).await {
            Ok(element) => {
                // Ambil inner text
                if let Ok(Some(text)) = element.inner_text().await {
                    let clean_text = text.trim().to_string();
                    if !clean_text.is_empty() {
                        log_with_timer(
                            &Instant::now(),
                            &format!("Ditemukan judul: {}", clean_text),
                        );
                        // Return hasil langsung sebagai string (bukan JSON array)
                        return Ok(clean_text);
                    }
                }
            }
            Err(e) => {
                eprintln!("Warning: Error saat mencari elemen: {}", e);
            }
        }

        // --- Fallback: Ambil seluruh HTML jika elemen tidak ditemukan ---
        log_with_timer(
            &Instant::now(),
            "Elemen spesifik tidak ditemukan atau kosong, mengambil seluruh konten HTML...",
        );
        let html = page
            .content()
            .await
            .map_err(|e| format!("Failed to get content: {}", e))?;

        println!("Scraped HTML length: {} bytes", html.len());

        Ok(format!(
            "Scraped content for: {}! HTML length: {} bytes. (Selector '{}' not found)",
            url,
            html.len(),
            selector
        ))
    })
    .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, scrap, set_logging])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
