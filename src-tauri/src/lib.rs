mod browser;
mod cleaner;
mod commands;
mod dns;
mod models;
mod platform;
mod system;
mod traces;

use commands::{clean_activity_traces, clean_browsers, clean_system_temp, flush_dns, scan_browsers};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            scan_browsers,
            clean_browsers,
            flush_dns,
            clean_system_temp,
            clean_activity_traces
        ])
        .run(tauri::generate_context!())
        .expect("error while running NULLTRACE");
}
