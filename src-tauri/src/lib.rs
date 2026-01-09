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
        // 1. Cari Title (div[data-slot="card-title"])
        let title_selector = "div[data-slot=\"card-title\"]";
        log_with_timer(
            &Instant::now(),
            &format!("Mencari title dengan selector: {}", title_selector),
        );

        let title = match page.find_element(title_selector).await {
            Ok(element) => match element.inner_text().await {
                Ok(Some(text)) => {
                    let clean = text.trim().to_string();
                    log_with_timer(&Instant::now(), &format!("Title ditemukan: {}", clean));
                    Some(clean)
                }
                _ => None,
            },
            Err(e) => {
                eprintln!("Warning: Title element not found: {}", e);
                None
            }
        };

        // 2. Cari Chapters
        let container_selector = "div.grid > div[data-slot='card']";
        log_with_timer(
            &Instant::now(),
            &format!("Mencari chapters container: {}", container_selector),
        );

        let mut chapters = Vec::new();
        match page.find_elements(container_selector).await {
            Ok(elements) => {
                for element in elements {
                    let chapter_text = match element.find_element("a > p:first-child").await {
                        Ok(el) => el.inner_text().await.unwrap_or(None).unwrap_or_default(),
                        Err(_) => String::new(),
                    };

                    let time_text = match element.find_element("a > p:last-child").await {
                        Ok(el) => el.inner_text().await.unwrap_or(None).unwrap_or_default(),
                        Err(_) => String::new(),
                    };

                    let clean_chapter = chapter_text.trim().to_string();
                    let clean_time = time_text.trim().to_string();

                    if !clean_chapter.is_empty() {
                        chapters.push(serde_json::json!({
                            "chapter": clean_chapter,
                            "time": clean_time
                        }));
                    }
                }
                log_with_timer(
                    &Instant::now(),
                    &format!("Ditemukan {} chapter", chapters.len()),
                );
            }
            Err(e) => {
                eprintln!("Warning: Error saat mencari chapters: {}", e);
            }
        }

        // 3. Construct Result JSON
        // Jika title dan chapters kosong, mungkin fallback ke raw HTML?
        // Tapi user minta format spesifik, jadi kita return JSON structure ini even if empty.
        
        if title.is_none() && chapters.is_empty() {
             // Fallback: Ambil seluruh HTML jika elemen sama sekali tidak ditemukan
             log_with_timer(
                &Instant::now(),
                "Elemen title dan chapter tidak ditemukan, mengambil seluruh konten HTML untuk debug...",
            );
            let html = page
                .content()
                .await
                .map_err(|e| format!("Failed to get content: {}", e))?;
             
             // Return error message dalam bentuk string biasa (atau JSON error structure jika mau konsisten)
             // Untuk sekarang return string info seperti sebelumnya agar user tau selector salah
             return Ok(format!(
                "Scraped content for: {}! HTML length: {} bytes. (Selectors not found)",
                url,
                html.len()
            ));
        }

        let result_json = serde_json::json!({
            "title": title.unwrap_or_default(),
            "chapters": chapters
        });

        // Return JSON string
        serde_json::to_string_pretty(&result_json)
            .map_err(|e| format!("JSON serialization error: {}", e))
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
