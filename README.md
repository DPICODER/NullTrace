# NULLTRACE

A desktop app that clears the local traces a browsing session (VPN or not)
leaves on a Windows/macOS/Linux machine: browser cookies & cache, the OS DNS
resolver cache, system temp files, and local activity-trace artifacts
(recent-files lists, Run/shell history, clipboard).

Built with Electron. Sharp-edged, terminal-style UI with a sequential
step-by-step wipe flow, light mode by default, dark mode toggle.

## Run it

```bash
npm install
npm start
```

## Build an installer

```bash
npm run dist
```
Outputs to `dist/` via `electron-builder` (NSIS on Windows, dmg on macOS, AppImage on Linux).

## Before you run a wipe

**Close all browser windows first.** Chrome/Edge/Firefox lock their Cookies,
History, and cache files while running — locked files are skipped and
counted, never force-closed or force-deleted.

Some steps don't need elevation (per-user AppData, `ipconfig /flushdns` on
modern Windows). A few edge cases might (enterprise-locked DNS policies,
some Program Files-adjacent temp paths) — if a step fails, the real error
message from the OS is shown in that step's log, not a generic failure.

## What each step actually does

| Step | Real behavior |
|---|---|
| 01 Scan Browsers | Checks known install paths for Chrome, Edge, Brave, Vivaldi, Opera, Firefox. Only lists what's actually installed. |
| 02 Clear Cookies + Cache | Deletes `Cache/`, `Code Cache/`, `GPUCache/`, service worker storage, etc. **within the selected purge window** (checked by file mtime). Cookies and History are single SQLite files per profile — these are cleared **in full**, not filtered by period, since partial in-place editing of a locked SQLite DB isn't something this build does. |
| 03 Flush DNS Resolver | Runs the real platform command (`ipconfig /flushdns`, `dscacheutil -flushcache`, or `resolvectl flush-caches`) and reports its actual output. |
| 04 Wipe System Temp | Deletes files (not folders) inside the OS temp/cache directories older-than/within the purge window. |
| 05 Erase Activity Traces | Clears the Explorer "Recent" list and Run-dialog MRU (Windows), Finder recent-items (macOS), the GTK recently-used list (Linux), shell history files, and the system clipboard. |

### A note on "keylogs"

This tool does not scan for or remove keylogger software — that's a
malware-detection problem, out of scope for a file cleaner, and not
something this app claims to do. What it does clear are the concrete local
artifacts of typed activity that live on disk in plain sight: shell command
history, the Windows Run-dialog MRU, and recent-files lists. Step 05's
description says exactly that.

## Project layout

```
main.js              Electron main process, IPC handlers
preload.js            contextBridge — the only surface exposed to the renderer
lib/browsers.js        Browser detection (Chromium + Gecko profile paths)
lib/cleaner.js          Cache/cookie/history deletion, period-aware where possible
lib/dns.js              Platform DNS flush
lib/system.js           OS temp directory cleanup
lib/traces.js           Recent-files / MRU / shell-history / clipboard cleanup
renderer/               UI (HTML/CSS/JS, no framework, no network calls)
```

No telemetry, no network requests — everything here runs against the local
filesystem and OS commands only.
