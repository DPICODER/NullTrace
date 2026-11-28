# NullTrace Native
Local desktop privacy cleaner for Windows, Linux and macOS. The interface is written in Rust with egui and eframe's OpenGL renderer. The release build uses thin LTO, size optimization and stripped symbols.

## Run
Install stable Rust. On Windows use the MSVC toolchain and Visual Studio C++ Build Tools. Linux build packages are listed in .github/workflows/native.yml. From this directory run:

    cargo run --release

## Select, preview, clean
Choose individual categories and browser profiles. Hover a category to inspect its target paths. Choose a file age and preview. Review the item counts and estimated file bytes before confirming. The size estimate excludes database changes. A report lists completed and skipped items for each category. Locked or inaccessible items can remain. Run under your usual desktop account.

Windows shows the current user temp directory, eligible TEMP and TMP values, LocalAppData/Temp and SystemRoot/Temp as separate choices when their paths differ. TEMP and %TEMP% refer to the same variable. Environment paths must be absolute and end in Temp or Tmp. Unconventional custom temp directory names are ignored. Files younger than seven days are excluded by default. Choose Any age to include them.

Browser scans detect known Chromium and Firefox profiles. Cookie cleanup clears the cookie table in a transaction. Chromium history clears visits and URLs, and preserves the separate bookmarks file. Download records and auxiliary browser metadata can remain. Firefox history is excluded to preserve its shared bookmarks database. Close browsers before confirming. File-age filters affect individual files, including file-based recent lists and shell histories. Database actions use the full table. These actions are permanent. Local clearing does not erase remote logs, backups or disk remnants.

## Build artifacts
The native project and its committed Cargo.lock are at the repository root. GitHub Actions runs the locked test and release build on Windows x64, Ubuntu x64 and macOS. Pull requests targeting main and pushes to rust-rewrite run the same build. Download portable executables from a successful workflow run. A version tag matching the root Cargo.toml builds all three platforms and prepares a draft GitHub Release with SHA-256 checksums. Windows and macOS builds are unsigned. Linux requires compatible graphics system libraries.

## Verify
Run cargo test and cargo build --release. Before cleaning real data, try an isolated desktop account with disposable profiles and temporary files.

The native home dashboard uses tinted, translucent panels. The top meters refresh every two seconds and show system-wide CPU utilization, used/total physical RAM and occupied/total capacity of the volume containing the home directory. CPU needs two samples before the first reading. An unavailable metric displays a dash. After cleanup, Home opens automatically with selections cleared. Expand Last run to inspect completed and skipped items.
