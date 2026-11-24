// src/debug_log.rs
// Lightweight debug logger writing to %LOCALAPPDATA%\BatteryHub\debug.log
// Auto-rotates at 256 KB. Zero extra background threads or timers.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);

const MAX_LOG_SIZE: u64 = 256 * 1024; // 256 KB

pub fn set_debug_enabled(enabled: bool) {
    DEBUG_ENABLED.store(enabled, Ordering::Relaxed);
    if enabled {
        log_debug("=== BatteryHub Debug Logging Initialized ===");
    }
}

pub fn is_debug_enabled() -> bool {
    DEBUG_ENABLED.load(Ordering::Relaxed)
}

fn get_log_file_path() -> Option<PathBuf> {
    let local_appdata = std::env::var_os("LOCALAPPDATA")?;
    let mut dir = PathBuf::from(local_appdata);
    dir.push("BatteryHub");
    let _ = fs::create_dir_all(&dir);
    dir.push("debug.log");
    Some(dir)
}

pub fn log_debug(msg: &str) {
    if !DEBUG_ENABLED.load(Ordering::Relaxed) {
        return;
    }

    let path = match get_log_file_path() {
        Some(p) => p,
        None => return,
    };

    // Check size for rotation
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() >= MAX_LOG_SIZE {
            let mut old_path = path.clone();
            old_path.set_extension("log.old");
            let _ = fs::remove_file(&old_path);
            let _ = fs::rename(&path, &old_path);
        }
    }

    #[repr(C)]
    struct SYSTEMTIME {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    }
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };

    let timestamp = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.w_year, st.w_month, st.w_day, st.w_hour, st.w_minute, st.w_second, st.w_milliseconds
    );

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {}", timestamp, msg);
    }
}
