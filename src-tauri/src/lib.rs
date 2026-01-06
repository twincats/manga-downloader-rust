use chromiumoxide::{Browser, BrowserConfig};
// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, scrap])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
async fn scrap(name: &str) -> Result<String, String> {
    // Launch browser with chromiumoxide in headless mode (no window)
    // By default, BrowserConfig runs in headless mode unless .with_head() is called
    let config = BrowserConfig::builder()
        .build()
        .map_err(|e| format!("Failed to build browser config: {}", e))?;
    
    let (mut browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| format!("Failed to launch browser: {}", e))?;

    use futures::StreamExt;
    
    // Spawn handler FIRST and let it run - it MUST be active before browser operations
    // Handler processes browser events - some parsing errors are normal and can be ignored
    let handler_handle = tokio::spawn(async move {
        while let Some(event) = handler.next().await {
            match event {
                Ok(_) => {
                    // Continue processing browser events - this is critical!
                }
                Err(e) => {
                    // Some parsing errors are normal (e.g., unknown message types)
                    // Only log them, don't break - handler must keep running
                    let error_str = format!("{:?}", e);
                    if !error_str.contains("data did not match any variant") {
                        // Only break on serious errors, not parsing errors
                        eprintln!("Browser handler error: {:?}", e);
                        break;
                    }
                    // Continue for parsing errors - they're usually harmless
                }
            }
        }
    });

    // Wait for handler to start and be ready - give it time to initialize
    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

    // Now perform scraping operations - handler is already running in background
    let page = browser
        .new_page("https://example.com")
        .await
        .map_err(|e| format!("Failed to create new page: {}", e))?;
    
    let html = page
        .wait_for_navigation()
        .await
        .map_err(|e| format!("Failed to wait for navigation: {}", e))?
        .content()
        .await
        .map_err(|e| format!("Failed to get content: {}", e))?;
    
    println!("Scraped HTML:\n{}", html);

    // Close browser properly - this will cause handler stream to end
    browser.close().await.map_err(|e| format!("Failed to close browser: {}", e))?;
    
    // Wait a bit for handler to finish processing
    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
    
    // Abort handler if still running
    handler_handle.abort();
    
    let result = Ok(html);
    
    match result {
        Ok(html) => Ok(format!("Scraped content for: {}! HTML length: {} bytes", name, html.len())),
        Err(e) => Err(e),
    }
}