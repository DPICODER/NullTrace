use crate::models::{Browser, CleanupTotals};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const CHROMIUM_CACHE_DIRS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "Media Cache",
    "Service Worker/CacheStorage",
];
const CHROMIUM_FULL_CLEAR_FILES: &[&str] = &[
    "Cookies",
    "Cookies-journal",
    "History",
    "History-journal",
];
const GECKO_CACHE_DIRS: &[&str] = &["cache2", "startupCache", "shader-cache"];
const GECKO_FULL_CLEAR_FILES: &[&str] = &[
    "cookies.sqlite",
    "cookies.sqlite-wal",
    "places.sqlite-wal",
];

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else { continue };
        // Symlinks are deliberately ignored. We never traverse them or delete
        // their targets, even if they point into a known cache directory.
        if file_type.is_dir() {
            collect_files(&path, out);
        } else if file_type.is_file() {
            out.push(path);
        }
    }
}

fn remove_file(path: &Path, cutoff: Option<SystemTime>, totals: &mut CleanupTotals) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        totals.skipped += 1;
        return;
    };
    if !metadata.file_type().is_file() {
        totals.skipped += 1;
        return;
    }
    if let Some(limit) = cutoff {
        match metadata.modified() {
            Ok(modified) if modified < limit => return,
            Ok(_) => {}
            Err(_) => {
                totals.skipped += 1;
                return;
            }
        }
    }

    match fs::remove_file(path) {
        Ok(()) => {
            totals.files += 1;
            totals.bytes += metadata.len();
        }
        Err(_) => totals.skipped += 1,
    }
}

pub fn clean_browser<F>(browser: &Browser, cutoff: Option<SystemTime>, mut log: F) -> CleanupTotals
where
    F: FnMut(String),
{
    let mut totals = CleanupTotals::default();
    let (cache_dirs, full_clear_files) = if browser.summary.engine == "gecko" {
        (GECKO_CACHE_DIRS, GECKO_FULL_CLEAR_FILES)
    } else {
        (CHROMIUM_CACHE_DIRS, CHROMIUM_FULL_CLEAR_FILES)
    };

    for profile in &browser.profiles {
        for relative in cache_dirs {
            let target = profile.join(relative);
            let Ok(metadata) = fs::symlink_metadata(&target) else { continue };
            if !metadata.file_type().is_dir() {
                continue;
            }
            let mut files = Vec::new();
            collect_files(&target, &mut files);
            log(format!("{}: scanning {} ({} files)", browser.summary.name, relative, files.len()));
            for file in files {
                remove_file(&file, cutoff, &mut totals);
            }
        }

        for filename in full_clear_files {
            let target = profile.join(filename);
            if target.exists() {
                log(format!("{}: clearing {} (full database/sidecar)", browser.summary.name, filename));
                // These SQLite files are removed only as whole files, matching
                // the original NULLTRACE behavior. The browser must be closed.
                remove_file(&target, None, &mut totals);
            }
        }
    }

    totals
}
