mod error;
mod scraper;
mod utils;
mod scrap;

use crate::error::command::CommandError;
use crate::scraper::{browser_scrape, DomQuery, ElementQuery, WaitConfig};
use crate::utils::{log_with_timer, set_log_enabled};
use crate::scrap::rules::{ApiRequest, ApiStep, ApiWorkflow, ExtractRule, FieldRule, SiteRule, Strategy};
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
async fn scrap(name: &str, wait_config: Option<WaitConfig>) -> Result<String, CommandError> {
    let url = name.to_string();
    browser_scrape(url.clone(), wait_config, |page| async move {
        let dom = DomQuery::new(&page);

        // 1. Cari Title (div[data-slot="card-title"])
        let title_selector = "div[data-slot=\"card-title\"]";
        log_with_timer(
            &Instant::now(),
            &format!("Mencari title dengan selector: {}", title_selector),
        );

        let title = match dom.first(title_selector).await {
            Ok(element) => match dom.text(&element).await {
                Ok(text) => {
                    log_with_timer(&Instant::now(), &format!("Title ditemukan: {}", text));
                    Some(text)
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
        match dom.all(container_selector).await {
            Ok(elements) => {
                for element in elements {
                    let el_q = ElementQuery::new(&element);
                    let chapter_text = el_q.text("a > p:first-child").await.unwrap_or_default();
                    let time_text = el_q.text("a > p:last-child").await.unwrap_or_default();

                    if !chapter_text.is_empty() {
                        chapters.push(serde_json::json!({
                            "chapter": chapter_text,
                            "time": time_text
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
                .map_err(|e| anyhow::anyhow!("Failed to get content: {}", e))?;
             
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
        Ok(serde_json::to_string_pretty(&result_json)?)
    })
    .await
    .map_err(CommandError::from)
}

#[tauri::command]
async fn scrap_by_rules() -> anyhow::Result<String, CommandError> {
    println!("scrap_by_rules invoked");
    
    let mut headers = std::collections::HashMap::new();
    headers.insert(
        "User-Agent".to_string(),
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36".to_string(),
    );

    let site_rule = SiteRule {
        site: "Mangadex Test".to_string(),
        domains: vec!["api.mangadex.org".to_string()],
        strategy: Strategy::Api,
        wait_for: None,
        entry: None,
        api: Some(ApiWorkflow {
            steps: vec![ApiStep {
                id: "step1".to_string(),
                request: ApiRequest {
                    url: "https://api.mangadex.org/manga/{id}".to_string(),
                    method: Some("GET".to_string()),
                    headers: Some(headers),
                },
            }],
        }),
        extract: vec![FieldRule {
            name: "title".to_string(),
            multiple: false,
            kind: ExtractRule::Json {
                path: "$.data.attributes.title['ja-ro']".to_string(),
                from: Some("step1".to_string()),
                children: None,
                trim: false,
                regex: None,
            },
        }],
    };

    println!("Using rule for site: {} (domains: {:?})", site_rule.site, site_rule.domains);

    let data = crate::scrap::engine::scrape(&site_rule, "4c201082-cd67-4370-bb3b-202ea8a0f233")
        .await
        .map_err(CommandError::from)?;

    println!("data : {}", data);
    Ok(data.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, scrap, set_logging, scrap_by_rules])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
