use crate::models::CleanupTotals;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn temp_directories() -> Vec<PathBuf> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let mut directories = Vec::new();

    // Avoid trusting TMPDIR/TEMP blindly: those environment variables can be
    // redirected to broad locations such as a home directory. Use known temp
    // locations and apply an ownership check to Unix temporary files.
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        directories.push(PathBuf::from(local).join("Temp"));
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    directories.push(PathBuf::from("/tmp"));

    #[cfg(target_os = "macos")]
    directories.push(home.join("Library/Caches"));

    #[cfg(target_os = "linux")]
    directories.push(home.join(".cache"));

    let mut seen = HashSet::new();
    directories
        .into_iter()
        .filter(|path| {
            fs::symlink_metadata(path)
                .map(|metadata| metadata.file_type().is_dir())
                .unwrap_or(false)
        })
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        // Never recurse through symlinks.
        if kind.is_dir() {
            collect_files(&path, files);
        } else if kind.is_file() {
            files.push(path);
        }
    }
}

fn owned_by_current_user(metadata: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // geteuid is used only to compare the owner of a file in /tmp; no
        // filesystem operation is performed through this call.
        metadata.uid() == unsafe { libc::geteuid() }
    }
    #[cfg(windows)]
    {
        // The only Windows location scanned is the current user's LOCALAPPDATA\Temp.
        let _ = metadata;
        true
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = metadata;
        false
    }
}

pub fn clean_system_temp<F>(cutoff: Option<SystemTime>, mut log: F) -> CleanupTotals
where
    F: FnMut(String),
{
    let mut totals = CleanupTotals::default();
    for directory in temp_directories() {
        let mut files = Vec::new();
        collect_files(&directory, &mut files);
        log(format!("Scanning {} ({} files)", directory.display(), files.len()));

        for file in files {
            let Ok(metadata) = fs::symlink_metadata(&file) else {
                totals.skipped += 1;
                continue;
            };
            if !metadata.file_type().is_file() || !owned_by_current_user(&metadata) {
                continue;
            }
            if let Some(limit) = cutoff {
                match metadata.modified() {
                    Ok(modified) if modified < limit => continue,
                    Ok(_) => {}
                    Err(_) => {
                        totals.skipped += 1;
                        continue;
                    }
                }
            }
            match fs::remove_file(&file) {
                Ok(()) => {
                    totals.files += 1;
                    totals.bytes += metadata.len();
                }
                Err(_) => totals.skipped += 1,
            }
        }
    }
    totals
}
