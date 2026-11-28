use crate::browser;
use crate::cleaner;
use crate::dns;
use crate::models::{BrowserCleanupResult, BrowserSummary, CleanupReport, LogEvent};
use crate::system;
use crate::traces;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};

fn emit_log(app: &AppHandle, step: &str, message: impl Into<String>) {
    let event = LogEvent { step: step.to_string(), message: message.into() };
    // A closed or not-yet-attached renderer must not break the cleanup itself.
    let _ = app.emit("cleanup-log", event);
}

fn cutoff_from_period(period_key: &str) -> Result<Option<SystemTime>, String> {
    let seconds = match period_key {
        "1h" => Some(60 * 60),
        "24h" => Some(24 * 60 * 60),
        "7d" => Some(7 * 24 * 60 * 60),
        "30d" => Some(30 * 24 * 60 * 60),
        "all" => None,
        _ => return Err(format!("Unsupported purge window: {period_key}")),
    };
    Ok(seconds.and_then(|value| SystemTime::now().checked_sub(Duration::from_secs(value))))
}

#[tauri::command]
pub fn scan_browsers(app: AppHandle) -> Vec<BrowserSummary> {
    emit_log(&app, "scan", "Checking known browser profile locations...");
    let detected = browser::detect_browsers();
    if detected.is_empty() {
        emit_log(&app, "scan", "No supported browser profiles were found.");
    } else {
        for item in &detected {
            emit_log(
                &app,
                "scan",
                format!(
                    "Found {} ({} {})",
                    item.summary.name,
                    item.summary.profile_count,
                    if item.summary.profile_count == 1 { "profile" } else { "profiles" }
                ),
            );
        }
    }
    detected.into_iter().map(|item| item.summary).collect()
}

#[tauri::command]
pub fn clean_browsers(app: AppHandle, period_key: String) -> Result<CleanupReport, String> {
    let cutoff = cutoff_from_period(&period_key)?;
    let browsers = browser::detect_browsers();
    let mut report = CleanupReport::default();

    if browsers.is_empty() {
        emit_log(&app, "browsers", "No supported browser profiles were found.");
        return Ok(report);
    }

    for detected in browsers {
        if browser::is_browser_running(&detected.summary.id) {
            emit_log(
                &app,
                "browsers",
                format!("{} is running; skipped its profiles to avoid unlinking live browser files.", detected.summary.name),
            );
            report.skipped += 1;
            report.browsers.push(BrowserCleanupResult {
                name: detected.summary.name,
                files: 0,
                bytes: 0,
                skipped: 1,
            });
            continue;
        }
        emit_log(&app, "browsers", format!("Starting cleanup: {}", detected.summary.name));
        let totals = cleaner::clean_browser(&detected, cutoff, |message| {
            emit_log(&app, "browsers", message);
        });
        emit_log(
            &app,
            "browsers",
            format!("{}: {} files removed, {} skipped", detected.summary.name, totals.files, totals.skipped),
        );
        report.add(&totals);
        report.browsers.push(BrowserCleanupResult {
            name: detected.summary.name,
            files: totals.files,
            bytes: totals.bytes,
            skipped: totals.skipped,
        });
    }
    Ok(report)
}

#[tauri::command]
pub fn flush_dns(app: AppHandle) -> crate::models::DnsResult {
    emit_log(&app, "dns", format!("Running native DNS cache flush for {}", std::env::consts::OS));
    let result = dns::flush_dns();
    emit_log(&app, "dns", result.output.clone());
    result
}

#[tauri::command]
pub fn clean_system_temp(app: AppHandle, period_key: String) -> Result<CleanupReport, String> {
    let cutoff = cutoff_from_period(&period_key)?;
    let totals = system::clean_system_temp(cutoff, |message| emit_log(&app, "temp", message));
    emit_log(
        &app,
        "temp",
        format!("Removed {} files, skipped {}", totals.files, totals.skipped),
    );
    Ok(CleanupReport {
        files: totals.files,
        bytes: totals.bytes,
        skipped: totals.skipped,
        browsers: Vec::new(),
    })
}

#[tauri::command]
pub fn clean_activity_traces(app: AppHandle, period_key: String) -> Result<CleanupReport, String> {
    let cutoff = cutoff_from_period(&period_key)?;
    let totals = traces::clear_activity_traces(cutoff, |message| emit_log(&app, "traces", message));
    emit_log(
        &app,
        "traces",
        format!("Removed {} files, skipped {}", totals.files, totals.skipped),
    );
    Ok(CleanupReport {
        files: totals.files,
        bytes: totals.bytes,
        skipped: totals.skipped,
        browsers: Vec::new(),
    })
}

