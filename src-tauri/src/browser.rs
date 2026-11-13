use crate::models::{Browser, BrowserSummary};
use crate::platform::{home_dir, is_profile_name};
#[cfg(target_os = "linux")]
use crate::platform::config_home;
#[cfg(target_os = "windows")]
use crate::platform::{local_app_data, roaming_app_data};
use std::fs;
use std::path::{Path, PathBuf};

struct Candidate {
    id: &'static str,
    name: &'static str,
    engine: &'static str,
    root: PathBuf,
    root_is_profile: bool,
}

fn candidates() -> Vec<Candidate> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let home = home_dir();
    let mut out = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let local = local_app_data();
        let roaming = roaming_app_data();
        out.extend([
            Candidate { id: "chrome", name: "Google Chrome", engine: "chromium", root: local.join("Google/Chrome/User Data"), root_is_profile: false },
            Candidate { id: "edge", name: "Microsoft Edge", engine: "chromium", root: local.join("Microsoft/Edge/User Data"), root_is_profile: false },
            Candidate { id: "brave", name: "Brave", engine: "chromium", root: local.join("BraveSoftware/Brave-Browser/User Data"), root_is_profile: false },
            Candidate { id: "opera", name: "Opera", engine: "chromium", root: roaming.join("Opera Software/Opera Stable"), root_is_profile: true },
            Candidate { id: "vivaldi", name: "Vivaldi", engine: "chromium", root: local.join("Vivaldi/User Data"), root_is_profile: false },
            Candidate { id: "firefox", name: "Mozilla Firefox", engine: "gecko", root: roaming.join("Mozilla/Firefox/Profiles"), root_is_profile: false },
        ]);
    }

    #[cfg(target_os = "macos")]
    {
        let support = home.join("Library/Application Support");
        out.extend([
            Candidate { id: "chrome", name: "Google Chrome", engine: "chromium", root: support.join("Google/Chrome"), root_is_profile: false },
            Candidate { id: "edge", name: "Microsoft Edge", engine: "chromium", root: support.join("Microsoft Edge"), root_is_profile: false },
            Candidate { id: "brave", name: "Brave", engine: "chromium", root: support.join("BraveSoftware/Brave-Browser"), root_is_profile: false },
            Candidate { id: "opera", name: "Opera", engine: "chromium", root: support.join("com.operasoftware.Opera"), root_is_profile: true },
            Candidate { id: "vivaldi", name: "Vivaldi", engine: "chromium", root: support.join("Vivaldi"), root_is_profile: false },
            Candidate { id: "firefox", name: "Mozilla Firefox", engine: "gecko", root: support.join("Firefox/Profiles"), root_is_profile: false },
        ]);
    }

    #[cfg(target_os = "linux")]
    {
        let config = config_home();
        out.extend([
            Candidate { id: "chrome", name: "Google Chrome", engine: "chromium", root: config.join("google-chrome"), root_is_profile: false },
            Candidate { id: "chromium", name: "Chromium", engine: "chromium", root: config.join("chromium"), root_is_profile: false },
            Candidate { id: "edge", name: "Microsoft Edge", engine: "chromium", root: config.join("microsoft-edge"), root_is_profile: false },
            Candidate { id: "brave", name: "Brave", engine: "chromium", root: config.join("BraveSoftware/Brave-Browser"), root_is_profile: false },
            Candidate { id: "opera", name: "Opera", engine: "chromium", root: config.join("opera"), root_is_profile: true },
            Candidate { id: "vivaldi", name: "Vivaldi", engine: "chromium", root: config.join("vivaldi"), root_is_profile: false },
            Candidate { id: "firefox", name: "Mozilla Firefox", engine: "gecko", root: home.join(".mozilla/firefox"), root_is_profile: false },
            // Firefox Snap and Flatpak keep profiles outside ~/.mozilla on some systems.
            Candidate { id: "firefox-snap", name: "Mozilla Firefox (Snap)", engine: "gecko", root: home.join("snap/firefox/common/.mozilla/firefox"), root_is_profile: false },
            Candidate { id: "firefox-flatpak", name: "Mozilla Firefox (Flatpak)", engine: "gecko", root: home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"), root_is_profile: false },
            Candidate { id: "chrome-flatpak", name: "Google Chrome (Flatpak)", engine: "chromium", root: home.join(".var/app/com.google.Chrome/config/google-chrome"), root_is_profile: false },
            Candidate { id: "chromium-flatpak", name: "Chromium (Flatpak)", engine: "chromium", root: home.join(".var/app/org.chromium.Chromium/config/chromium"), root_is_profile: false },
            Candidate { id: "brave-flatpak", name: "Brave (Flatpak)", engine: "chromium", root: home.join(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser"), root_is_profile: false },
        ]);
    }

    out
}

fn child_directories(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let ty = entry.file_type().ok()?;
            if ty.is_dir() { Some(entry.path()) } else { None }
        })
        .collect()
}

fn browser_profiles(candidate: &Candidate) -> Vec<PathBuf> {
    if candidate.root_is_profile {
        return vec![candidate.root.clone()];
    }

    let children = child_directories(&candidate.root);
    let profiles: Vec<PathBuf> = if candidate.engine == "gecko" {
        children
    } else {
        children
            .into_iter()
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(is_profile_name)
                    .unwrap_or(false)
            })
            .collect()
    };

    if profiles.is_empty() { vec![candidate.root.clone()] } else { profiles }
}

pub fn detect_browsers() -> Vec<Browser> {
    let mut found = Vec::new();
    for candidate in candidates() {
        // Only follow known, existing directories. A candidate symlink is not
        // accepted as a browser root, avoiding cleanup escaping the user profile.
        let Ok(metadata) = fs::symlink_metadata(&candidate.root) else { continue };
        if !metadata.file_type().is_dir() {
            continue;
        }

        let profiles = browser_profiles(&candidate);
        let summary = BrowserSummary {
            id: candidate.id.to_string(),
            name: candidate.name.to_string(),
            engine: candidate.engine.to_string(),
            profile_count: profiles.len(),
        };
        found.push(Browser { summary, profiles });
    }
    found
}

fn process_names(browser_id: &str) -> &'static [&'static str] {
    match browser_id.trim_end_matches("-flatpak").trim_end_matches("-snap") {
        "chrome" => &["chrome", "Google Chrome", "chrome.exe"],
        "edge" => &["msedge", "Microsoft Edge", "msedge.exe"],
        "brave" => &["brave", "brave-browser", "Brave Browser", "brave.exe"],
        "opera" => &["opera", "Opera", "opera.exe"],
        "vivaldi" => &["vivaldi", "vivaldi-bin", "Vivaldi", "vivaldi.exe"],
        "firefox" => &["firefox", "firefox-bin", "Firefox", "firefox.exe"],
        "chromium" => &["chromium", "chromium-browser", "Chromium", "chrome.exe"],
        _ => &[],
    }
}

/// Detect active browser processes before attempting cleanup. On Unix, unlinking
/// an open file is allowed by the OS, so merely relying on filesystem errors is
/// not sufficient to protect a live browser profile.
pub fn is_browser_running(browser_id: &str) -> bool {
    let names = process_names(browser_id);
    if names.is_empty() {
        return false;
    }

    #[cfg(target_os = "windows")]
    {
        for name in names {
            let filter = format!("IMAGENAME eq {name}");
            let Ok(output) = std::process::Command::new("tasklist")
                .args(["/FI", filter.as_str(), "/NH"])
                .output()
            else {
                continue;
            };
            let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
            if output.status.success() && text.contains(&name.to_ascii_lowercase()) {
                return true;
            }
        }
        false
    }

    #[cfg(not(target_os = "windows"))]
    {
        for name in names {
            if let Ok(status) = std::process::Command::new("pgrep").args(["-x", name]).status() {
                if status.success() {
                    return true;
                }
            }
        }
        // Fallback for systems without pgrep and macOS process names that differ
        // from the executable basename.
        let Ok(output) = std::process::Command::new("ps").args(["-A", "-o", "comm="]).output() else {
            return false;
        };
        let processes = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
        names.iter().any(|name| {
            let expected = name.to_ascii_lowercase();
            processes.lines().any(|line| {
                let process = line.trim().rsplit('/').next().unwrap_or(line.trim());
                process == expected
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::process_names;

    #[test]
    fn flatpak_and_snap_ids_share_base_process_names() {
        assert!(process_names("firefox-flatpak").contains(&"firefox"));
        assert!(process_names("chrome-flatpak").contains(&"chrome"));
    }
}
