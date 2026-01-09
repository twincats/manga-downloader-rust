mod scraper;
mod utils;

use crate::scraper::{
    cleanup_browser, new_page_with_retry, parse_wait_config, setup_browser,
    wait_until_content_ready_flow, WaitConfig,
};
use crate::utils::{log_with_timer, set_log_enabled};
use chromiumoxide::Page;
use std::future::Future;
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

async fn browser_scrape<F, Fut>(
    url: String,
    wait_config: Option<String>,
    scrape_func: F,
) -> Result<String, String>
where
    F: FnOnce(Page) -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let start = Instant::now();
    log_with_timer(&start, &format!("=== Memulai scraping: {} ===", url));

    // Setup browser dan handler
    let (browser, handler_handle) = setup_browser(&start).await?;

    // Pastikan cleanup selalu dipanggil
    let result = async {
        // Lakukan proses scraping
        log_with_timer(&start, &format!("Membuka halaman: {}", url));
        // Gunakan helper retry untuk membuka halaman
        let page = new_page_with_retry(&start, &browser, &url).await?;

        log_with_timer(&start, "Menunggu navigasi...");

        let cfg_opt: Option<WaitConfig> = parse_wait_config(wait_config, &start);
        let skip_navigation_wait = cfg_opt
            .as_ref()
            .is_some_and(|cfg| cfg.skip_navigation_wait());
        let navigation_timeout_ms = cfg_opt
            .as_ref()
            .map(|cfg| cfg.navigation_timeout_ms())
            .unwrap_or(15_000);

        // Tunggu navigasi dengan timeout - untuk website dengan banyak JS/ads
        // wait_for_navigation bisa hang jika website tidak pernah selesai loading
        let navigation_result = if skip_navigation_wait {
            None
        } else {
            Some(
                tokio::time::timeout(
                    tokio::time::Duration::from_millis(navigation_timeout_ms),
                    page.wait_for_navigation(),
                )
                .await,
            )
        };

        if let Some(navigation_result) = navigation_result {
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
                }
                Err(_) => {
                    eprintln!(
                        "[{:6.2}s] Navigation timeout setelah {} ms, lanjutkan dengan delay...",
                        start.elapsed().as_secs_f64(),
                        navigation_timeout_ms
                    );
                }
            }
        }

        // Tunggu konten siap via helper default dengan konfigurasi opsional
        wait_until_content_ready_flow(&start, &page, cfg_opt).await?;
        log_with_timer(&start, "Render dianggap siap, lanjut ambil HTML");

        log_with_timer(&start, "Jalankan fungsi scraping kustom...");
        // Panggil fungsi scraping yang diberikan (pass page handle)
        let custom_result = scrape_func(page).await?;
        log_with_timer(&start, "Fungsi scraping selesai");
        Ok(custom_result)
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
                &format!("=== Scraping selesai dengan sukses: {} ===", url),
            );
        }
        Err(e) => {
            eprintln!(
                "[{:6.2}s] === Scraping gagal: {} ===",
                start.elapsed().as_secs_f64(),
                url
            );
            eprintln!("[{:6.2}s] Error: {}", start.elapsed().as_secs_f64(), e);
        }
    }

    result
}

#[tauri::command]
async fn scrap(name: &str, wait_config: Option<String>) -> Result<String, String> {
    let url = name.to_string();
    browser_scrape(url.clone(), wait_config, |page| async move {
        log_with_timer(
            &Instant::now(), // Note: Timer di dalam sini mungkin tidak sinkron dengan start luar, tapi cukup untuk debug
            "Mengambil konten HTML...",
        );
        let html = page
            .content()
            .await
            .map_err(|e| format!("Failed to get content: {}", e))?;

        println!("Scraped HTML length: {} bytes", html.len());

        println!("Scraped HTML: {}", html);

        Ok(format!(
            "Scraped content for: {}! HTML length: {} bytes",
            url,
            html.len()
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
