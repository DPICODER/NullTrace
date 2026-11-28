use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSummary {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub profile_count: usize,
}

#[derive(Debug, Clone)]
pub struct Browser {
    pub summary: BrowserSummary,
    pub profiles: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEvent {
    pub step: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CleanupTotals {
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserCleanupResult {
    pub name: String,
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CleanupReport {
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
    pub browsers: Vec<BrowserCleanupResult>,
}

impl CleanupReport {
    pub fn add(&mut self, totals: &CleanupTotals) {
        self.files += totals.files;
        self.bytes += totals.bytes;
        self.skipped += totals.skipped;
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DnsResult {
    pub ok: bool,
    pub output: String,
}
