'use strict';
/**
 * System temp / cache cleanup.
 * Deletes files (not directories themselves) inside the OS temp locations
 * whose mtime falls at/after the requested cutoff. Directories are left in
 * place — only their contents are removed — since many apps assume the
 * folder exists and will misbehave if it's gone.
 */

const fs = require('fs');
const os = require('os');
const path = require('path');

function tempDirs() {
  const dirs = [os.tmpdir()];
  if (process.platform === 'win32') {
    if (process.env.WINDIR) dirs.push(path.join(process.env.WINDIR, 'Temp'));
  } else if (process.platform === 'darwin') {
    dirs.push(path.join(os.homedir(), 'Library', 'Caches'));
  } else {
    dirs.push(path.join(os.homedir(), '.cache'));
  }
  return [...new Set(dirs)].filter((d) => fs.existsSync(d));
}

function walkFiles(dir) {
  let out = [];
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const e of entries) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(walkFiles(full));
    else out.push(full);
  }
  return out;
}

/**
 * @param {number|null} cutoffMs epoch ms; null clears everything regardless of age
 * @param {(msg:string)=>void} log
 */
function cleanSystemTemp(cutoffMs, log) {
  const tally = { files: 0, bytes: 0, skipped: 0 };
  for (const dir of tempDirs()) {
    const files = walkFiles(dir);
    log(`Scanning ${dir} (${files.length} files)`);
    for (const f of files) {
      try {
        const stat = fs.statSync(f);
        if (cutoffMs != null && stat.mtimeMs < cutoffMs) continue;
        fs.unlinkSync(f);
        tally.files += 1;
        tally.bytes += stat.size;
      } catch {
        tally.skipped += 1; // in-use / permission denied — expected for some system files
      }
    }
  }
  return tally;
}

module.exports = { cleanSystemTemp };
