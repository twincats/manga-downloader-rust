mod scraper;
mod utils;

use crate::scraper::{
    cleanup_browser, new_page_with_retry, parse_wait_config, setup_browser,
    wait_until_content_ready_flow, WaitConfig,
};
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
    set_logging(true);
    // Mulai timer dari awal fungsi
    let start = Instant::now();
    log_with_timer(&start, &format!("=== Memulai scraping: {} ===", name));

    // Setup browser dan handler
    let (browser, handler_handle) = setup_browser(&start).await?;

    // Pastikan cleanup selalu dipanggil
    let result = async {
        // Lakukan proses scraping
        log_with_timer(&start, &format!("Membuka halaman: {}", name));
        // Gunakan helper retry untuk membuka halaman
        let page = new_page_with_retry(&start, &browser, name).await?;

        log_with_timer(&start, "Menunggu navigasi...");

        // Tunggu navigasi dengan timeout - untuk website dengan banyak JS/ads
        // wait_for_navigation bisa hang jika website tidak pernah selesai loading
        let navigation_result = tokio::time::timeout(
            tokio::time::Duration::from_secs(15),
            page.wait_for_navigation(),
        )
        .await;

        match navigation_result {
            Ok(Ok(_)) => {
                log_with_timer(&start, "Navigasi selesai");
            }
            Ok(Err(e)) => {
                eprintln!(
                    "[{:6.2}s] Error saat navigasi: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
                // Lanjutkan dengan delay
            }
            Err(_) => {
                eprintln!(
                    "[{:6.2}s] Navigation timeout setelah 15 detik, lanjutkan dengan delay...",
                    start.elapsed().as_secs_f64()
                );
                // Timeout - lanjutkan saja, mungkin website lambat atau ada banyak ads
            }
        }

        // Tunggu konten siap via helper default dengan konfigurasi opsional
        let cfg_opt: Option<WaitConfig> = parse_wait_config(wait_config, &start);
        wait_until_content_ready_flow(&start, &page, cfg_opt).await?;
        log_with_timer(&start, "Render dianggap siap, lanjut ambil HTML");

        // Ambil konten HTML
        log_with_timer(&start, "Mengambil konten HTML...");
        let html = page.content().await.map_err(|e| {
            log_with_timer(&start, &format!("ERROR: Failed to get content: {:?}", e));
            format!("Failed to get content: {}", e)
        })?;

        log_with_timer(
            &start,
            &format!("Scraped HTML length: {} bytes", html.len()),
        );
        println!(
            "[{:6.2}s] Scraped HTML:\n{}",
            start.elapsed().as_secs_f64(),
            html
        );

        Ok(format!(
            "Scraped content for: {}! HTML length: {} bytes",
            name,
            html.len()
        ))
    }
    .await;

    // Cleanup browser dan handler - PASTIKAN selalu dipanggil
    log_with_timer(&start, "Membersihkan browser...");
    if let Err(e) = cleanup_browser(&start, browser, handler_handle).await {
        eprintln!(
            "[{:6.2}s] Error saat cleanup: {}",
            start.elapsed().as_secs_f64(),
            e
        );
    }
    log_with_timer(&start, "Browser ditutup");

    // Log hasil akhir
    match &result {
        Ok(_) => {
            log_with_timer(
                &start,
                &format!("=== Scraping selesai dengan sukses: {} ===", name),
            );
        }
        Err(e) => {
            eprintln!(
                "[{:6.2}s] === Scraping gagal: {} ===",
                start.elapsed().as_secs_f64(),
                name
            );
            eprintln!("[{:6.2}s] Error: {}", start.elapsed().as_secs_f64(), e);
        }
    }

    result
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, scrap, set_logging])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
