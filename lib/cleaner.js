'use strict';
/**
 * Browser data cleaner.
 *
 * Two deletion strategies are used, because the two kinds of data are
 * stored differently on disk:
 *
 *  - CACHE-LIKE data (Cache/, Code Cache/, GPUCache/, Media Cache, temp
 *    thumbnails, etc.) is stored as loose files. We can genuinely honor
 *    a "clear everything older than X" period by checking each file's
 *    mtime before deleting it.
 *
 *  - COOKIES / HISTORY / FORM DATA are stored inside a single SQLite
 *    database file per profile (Cookies, History, Web Data). Safely
 *    deleting rows *within* a period requires parsing that database
 *    (and the browser must be closed to avoid a locked file). This
 *    build clears those files in full rather than partially, and the
 *    UI is explicit about that — we don't want to claim period-based
 *    cookie clearing we aren't actually doing.
 *
 * The browser must be fully closed before running, otherwise locked
 * files are skipped (and reported, not silently ignored).
 */

const fs = require('fs');
const path = require('path');

const CHROMIUM_CACHE_DIRS = ['Cache', 'Code Cache', 'GPUCache', 'DawnCache', 'Media Cache', 'Service Worker/CacheStorage'];
const CHROMIUM_FULL_CLEAR_FILES = ['Cookies', 'Cookies-journal', 'History', 'History-journal'];

const GECKO_CACHE_DIRS = ['cache2', 'startupCache', 'shader-cache'];
const GECKO_FULL_CLEAR_FILES = ['cookies.sqlite', 'cookies.sqlite-wal', 'places.sqlite-wal'];

function walk(dir) {
  let out = [];
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const e of entries) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(walk(full));
    else out.push(full);
  }
  return out;
}

function deleteFileSafe(filePath, cutoffMs, tally) {
  try {
    const stat = fs.statSync(filePath);
    if (cutoffMs != null && stat.mtimeMs < cutoffMs) return; // outside requested period, keep it
    if (cutoffMs == null || stat.mtimeMs >= cutoffMs) {
      fs.unlinkSync(filePath);
      tally.files += 1;
      tally.bytes += stat.size;
    }
  } catch (err) {
    if (err.code === 'EBUSY' || err.code === 'EPERM' || err.code === 'ENOENT') {
      tally.skipped += 1;
    } else {
      tally.skipped += 1;
    }
  }
}

/**
 * @param {object} browser  one entry from detectBrowsers()
 * @param {number|null} cutoffMs  epoch ms; only cache files modified at/after
 *                                this time are removed. null = all time.
 * @param {(msg:string)=>void} log  called with human-readable progress lines
 */
function cleanBrowser(browser, cutoffMs, log) {
  const tally = { files: 0, bytes: 0, skipped: 0 };
  const cacheDirs = browser.engine === 'gecko' ? GECKO_CACHE_DIRS : CHROMIUM_CACHE_DIRS;
  const fullClearFiles = browser.engine === 'gecko' ? GECKO_FULL_CLEAR_FILES : CHROMIUM_FULL_CLEAR_FILES;

  for (const profileDir of browser.profiles) {
    for (const cd of cacheDirs) {
      const target = path.join(profileDir, cd);
      if (!fs.existsSync(target)) continue;
      const files = walk(target);
      log(`${browser.name}: scanning ${cd} (${files.length} files)`);
      for (const f of files) deleteFileSafe(f, cutoffMs, tally);
    }
    for (const fname of fullClearFiles) {
      const target = path.join(profileDir, fname);
      if (fs.existsSync(target)) {
        log(`${browser.name}: clearing ${fname}`);
        deleteFileSafe(target, null, tally); // cookies/history: full clear, not period-filtered
      }
    }
  }

  return tally;
}

module.exports = { cleanBrowser };
