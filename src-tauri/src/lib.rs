use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use tokio::task::JoinHandle;
use std::time::Instant;
use serde::Deserialize;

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

/// Konfigurasi fleksibel untuk sinyal konten siap lintas situs
#[derive(Debug, Deserialize, Clone)]
struct WaitConfig {
    /// Selector kontainer utama SPA/non-SPA (mis. ['#app', '#root', '.content'])
    container_selectors: Option<Vec<String>>,
    /// Selector konten target yang lebih spesifik (mis. ['.reader', '#viewer', 'img.page'])
    content_selectors: Option<Vec<String>>,
    /// Minimal panjang teks body agar dianggap siap
    min_text_length: Option<usize>,
    /// Apakah memerlukan setidaknya satu gambar yang loaded
    require_image_loaded: Option<bool>,
    /// Timeout total (ms)
    timeout_ms: Option<u64>,
    /// Interval polling (ms)
    poll_ms: Option<u64>,
}

impl WaitConfig {
    fn with_defaults(self) -> Self {
        Self {
            container_selectors: Some(
                self.container_selectors.unwrap_or_else(|| vec![
                    "#app".to_string(),
                    "#root".to_string(),
                    ".content".to_string(),
                    "main".to_string(),
                ])
            ),
            content_selectors: Some(
                self.content_selectors.unwrap_or_else(|| vec![
                    ".reader".to_string(),
                    "#viewer".to_string(),
                    "img".to_string(),
                    "canvas".to_string(),
                ])
            ),
            min_text_length: Some(self.min_text_length.unwrap_or(80)),
            require_image_loaded: Some(self.require_image_loaded.unwrap_or(true)),
            timeout_ms: Some(self.timeout_ms.unwrap_or(4_000)),
            poll_ms: Some(self.poll_ms.unwrap_or(150)),
        }
    }
}

/// Tunggu konten siap menggunakan heuristik cepat yang umum di berbagai situs
/// - Mengecek elemen konten utama terlihat (main, article, #app, dll)
/// - Mengecek teks body cukup panjang (innerText)
/// - Mengecek gambar sudah ter-load (naturalWidth/Height > 0)
async fn wait_for_content_ready(
    start: &Instant,
    page: &chromiumoxide::Page,
    timeout_ms: u64,
    poll_ms: u64,
) -> Result<bool, String> {
    log_with_timer(start, &format!(
        "Menunggu konten siap (timeout={}ms, poll={}ms)",
        timeout_ms, poll_ms
    ));

    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_millis(timeout_ms);

    while tokio::time::Instant::now() < deadline {
        let js = r#"(() => {
          const selectors = ['main','article','#app','#root','.content','#container','section'];
          const isVisible = (el) => {
            if (!el) return false;
            const r = el.getBoundingClientRect();
            const s = window.getComputedStyle(el);
            return r.width > 0 && r.height > 0 && s.display !== 'none' && s.visibility !== 'hidden';
          };
          const anyVisible = selectors.some(sel => isVisible(document.querySelector(sel)));
          const textReady = ((document.body?.innerText) || '').trim().length >= 80;
          const imgReady = Array.from(document.images).some(img => img.complete && img.naturalWidth > 0 && img.naturalHeight > 0);
          return Boolean(anyVisible || textReady || imgReady);
        })()"#;

        match page.evaluate(js.to_string()).await {
            Ok(result) => {
                let ready = result
                    .value()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if ready {
                    log_with_timer(start, "Konten terdeteksi siap");
                    return Ok(true);
                }
            }
            Err(e) => {
                eprintln!(
                    "[{:6.2}s] evaluate content_ready error: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(poll_ms)).await;
    }

    log_with_timer(start, "Timeout menunggu konten siap");
    Ok(false)
}

/// Versi berbasis konfigurasi dinamis untuk lintas situs
async fn wait_for_content_ready_cfg(
    start: &Instant,
    page: &chromiumoxide::Page,
    cfg: &WaitConfig,
) -> Result<bool, String> {
    let cfg = cfg.clone().with_defaults();
    let timeout_ms = cfg.timeout_ms.unwrap();
    let poll_ms = cfg.poll_ms.unwrap();
    let min_text = cfg.min_text_length.unwrap();
    let require_img = cfg.require_image_loaded.unwrap();
    let containers_json = serde_json::to_string(&cfg.container_selectors.unwrap()).unwrap_or("[]".to_string());
    let contents_json = serde_json::to_string(&cfg.content_selectors.unwrap()).unwrap_or("[]".to_string());

    log_with_timer(start, &format!(
        "Menunggu konten siap (cfg, timeout={}ms, poll={}ms)",
        timeout_ms, poll_ms
    ));

    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_millis(timeout_ms);

    let js = format!(r#"(() => {{
      const containers = {containers_json};
      const contents = {contents_json};
      const selectors = [...containers, ...contents];
      const minText = {min_text};
      const requireImg = {require_img};
      const isVisible = (el) => {{
        if (!el) return false;
        const r = el.getBoundingClientRect();
        const s = window.getComputedStyle(el);
        return r.width > 0 && r.height > 0 && s.display !== 'none' && s.visibility !== 'hidden';
      }};
      const anyVisible = selectors.some(sel => isVisible(document.querySelector(sel)));
      const textReady = minText > 0 ? (((document.body?.innerText) || '').trim().length >= minText) : false;
      const imgReady = requireImg ? Array.from(document.images).some(img => img.complete && img.naturalWidth > 0 && img.naturalHeight > 0) : false;
      return Boolean(anyVisible || textReady || imgReady);
    }})()"#,
        containers_json = containers_json,
        contents_json = contents_json,
        min_text = min_text,
        require_img = if require_img { "true" } else { "false" }
    );

    while tokio::time::Instant::now() < deadline {
        match page.evaluate(js.clone()).await {
            Ok(result) => {
                let ready = result
                    .value()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if ready {
                    log_with_timer(start, "Konten terdeteksi siap (cfg)");
                    return Ok(true);
                }
            }
            Err(e) => {
                eprintln!(
                    "[{:6.2}s] evaluate content_ready_cfg error: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(poll_ms)).await;
    }
    log_with_timer(start, "Timeout menunggu konten siap (cfg)");
    Ok(false)
}

/// Tunggu render stabil tanpa mengetahui komponen spesifik: kombinasi
/// - Tidak ada mutasi DOM atau layout shift selama idle_window_ms
/// - Viewport memiliki konten (teks minimal atau gambar/canvas loaded)
async fn wait_for_render_stable(
    start: &Instant,
    page: &chromiumoxide::Page,
    idle_window_ms: u64,
    overall_timeout_ms: u64,
    min_text_length: usize,
) -> Result<bool, String> {
    log_with_timer(start, &format!(
        "Menunggu render stabil (idle={}ms, timeout={}ms)",
        idle_window_ms, overall_timeout_ms
    ));

    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_millis(overall_timeout_ms);
    let idle_ms_str = idle_window_ms.to_string();
    let min_text_str = min_text_length.to_string();

    // Script idempotent: membuat observer sekali, lalu setiap evaluasi memeriksa kondisi stabil
    let js = format!(r#"(() => {{
      if (!window.__renderStable) {{
        window.__renderStable = {{ lastChange: performance.now(), layoutShifts: 0 }};
        const markChange = () => {{ window.__renderStable.lastChange = performance.now(); }};
        try {{
          const mo = new MutationObserver(markChange);
          mo.observe(document.documentElement, {{ subtree: true, childList: true, attributes: true }});
        }} catch (e) {{}}
        try {{
          new PerformanceObserver((list) => {{
            for (const entry of list.getEntries()) {{
              if (!entry.hadRecentInput) {{
                window.__renderStable.layoutShifts += (entry.value || 1);
                window.__renderStable.lastChange = performance.now();
              }}
            }}
          }}).observe({{ type: 'layout-shift', buffered: true }});
        }} catch (e) {{}}
      }}
      const now = performance.now();
      const idleWindow = {idle_ms};
      const stableByTime = (now - window.__renderStable.lastChange) >= idleWindow;
      const textLen = ((document.body?.innerText) || '').trim().length;
      const textReady = textLen >= {min_text};
      const imgReady = Array.from(document.images).some(img => img.complete && img.naturalWidth > 0 && img.naturalHeight > 0);
      const canvasReady = !!document.querySelector('canvas');
      const viewportHasContent = Boolean(textReady || imgReady || canvasReady);
      return Boolean(stableByTime && viewportHasContent);
    }})()"#,
      idle_ms = idle_ms_str,
      min_text = min_text_str,
    );

    while tokio::time::Instant::now() < deadline {
        match page.evaluate(js.clone()).await {
            Ok(result) => {
                let ready = result
                    .value()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if ready {
                    log_with_timer(start, "Render stabil terdeteksi");
                    return Ok(true);
                }
            }
            Err(e) => {
                eprintln!(
                    "[{:6.2}s] evaluate render_stable error: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
    }
    log_with_timer(start, "Timeout menunggu render stabil");
    Ok(false)
}


/// Tunggu network idle: tidak ada request baru untuk window tertentu hingga timeout
async fn wait_for_network_idle(
    start: &Instant,
    page: &chromiumoxide::Page,
    idle_window_ms: u64,
    overall_timeout_ms: u64,
) -> Result<bool, String> {
    log_with_timer(start, &format!(
        "Menunggu network idle (window={}ms, timeout={}ms)",
        idle_window_ms, overall_timeout_ms
    ));

    // Pendekatan sederhana: gunakan Performance API untuk estimasi aktivitas (resource entries)
    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_millis(overall_timeout_ms);
    let mut last_count: i64 = -1;
    let mut stable_since: Option<tokio::time::Instant> = None;

    while tokio::time::Instant::now() < deadline {
        let js = "(() => performance.getEntries().filter(e => e.initiatorType !== 'xmlhttprequest' || true).length)()";
        let current_count = match page.evaluate(js.to_string()).await {
            Ok(result) => {
                let count = result
                    .value()
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                count
            }
            Err(e) => {
                eprintln!("[{:6.2}s] evaluate perf error: {:?}", start.elapsed().as_secs_f64(), e);
                0
            }
        };

        if current_count == last_count {
            if stable_since.is_none() {
                stable_since = Some(tokio::time::Instant::now());
            }
            if let Some(since) = stable_since {
                if tokio::time::Instant::now() - since >= tokio::time::Duration::from_millis(idle_window_ms) {
                    log_with_timer(start, "Network idle terdeteksi");
                    return Ok(true);
                }
            }
        } else {
            last_count = current_count;
            stable_since = None;
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
    }

    log_with_timer(start, "Timeout menunggu network idle");
    Ok(false)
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
        // Handler harus tetap hidup selama browser aktif
        while let Some(event) = handler.next().await {
            match event {
                Ok(_) => {
                    // Memproses browser events
                }
                Err(e) => {
                    // Jangan pernah break; log dan lanjutkan agar handler tetap hidup
                    let err_str = format!("{:?}", e);
                    if err_str.contains("data did not match any variant of untagged enum Message") {
                        // Suppress total pesan Serde spesifik ini karena tidak berpengaruh ke operasi
                        continue;
                    }
                    eprintln!("Browser handler warning: {}", err_str);
                }
            }
        }
    });

    // Tunggu handler untuk start dan siap - beri waktu untuk inisialisasi
    log_with_timer(start, "Menunggu handler siap...");
    // Tambah jeda sedikit lebih lama untuk memastikan koneksi WS stabil
    tokio::time::sleep(tokio::time::Duration::from_millis(1200)).await;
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
async fn scrap(name: &str, wait_config: Option<String>) -> Result<String, String> {
    // Mulai timer dari awal fungsi
    let start = Instant::now();
    log_with_timer(&start, &format!("=== Memulai scraping: {} ===", name));
    
    // Setup browser dan handler
    let (browser, handler_handle) = setup_browser(&start).await?;
    
    // Pastikan cleanup selalu dipanggil
    let result = async {
        // Lakukan proses scraping
        log_with_timer(&start, &format!("Membuka halaman: {}", name));
        
        // Retry bertahap untuk new_page(): coba timeout lebih pendek dulu, lalu ulangi
        log_with_timer(&start, "Membuka halaman (percobaan 1, timeout 12s)...");
        let attempt1 = tokio::time::timeout(
            tokio::time::Duration::from_secs(12),
            browser.new_page(name)
        ).await;

        let page = match attempt1 {
            Ok(Ok(page)) => {
                log_with_timer(&start, "Halaman berhasil dibuka (percobaan 1)");
                page
            }
            Ok(Err(e)) => {
                log_with_timer(&start, &format!("Percobaan 1 gagal: {:?}", e));
                // Lanjutkan ke percobaan 2
                log_with_timer(&start, "Percobaan 2 setelah jeda singkat...");
                tokio::time::sleep(tokio::time::Duration::from_millis(1500)).await;
                match tokio::time::timeout(
                    tokio::time::Duration::from_secs(25),
                    browser.new_page(name)
                ).await {
                    Ok(Ok(page2)) => {
                        log_with_timer(&start, "Halaman berhasil dibuka (percobaan 2)");
                        page2
                    }
                    Ok(Err(e2)) => {
                        log_with_timer(&start, &format!("ERROR: Failed to create new page (percobaan 2): {:?}", e2));
                        return Err(format!("Failed to create new page: {}", e2));
                    }
                    Err(_) => {
                        log_with_timer(&start, "TIMEOUT: new_page() tidak selesai dalam 25 detik pada percobaan 2.");
                        return Err("Timeout: new_page() tidak selesai dalam 25 detik pada percobaan 2.".to_string());
                    }
                }
            }
            Err(_) => {
                log_with_timer(&start, "Percobaan 1 timeout. Coba lagi dengan timeout 25s...");
                match tokio::time::timeout(
                    tokio::time::Duration::from_secs(25),
                    browser.new_page(name)
                ).await {
                    Ok(Ok(page2)) => {
                        log_with_timer(&start, "Halaman berhasil dibuka (percobaan 2)");
                        page2
                    }
                    Ok(Err(e2)) => {
                        log_with_timer(&start, &format!("ERROR: Failed to create new page (percobaan 2): {:?}", e2));
                        return Err(format!("Failed to create new page: {}", e2));
                    }
                    Err(_) => {
                        log_with_timer(&start, "TIMEOUT: new_page() tidak selesai dalam 25 detik pada percobaan 2.");
                        return Err("Timeout: new_page() tidak selesai dalam 25 detik pada percobaan 2.".to_string());
                    }
                }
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
        // Versi cepat + konfigurasi: jika ada wait_config, gunakan cfg, jika tidak gunakan default heuristik
        let cfg_opt: Option<WaitConfig> = match wait_config {
            Some(json) => match serde_json::from_str::<WaitConfig>(&json) {
                Ok(cfg) => Some(cfg.with_defaults()),
                Err(e) => {
                    eprintln!("[{:6.2}s] Gagal parse wait_config: {:?}", start.elapsed().as_secs_f64(), e);
                    None
                }
            },
            None => None,
        };

        // 0) Coba render stabil generik tanpa mengetahui komponen (MutationObserver + PerformanceObserver)
        let min_text_len = if let Some(cfg) = &cfg_opt { cfg.min_text_length.unwrap_or(80) } else { 80 };
        let render_stable = wait_for_render_stable(&start, &page, 700, 5_000, min_text_len).await?;

        let content_ready = if render_stable { true } else if let Some(cfg) = &cfg_opt {
            wait_for_content_ready_cfg(&start, &page, cfg).await?
        } else {
            wait_for_content_ready(&start, &page, 4_000, 150).await?
        };
        if !content_ready {
            log_with_timer(&start, "Fallback cepat: delay 700ms");
            tokio::time::sleep(tokio::time::Duration::from_millis(700)).await;

            // Coba sekali lagi secara singkat
            let content_ready_retry = if let Some(cfg) = &cfg_opt {
                let mut retry_cfg = cfg.clone();
                retry_cfg.timeout_ms = Some(2_000);
                wait_for_content_ready_cfg(&start, &page, &retry_cfg).await?
            } else {
                wait_for_content_ready(&start, &page, 2_000, 150).await?
            };
            if !content_ready_retry {
                // Terakhir, network idle super singkat untuk situs yang relatif tenang
                let idle_short = wait_for_network_idle(&start, &page, 600, 3_000).await?;
                if !idle_short {
                    log_with_timer(&start, "Fallback terakhir: delay kecil 500ms");
                    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                }
            }
        }
        log_with_timer(&start, "Render dianggap siap, lanjut ambil HTML");
        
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