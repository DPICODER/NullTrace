# NULLTRACE 2.0 — Rust Edition

NULLTRACE is a local desktop utility for clearing selected browser cache/cookie artifacts, requesting an operating-system DNS cache flush, removing files from selected temporary/cache directories, and clearing a limited set of local activity-trace files.

This is a Rust + Tauri 2 rewrite of the original Electron application. The backend is native Rust; the existing terminal-style interaction model is retained in a small HTML/CSS/JavaScript frontend. It makes no telemetry or application network requests.

> **Important:** NULLTRACE only affects artifacts stored on this machine. It cannot erase records held by a VPN provider, ISP, DNS resolver, website, employer, router, or any other remote service. It is not an anti-malware scanner and does not detect or remove keyloggers.

## Project layout

```text
NullTrace-Rust/
├── frontend/
│   ├── index.html
│   ├── app.js
│   └── style.css
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── commands.rs
        ├── browser.rs
        ├── cleaner.rs
        ├── dns.rs
        ├── system.rs
        ├── traces.rs
        ├── platform.rs
        └── models.rs
```

## Supported operations

| Step | Behavior | Period filtering |
|---|---|---|
| Scan browsers | Finds known user-data/profile directories for Chrome, Chromium, Edge, Brave, Opera, Vivaldi and Firefox. Linux also checks selected Snap/Flatpak Firefox/Chromium/Chrome/Brave locations. | Not applicable |
| Browser cleanup | Removes known cache files. Chromium `Cookies` and `History` SQLite database files are removed as whole files. Firefox `cookies.sqlite` and selected sidecar/cache files are removed. | Cache files only; database files are full-clear operations |
| Flush DNS | Uses `ipconfig /flushdns`, `dscacheutil -flushcache`, or Linux resolver tools (`resolvectl`, `systemd-resolve`, `nscd`) without invoking `sudo`. | Not applicable |
| System temp | Removes regular files under the current user's temp/cache locations. Directories are retained. On Unix, `/tmp` files are limited to the current effective user. | File modification time |
| Activity traces | Clears the supported recent-files list, shell-history files, Windows RunMRU/PowerShell history, and clipboard when a supported OS helper is installed. | Recent-file entries where supported; shell history/clipboard clear in full |

### Browser limitations worth knowing

- Close every supported browser before starting. NULLTRACE checks for known browser processes and skips that browser's profiles when it detects one running. This matters on Linux/macOS because the OS can unlink files that a process still has open.
- Chromium `Cookies` and `History` are deleted as complete SQLite files. You will be signed out of sites and the browser recreates these databases on next launch. The selected purge window does **not** filter their contents.
- Firefox `cookies.sqlite` is removed, but Firefox's `places.sqlite` is intentionally not deleted because it also stores bookmarks. The current port removes the `places.sqlite-wal` sidecar as the previous implementation did; it does **not** claim to clear all Firefox history. A future SQLite-aware history cleaner should delete history rows while preserving bookmarks.
- Locked, missing, symlinked, or inaccessible targets are not forcibly removed. A skipped count can include non-file operations such as a clipboard helper not being available.

### System cleanup boundaries

- Only files are removed; directories themselves are retained.
- Directory traversal does not follow symlinks.
- The temp cleaner does not trust an arbitrary `TMPDIR` or `TEMP` environment variable. It uses known per-user locations.
- On Linux/macOS, `/tmp` cleanup is restricted to files owned by the current effective user. The Linux `~/.cache` directory is also scanned, so selecting **ALL TIME** can remove application caches and cause applications to rebuild them.
- No administrator elevation is requested. Operations requiring privileges are expected to fail or be skipped and are reported as such.

## Build and run on Kubuntu / Ubuntu

### 1. Install native build dependencies

```bash
sudo apt update
sudo apt install build-essential curl wget file libxdo-dev libssl-dev \
  librsvg2-dev libayatana-appindicator3-dev libwebkit2gtk-4.1-dev patchelf
```

### 2. Install Rust

Install the stable Rust toolchain using the official `rustup` installer, then reopen the terminal (or source your shell profile) so `cargo` is on `PATH`.

```bash
rustc --version
cargo --version
```

### 3. Install the Tauri CLI and run

```bash
cargo install tauri-cli --version '^2' --locked
cd src-tauri
cargo tauri dev
```

The frontend is plain HTML/CSS/JavaScript; Node.js and npm are not required for this project.

### 4. Build a release bundle

```bash
cd src-tauri
cargo tauri build
```

Tauri places the platform-specific bundle under `src-tauri/target/release/bundle/`.

## Windows and macOS

The core implementation has platform-specific paths and DNS/trace commands for Windows, macOS, and Linux. Windows/macOS builds still require the corresponding Tauri platform prerequisites. They have not been compiled or runtime-tested as part of this source drop.

## Safety model

- No broad shell command is constructed from user input.
- DNS commands are invoked directly with `std::process::Command`; no shell interpolation is used.
- Browser cleanup skips detected live browser processes.
- File walkers ignore symlinks and only remove regular files in known paths.
- No file is force-closed, no privilege escalation is attempted, and no remote service is contacted.

NULLTRACE is a cleanup helper, not a guarantee of forensic erasure. SSD wear-leveling, filesystem snapshots, backups, journaling, and remote logging are outside its control.
