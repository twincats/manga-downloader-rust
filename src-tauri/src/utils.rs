use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

// Global flag untuk mengaktifkan/nonaktifkan log_with_timer
static LOG_ENABLED: AtomicBool = AtomicBool::new(true);

/// Helper function untuk log dengan timer
pub fn log_with_timer(start: &Instant, message: &str) {
    if !LOG_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let elapsed = start.elapsed();
    println!("[{:6.2}s] {}", elapsed.as_secs_f64(), message);
}

/// Mengatur status log timer (on/off)
pub fn set_log_enabled(enabled: bool) {
    LOG_ENABLED.store(enabled, Ordering::Relaxed);
}
