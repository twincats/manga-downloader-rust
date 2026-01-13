use crate::utils::log_with_timer;
use chromiumoxide::{element::Element, Browser, BrowserConfig, Page};
use futures::StreamExt;
use serde::Deserialize;
use std::future::Future;
use std::time::Instant;
use tokio::task::JoinHandle;

/// Konfigurasi fleksibel untuk sinyal konten siap lintas situs
#[derive(Debug, Deserialize, Clone)]
pub struct WaitConfig {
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
    skip_waits: Option<bool>,
    skip_render_stable: Option<bool>,
    skip_navigation_wait: Option<bool>,
    navigation_timeout_ms: Option<u64>,
}

impl WaitConfig {
    pub fn with_defaults(self) -> Self {
        Self {
            container_selectors: Some(self.container_selectors.unwrap_or_else(|| {
                vec![
                    "#app".to_string(),
                    "#root".to_string(),
                    ".content".to_string(),
                    "main".to_string(),
                ]
            })),
            content_selectors: Some(self.content_selectors.unwrap_or_else(|| {
                vec![
                    ".reader".to_string(),
                    "#viewer".to_string(),
                    "img".to_string(),
                    "canvas".to_string(),
                ]
            })),
            min_text_length: Some(self.min_text_length.unwrap_or(80)),
            require_image_loaded: Some(self.require_image_loaded.unwrap_or(true)),
            timeout_ms: Some(self.timeout_ms.unwrap_or(4_000)),
            poll_ms: Some(self.poll_ms.unwrap_or(150)),
            skip_waits: Some(self.skip_waits.unwrap_or(false)),
            skip_render_stable: Some(self.skip_render_stable.unwrap_or(false)),
            skip_navigation_wait: Some(self.skip_navigation_wait.unwrap_or(false)),
            navigation_timeout_ms: Some(self.navigation_timeout_ms.unwrap_or(15_000)),
        }
    }

    pub fn skip_waits(&self) -> bool {
        self.skip_waits.unwrap_or(false)
    }

    pub fn skip_render_stable(&self) -> bool {
        self.skip_render_stable.unwrap_or(false)
    }

    pub fn skip_navigation_wait(&self) -> bool {
        self.skip_navigation_wait.unwrap_or(false)
    }

    pub fn navigation_timeout_ms(&self) -> u64 {
        self.navigation_timeout_ms.unwrap_or(15_000)
    }
}

/// Helper: parse wait_config JSON menjadi WaitConfig dengan default
#[allow(dead_code)]
pub fn parse_wait_config(wait_config: Option<String>, start: &Instant) -> Option<WaitConfig> {
    match wait_config {
        Some(json) => match serde_json::from_str::<WaitConfig>(&json) {
            Ok(cfg) => Some(cfg.with_defaults()),
            Err(e) => {
                eprintln!(
                    "[{:6.2}s] Gagal parse wait_config: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
                None
            }
        },
        None => None,
    }
}

/// Tunggu konten siap menggunakan heuristik cepat yang umum di berbagai situs
async fn wait_for_content_ready(
    start: &Instant,
    page: &Page,
    timeout_ms: u64,
    poll_ms: u64,
) -> anyhow::Result<bool> {
    log_with_timer(
        start,
        &format!(
            "Menunggu konten siap (timeout={}ms, poll={}ms)",
            timeout_ms, poll_ms
        ),
    );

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
                let ready = result.value().and_then(|v| v.as_bool()).unwrap_or(false);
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
    page: &Page,
    cfg: &WaitConfig,
) -> anyhow::Result<bool> {
    let cfg = cfg.clone().with_defaults();
    let timeout_ms = cfg.timeout_ms.unwrap();
    let poll_ms = cfg.poll_ms.unwrap();
    let min_text = cfg.min_text_length.unwrap();
    let require_img = cfg.require_image_loaded.unwrap();
    let containers_json =
        serde_json::to_string(&cfg.container_selectors.unwrap()).unwrap_or("[]".to_string());
    let contents_json =
        serde_json::to_string(&cfg.content_selectors.unwrap()).unwrap_or("[]".to_string());

    log_with_timer(
        start,
        &format!(
            "Menunggu konten siap (cfg, timeout={}ms, poll={}ms)",
            timeout_ms, poll_ms
        ),
    );

    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_millis(timeout_ms);

    let js = format!(
        r#"(() => {{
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
                let ready = result.value().and_then(|v| v.as_bool()).unwrap_or(false);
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

/// Tunggu render stabil tanpa mengetahui komponen spesifik
async fn wait_for_render_stable(
    start: &Instant,
    page: &Page,
    idle_window_ms: u64,
    overall_timeout_ms: u64,
    min_text_length: usize,
) -> anyhow::Result<bool> {
    log_with_timer(
        start,
        &format!(
            "Menunggu render stabil (idle={}ms, timeout={}ms)",
            idle_window_ms, overall_timeout_ms
        ),
    );

    let deadline =
        tokio::time::Instant::now() + tokio::time::Duration::from_millis(overall_timeout_ms);
    let idle_ms_str = idle_window_ms.to_string();
    let min_text_str = min_text_length.to_string();

    let js = format!(
        r#"(() => {{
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
                let ready = result.value().and_then(|v| v.as_bool()).unwrap_or(false);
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
    page: &Page,
    idle_window_ms: u64,
    overall_timeout_ms: u64,
) -> anyhow::Result<bool> {
    log_with_timer(
        start,
        &format!(
            "Menunggu network idle (window={}ms, timeout={}ms)",
            idle_window_ms, overall_timeout_ms
        ),
    );

    let deadline =
        tokio::time::Instant::now() + tokio::time::Duration::from_millis(overall_timeout_ms);
    let mut last_count: i64 = -1;
    let mut stable_since: Option<tokio::time::Instant> = None;

    while tokio::time::Instant::now() < deadline {
        let js = "(() => performance.getEntries().filter(e => e.initiatorType !== 'xmlhttprequest' || true).length)()";
        let current_count = match page.evaluate(js.to_string()).await {
            Ok(result) => {
                let count = result.value().and_then(|v| v.as_i64()).unwrap_or(0);
                count
            }
            Err(e) => {
                eprintln!(
                    "[{:6.2}s] evaluate perf error: {:?}",
                    start.elapsed().as_secs_f64(),
                    e
                );
                0
            }
        };

        if current_count == last_count {
            if stable_since.is_none() {
                stable_since = Some(tokio::time::Instant::now());
            }
            if let Some(since) = stable_since {
                if tokio::time::Instant::now() - since
                    >= tokio::time::Duration::from_millis(idle_window_ms)
                {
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
pub async fn setup_browser(start: &Instant) -> anyhow::Result<(Browser, JoinHandle<()>)> {
    // Build browser config dalam headless mode
    let config = BrowserConfig::builder()
        .build()
        .map_err(|e| anyhow::anyhow!("Failed to build browser config: {}", e))?;

    // Launch browser
    log_with_timer(start, "Launching browser...");
    let (browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| {
            let error_str = format!("{:?}", e);
            if error_str.contains("exited with status") {
                anyhow::anyhow!("Failed to launch browser: {}\n\nPastikan Chrome atau Edge terinstall dan coba jalankan sebagai Administrator", e)
            } else {
                anyhow::anyhow!("Failed to launch browser: {}", e)
            }
        })?;
    log_with_timer(start, "Browser berhasil diluncurkan");

    // Spawn handler di background
    log_with_timer(start, "Spawning browser handler...");
    let handler_handle = tokio::spawn(async move {
        while let Some(event) = handler.next().await {
            match event {
                Ok(_) => {
                    // Memproses browser events
                }
                Err(e) => {
                    let err_str = format!("{:?}", e);
                    if err_str.contains("data did not match any variant of untagged enum Message") {
                        continue;
                    }
                    eprintln!("Browser handler warning: {}", err_str);
                }
            }
        }
    });

    log_with_timer(start, "Menunggu handler siap...");
    tokio::time::sleep(tokio::time::Duration::from_millis(1200)).await;
    log_with_timer(start, "Handler siap");

    Ok((browser, handler_handle))
}

/// Cleanup browser dan handler
pub async fn cleanup_browser(
    start: &Instant,
    mut browser: Browser,
    handler_handle: JoinHandle<()>,
) -> anyhow::Result<()> {
    log_with_timer(start, "Menutup browser...");
    browser
        .close()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to close browser: {}", e))?;

    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;

    log_with_timer(start, "Menghentikan handler...");
    handler_handle.abort();

    Ok(())
}

/// Helper: buka halaman dengan retry bertahap
/// Mencoba menggunakan halaman yang sudah ada (existing tab) terlebih dahulu untuk performa,
/// baru membuat halaman baru jika tidak ada.
pub async fn new_page_with_retry(
    start: &Instant,
    browser: &Browser,
    url: &str,
) -> anyhow::Result<Page> {
    // 1. Coba gunakan halaman yang sudah ada (biasanya tab 'about:blank' saat browser launch)
    // Ini lebih cepat daripada membuat target baru.
    log_with_timer(start, "Mengecek halaman yang tersedia...");
    if let Ok(pages) = browser.pages().await {
        if let Some(page) = pages.first() {
            log_with_timer(
                start,
                "Menggunakan halaman yang sudah ada (reuse existing tab)",
            );
            if let Err(e) = page.goto(url).await {
                log_with_timer(
                    start,
                    &format!(
                        "Gagal navigasi di existing page: {:?}, mencoba buat page baru...",
                        e
                    ),
                );
                // Fallthrough ke logika new_page di bawah
            } else {
                return Ok(page.clone());
            }
        }
    }

    // 2. Jika tidak ada existing page atau gagal, buat page baru dengan retry
    log_with_timer(start, "Membuka halaman baru (percobaan 1, timeout 12s)...");
    let attempt1 =
        tokio::time::timeout(tokio::time::Duration::from_secs(12), browser.new_page(url)).await;

    match attempt1 {
        Ok(Ok(page)) => {
            log_with_timer(start, "Halaman baru berhasil dibuka (percobaan 1)");
            Ok(page)
        }
        Ok(Err(e)) => {
            log_with_timer(start, &format!("Percobaan 1 gagal: {:?}", e));
            log_with_timer(start, "Percobaan 2 setelah jeda singkat...");
            tokio::time::sleep(tokio::time::Duration::from_millis(1500)).await;
            match tokio::time::timeout(tokio::time::Duration::from_secs(25), browser.new_page(url))
                .await
            {
                Ok(Ok(page2)) => {
                    log_with_timer(start, "Halaman baru berhasil dibuka (percobaan 2)");
                    Ok(page2)
                }
                Ok(Err(e2)) => {
                    log_with_timer(
                        start,
                        &format!("ERROR: Failed to create new page (percobaan 2): {:?}", e2),
                    );
                    Err(anyhow::anyhow!("Failed to create new page: {}", e2))
                }
                Err(_) => {
                    log_with_timer(
                        start,
                        "TIMEOUT: new_page() tidak selesai dalam 25 detik pada percobaan 2.",
                    );
                    Err(anyhow::anyhow!(
                        "Timeout: new_page() tidak selesai dalam 25 detik pada percobaan 2."
                    ))
                }
            }
        }
        Err(_) => {
            log_with_timer(
                start,
                "Percobaan 1 timeout. Coba lagi dengan timeout 25s...",
            );
            match tokio::time::timeout(tokio::time::Duration::from_secs(25), browser.new_page(url))
                .await
            {
                Ok(Ok(page2)) => {
                    log_with_timer(start, "Halaman baru berhasil dibuka (percobaan 2)");
                    Ok(page2)
                }
                Ok(Err(e2)) => {
                    log_with_timer(
                        start,
                        &format!("ERROR: Failed to create new page (percobaan 2): {:?}", e2),
                    );
                    Err(anyhow::anyhow!("Failed to create new page: {}", e2))
                }
                Err(_) => {
                    log_with_timer(
                        start,
                        "TIMEOUT: new_page() tidak selesai dalam 25 detik pada percobaan 2.",
                    );
                    Err(anyhow::anyhow!(
                        "Timeout: new_page() tidak selesai dalam 25 detik pada percobaan 2."
                    ))
                }
            }
        }
    }
}

/// Helper: flow tunggu konten siap dengan default bawaan
pub async fn wait_until_content_ready_flow(
    start: &Instant,
    page: &Page,
    cfg_opt: Option<WaitConfig>,
) -> anyhow::Result<()> {
    if cfg_opt.as_ref().is_some_and(|cfg| cfg.skip_waits()) {
        return Ok(());
    }

    // 0) Render stabil generik (MutationObserver + PerformanceObserver) terlebih dahulu
    let min_text_len = if let Some(cfg) = &cfg_opt {
        cfg.min_text_length.unwrap_or(80)
    } else {
        80
    };
    let skip_render_stable = cfg_opt.as_ref().is_some_and(|cfg| cfg.skip_render_stable());

    let render_stable = if skip_render_stable {
        false
    } else {
        wait_for_render_stable(start, page, 700, 5_000, min_text_len).await?
    };

    // 1) Jika belum stabil, atau sebagai konfirmasi, cek readiness konten
    let content_ready = if render_stable {
        true
    } else if let Some(cfg) = &cfg_opt {
        wait_for_content_ready_cfg(start, page, cfg).await?
    } else {
        wait_for_content_ready(start, page, 4_000, 150).await?
    };

    if !content_ready {
        log_with_timer(start, "Fallback cepat: delay 700ms");
        tokio::time::sleep(tokio::time::Duration::from_millis(700)).await;

        // 2) Coba sekali lagi secara singkat
        let content_ready_retry = if let Some(cfg) = &cfg_opt {
            let mut retry_cfg = cfg.clone();
            retry_cfg.timeout_ms = Some(2_000);
            wait_for_content_ready_cfg(start, page, &retry_cfg).await?
        } else {
            wait_for_content_ready(start, page, 2_000, 150).await?
        };

        if !content_ready_retry {
            // 3) Terakhir, network idle super singkat untuk situs yang relatif tenang
            let idle_short = wait_for_network_idle(start, page, 600, 3_000).await?;
            if !idle_short {
                log_with_timer(start, "Fallback terakhir: delay kecil 500ms");
                tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
            }
        }
    }

    Ok(())
}

pub async fn browser_scrape<F, Fut>(
    url: String,
    wait_config: Option<WaitConfig>,
    scrape_func: F,
) -> anyhow::Result<String>
where
    F: FnOnce(Page) -> Fut,
    Fut: Future<Output = anyhow::Result<String>>,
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

        let cfg_opt: Option<WaitConfig> = wait_config.map(|cfg| cfg.with_defaults());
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

pub struct DomQuery<'a> {
    page: &'a Page,
}

impl<'a> DomQuery<'a> {
    #[allow(dead_code)]
    pub fn new(page: &'a Page) -> Self {
        Self { page }
    }

    /* =========================
       ELEMENT FINDING
    ========================== */

    // first element (CSS)
    #[allow(dead_code)]
    pub async fn first(&self, selector: &str) -> anyhow::Result<Element> {
        Ok(self.page.find_element(selector).await?)
    }

    // multiple elements (CSS)
    #[allow(dead_code)]
    pub async fn all(&self, selector: &str) -> anyhow::Result<Vec<Element>> {
        Ok(self.page.find_elements(selector).await?)
    }

    /* =========================
       DATA EXTRACTION
    ========================== */

    // innerText
    #[allow(dead_code)]
    pub async fn text(&self, el: &Element) -> anyhow::Result<String> {
        Ok(el
            .inner_text()
            .await?
            .unwrap_or_default()
            .trim()
            .to_string())
    }

    // attribute value
    #[allow(dead_code)]
    pub async fn attr(&self, el: &Element, name: &str) -> anyhow::Result<Option<String>> {
        Ok(el.attribute(name).await?)
    }

    /* =========================
       CHAINING (scoped query)
    ========================== */

    // find child from parent element
    #[allow(dead_code)]
    pub async fn child(&self, el: &Element, selector: &str) -> anyhow::Result<Element> {
        Ok(el.find_element(selector).await?)
    }

    #[allow(dead_code)]
    pub async fn children(&self, el: &Element, selector: &str) -> anyhow::Result<Vec<Element>> {
        Ok(el.find_elements(selector).await?)
    }
}

pub struct ElementQuery<'a> {
    el: &'a Element,
}

impl<'a> ElementQuery<'a> {
    #[allow(dead_code)]
    pub fn new(el: &'a Element) -> Self {
        Self { el }
    }

    #[allow(dead_code)]
    pub async fn first(&self, selector: &str) -> anyhow::Result<Element> {
        Ok(self.el.find_element(selector).await?)
    }

    pub async fn text(&self, selector: &str) -> anyhow::Result<String> {
        Ok(self
            .el
            .find_element(selector)
            .await?
            .inner_text()
            .await?
            .unwrap_or_default()
            .trim()
            .to_string())
    }

    #[allow(dead_code)]
    pub async fn attr(&self, selector: &str, name: &str) -> anyhow::Result<Option<String>> {
        Ok(self
            .el
            .find_element(selector)
            .await?
            .attribute(name)
            .await?)
    }

    #[allow(dead_code)]
    pub async fn text_or_attr(
        &self,
        text_selector: &str,
        attr_selector: &str,
        attr_name: &str,
    ) -> String {
        if let Ok(text) = self.text(text_selector).await {
            if !text.is_empty() {
                return text;
            }
        }

        if let Ok(Some(attr)) = self.attr(attr_selector, attr_name).await {
            return attr;
        }

        String::new()
    }
}
