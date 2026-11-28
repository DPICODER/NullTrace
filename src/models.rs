use std::path::PathBuf;

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct DnsResult {
    pub ok: bool,
    pub output: String,
}
