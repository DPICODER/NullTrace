use crate::models::CleanupTotals;
use crate::platform::home_dir;
#[cfg(target_os = "windows")]
use crate::platform::roaming_app_data;
use std::fs;
#[cfg(target_os = "macos")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "macos")]
use std::process::Stdio;
use std::time::SystemTime;

fn remove_one(path: &Path, cutoff: Option<SystemTime>, totals: &mut CleanupTotals) {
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

fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_dir())
        .unwrap_or(false)
}

fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            collect_files(&path, files);
        } else if kind.is_file() {
            files.push(path);
        }
    }
}

fn clear_shell_history(totals: &mut CleanupTotals, log: &mut impl FnMut(String)) {
    let home = home_dir();
    for name in [".bash_history", ".zsh_history", ".python_history"] {
        let path = home.join(name);
        if path.exists() {
            log(format!("Clearing {name} (full file)"));
            remove_one(&path, None, totals);
        }
    }
}

#[cfg(target_os = "windows")]
fn clear_platform_traces(cutoff: Option<SystemTime>, totals: &mut CleanupTotals, log: &mut impl FnMut(String)) {
    let recent = roaming_app_data().join("Microsoft/Windows/Recent");
    if is_real_directory(&recent) {
        log("Clearing Explorer recent-files list".to_string());
        let mut files = Vec::new();
        collect_files(&recent, &mut files);
        for file in files {
            remove_one(&file, cutoff, totals);
        }
    }

    log("Clearing current-user Run dialog history".to_string());
    match Command::new("reg.exe")
        .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU", "/va", "/f"])
        .output()
    {
        Ok(result) if result.status.success() => {}
        Ok(result) if result.status.code() == Some(1) => {
            // A missing RunMRU key or an already-empty key is harmless.
        }
        Ok(_) | Err(_) => totals.skipped += 1,
    }

    let powershell_history = roaming_app_data()
        .join("Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt");
    if powershell_history.exists() {
        log("Clearing PowerShell command history (full file)".to_string());
        remove_one(&powershell_history, None, totals);
    }
}

#[cfg(target_os = "macos")]
fn clear_platform_traces(cutoff: Option<SystemTime>, totals: &mut CleanupTotals, log: &mut impl FnMut(String)) {
    let recent = home_dir().join("Library/Application Support/com.apple.sharedfilelist");
    if is_real_directory(&recent) {
        log("Clearing Finder recent-items files".to_string());
        let mut files = Vec::new();
        collect_files(&recent, &mut files);
        for file in files {
            remove_one(&file, cutoff, totals);
        }
    }
    clear_shell_history(totals, log);
}

#[cfg(target_os = "linux")]
fn clear_platform_traces(_cutoff: Option<SystemTime>, totals: &mut CleanupTotals, log: &mut impl FnMut(String)) {
    let recently_used = home_dir().join(".local/share/recently-used.xbel");
    if recently_used.exists() {
        log("Clearing GTK recently-used list (full file)".to_string());
        remove_one(&recently_used, None, totals);
    }
    clear_shell_history(totals, log);
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn clear_platform_traces(_cutoff: Option<SystemTime>, _totals: &mut CleanupTotals, _log: &mut impl FnMut(String)) {}

#[cfg(target_os = "macos")]
fn run_with_empty_stdin(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&[]).map_err(|error| error.to_string())?;
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("{program} exited with {status}")) }
}

fn clear_clipboard(log: &mut impl FnMut(String), totals: &mut CleanupTotals) {
    log("Clearing system clipboard".to_string());

    #[cfg(target_os = "windows")]
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "Set-Clipboard -Value $null"])
        .output()
        .map_err(|error| error.to_string())
        .and_then(|output| if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_string()) });

    #[cfg(target_os = "macos")]
    let result = run_with_empty_stdin("pbcopy", &[]);

    #[cfg(target_os = "linux")]
    let result = {
        // Wayland first (KDE Wayland sessions commonly provide wl-copy), then
        // X11 helpers. No helper means we report a skip instead of false success.
        let wayland = Command::new("wl-copy").arg("--clear").status();
        match wayland {
            Ok(status) if status.success() => Ok(()),
            _ => {
                let xsel = Command::new("xsel").args(["--clipboard", "--clear"]).status();
                match xsel {
                    Ok(status) if status.success() => Ok(()),
                    _ => Err("No working clipboard helper found (install wl-clipboard or xsel).".to_string()),
                }
            }
        }
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let result: Result<(), String> = Err("Clipboard clearing is unsupported on this OS.".to_string());

    if let Err(error) = result {
        log(format!("Clipboard not cleared: {error}"));
        totals.skipped += 1;
    }
}

pub fn clear_activity_traces<F>(cutoff: Option<SystemTime>, mut log: F) -> CleanupTotals
where
    F: FnMut(String),
{
    let mut totals = CleanupTotals::default();
    clear_platform_traces(cutoff, &mut totals, &mut log);
    clear_clipboard(&mut log, &mut totals);
    totals
}
