use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use tokio::task::JoinHandle;
use std::time::Instant;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

/// Helper function untuk log dengan timer
fn log_with_timer(start: &Instant, message: &str) {
    let elapsed = start.elapsed();
    println!("[{:6.2}s] {}", elapsed.as_secs_f64(), message);
}

/// Setup browser dan handler untuk scraping
/// Mengembalikan browser instance dan handler task handle
async fn setup_browser(start: &Instant) -> Result<(Browser, JoinHandle<()>), String> {
    // Build browser config dalam headless mode
    // chromiumoxide akan otomatis mencari Chrome di sistem
    let config = BrowserConfig::builder()
        .build()
        .map_err(|e| format!("Failed to build browser config: {}", e))?;
    
    // Launch browser
    log_with_timer(start, "Launching browser...");
    let (browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| {
            let error_str = format!("{:?}", e);
            if error_str.contains("exited with status") {
                format!("Failed to launch browser: {}\n\nPastikan Chrome atau Edge terinstall dan coba jalankan sebagai Administrator", e)
            } else {
                format!("Failed to launch browser: {}", e)
            }
        })?;
    log_with_timer(start, "Browser berhasil diluncurkan");

    // Spawn handler di background untuk memproses browser events
    // Handler HARUS aktif sebelum operasi browser dilakukan
    log_with_timer(start, "Spawning browser handler...");
    let handler_handle = tokio::spawn(async move {
        // Handler tidak punya akses ke start timer, jadi tidak log di sini
        while let Some(event) = handler.next().await {
            match event {
                Ok(_) => {
                    // Lanjutkan memproses browser events - ini penting!
                }
                Err(e) => {
                    // Beberapa parsing error adalah normal (misalnya unknown message types)
                    // Hanya log, jangan break - handler harus tetap berjalan
                    let error_str = format!("{:?}", e);
                    if !error_str.contains("data did not match any variant") {
                        // Hanya break pada error serius, bukan parsing errors
                        eprintln!("Browser handler error: {:?}", e);
                        break;
                    }
                    // Lanjutkan untuk parsing errors - biasanya tidak berbahaya
                }
            }
        }
    });

    // Tunggu handler untuk start dan siap - beri waktu untuk inisialisasi
    log_with_timer(start, "Menunggu handler siap...");
    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
    log_with_timer(start, "Handler siap");

    Ok((browser, handler_handle))
}

/// Cleanup browser dan handler
async fn cleanup_browser(start: &Instant, mut browser: Browser, handler_handle: JoinHandle<()>) -> Result<(), String> {
    // Tutup browser dengan benar - ini akan menyebabkan handler stream berakhir
    log_with_timer(start, "Menutup browser...");
    browser.close().await.map_err(|e| format!("Failed to close browser: {}", e))?;
    
    // Tunggu sebentar untuk handler selesai memproses
    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
    
    // Abort handler jika masih berjalan
    log_with_timer(start, "Menghentikan handler...");
    handler_handle.abort();
    
    Ok(())
}

#[tauri::command]
async fn scrap(name: &str) -> Result<String, String> {
    // Mulai timer dari awal fungsi
    let start = Instant::now();
    log_with_timer(&start, &format!("=== Memulai scraping: {} ===", name));
    
    // Setup browser dan handler
    let (browser, handler_handle) = setup_browser(&start).await?;
    
    // Pastikan cleanup selalu dipanggil
    let result = async {
        // Lakukan proses scraping
        log_with_timer(&start, &format!("Membuka halaman: {}", name));
        
        // Tambahkan timeout untuk new_page() karena bisa hang
        let page_result = tokio::time::timeout(
            tokio::time::Duration::from_secs(30),
            browser.new_page(name)
        ).await;
        
        let page = match page_result {
            Ok(Ok(page)) => {
                log_with_timer(&start, "Halaman berhasil dibuka");
                page
            }
            Ok(Err(e)) => {
                log_with_timer(&start, &format!("ERROR: Failed to create new page: {:?}", e));
                return Err(format!("Failed to create new page: {}", e));
            }
            Err(_) => {
                log_with_timer(&start, "TIMEOUT: new_page() tidak selesai dalam 30 detik. Browser mungkin hang atau website terlalu lambat.");
                return Err("Timeout: new_page() tidak selesai dalam 30 detik. Browser mungkin hang atau website terlalu lambat.".to_string());
            }
        };
        
        log_with_timer(&start, "Menunggu navigasi...");
        
        // Tunggu navigasi dengan timeout - untuk website dengan banyak JS/ads
        // wait_for_navigation bisa hang jika website tidak pernah selesai loading
        let navigation_result = tokio::time::timeout(
            tokio::time::Duration::from_secs(15),
            page.wait_for_navigation()
        ).await;
        
        match navigation_result {
            Ok(Ok(_)) => {
                log_with_timer(&start, "Navigasi selesai");
            }
            Ok(Err(e)) => {
                eprintln!("[{:6.2}s] Error saat navigasi: {:?}", start.elapsed().as_secs_f64(), e);
                // Lanjutkan dengan delay
            }
            Err(_) => {
                eprintln!("[{:6.2}s] Navigation timeout setelah 15 detik, lanjutkan dengan delay...", start.elapsed().as_secs_f64());
                // Timeout - lanjutkan saja, mungkin website lambat atau ada banyak ads
            }
        }
        
        // Tunggu beberapa detik untuk memastikan konten JS sudah ter-render
        // Jangan menunggu network idle karena ads mungkin tidak pernah selesai
        log_with_timer(&start, "Menunggu konten ter-render (2 detik)...");
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        log_with_timer(&start, "Delay selesai");
        
        // Ambil konten HTML
        log_with_timer(&start, "Mengambil konten HTML...");
        let html = page
            .content()
            .await
            .map_err(|e| {
                log_with_timer(&start, &format!("ERROR: Failed to get content: {:?}", e));
                format!("Failed to get content: {}", e)
            })?;
        
        log_with_timer(&start, &format!("Scraped HTML length: {} bytes", html.len()));
        println!("[{:6.2}s] Scraped HTML:\n{}", start.elapsed().as_secs_f64(), html);
        
        Ok(format!("Scraped content for: {}! HTML length: {} bytes", name, html.len()))
    }.await;
    
    // Cleanup browser dan handler - PASTIKAN selalu dipanggil
    log_with_timer(&start, "Membersihkan browser...");
    if let Err(e) = cleanup_browser(&start, browser, handler_handle).await {
        eprintln!("[{:6.2}s] Error saat cleanup: {}", start.elapsed().as_secs_f64(), e);
    }
    log_with_timer(&start, "Browser ditutup");
    
    // Log hasil akhir
    match &result {
        Ok(_) => {
            log_with_timer(&start, &format!("=== Scraping selesai dengan sukses: {} ===", name));
        }
        Err(e) => {
            eprintln!("[{:6.2}s] === Scraping gagal: {} ===", start.elapsed().as_secs_f64(), name);
            eprintln!("[{:6.2}s] Error: {}", start.elapsed().as_secs_f64(), e);
        }
    }
    
    result
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, scrap])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}