'use strict';
/**
 * Local activity-trace cleanup.
 * This covers OS-level "what did the user recently do" artifacts that
 * live outside the browser: the Explorer/Finder recent-files list, the
 * Windows Run-dialog MRU, shell history files, and the clipboard.
 *
 * Note: this does NOT scan for or remove third-party keylogger software.
 * "Keylogs" in the original brief is treated here as locally cached
 * typed-input traces (shell history, Run MRU, recent-docs lists) — real,
 * concrete artifacts we can name and clear. Detecting actual monitoring
 * software is a different problem (anti-malware scanning) and isn't
 * something this tool claims to do.
 */

const fs = require('fs');
const os = require('os');
const path = require('path');
const { exec } = require('child_process');
const util = require('util');
const execAsync = util.promisify(exec);

const home = os.homedir();

async function clearWindowsTraces(cutoffMs, log, tally) {
  // Explorer "Recent" shortcuts
  const recent = path.join(process.env.APPDATA || path.join(home, 'AppData', 'Roaming'), 'Microsoft', 'Windows', 'Recent');
  if (fs.existsSync(recent)) {
    log('Clearing Explorer recent-files list');
    for (const f of fs.readdirSync(recent)) {
      const full = path.join(recent, f);
      try {
        const stat = fs.statSync(full);
        if (cutoffMs != null && stat.mtimeMs < cutoffMs) continue;
        if (stat.isFile()) { fs.unlinkSync(full); tally.files += 1; tally.bytes += stat.size; }
      } catch { tally.skipped += 1; }
    }
  }

  // Run dialog MRU (registry) — cleared via reg.exe, no admin required (current user hive)
  const regCmd = 'reg delete "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RunMRU" /va /f';
  try {
    log(`$ ${regCmd}`);
    await execAsync(regCmd);
  } catch {
    tally.skipped += 1; // key may not exist / already empty
  }

  // PowerShell command history file
  const psHistory = path.join(process.env.APPDATA || '', 'Microsoft', 'Windows', 'PowerShell', 'PSReadLine', 'ConsoleHost_history.txt');
  if (fs.existsSync(psHistory)) {
    try {
      log('Clearing PowerShell command history');
      const stat = fs.statSync(psHistory);
      fs.unlinkSync(psHistory);
      tally.files += 1; tally.bytes += stat.size;
    } catch { tally.skipped += 1; }
  }
}

async function clearMacTraces(cutoffMs, log, tally) {
  const recentItemsPlist = path.join(home, 'Library', 'Application Support', 'com.apple.sharedfilelist');
  if (fs.existsSync(recentItemsPlist)) {
    log('Clearing Finder recent-items list');
    for (const f of fs.readdirSync(recentItemsPlist)) {
      const full = path.join(recentItemsPlist, f);
      try {
        const stat = fs.statSync(full);
        if (cutoffMs != null && stat.mtimeMs < cutoffMs) continue;
        fs.unlinkSync(full); tally.files += 1; tally.bytes += stat.size;
      } catch { tally.skipped += 1; }
    }
  }
  await clearShellHistory(log, tally);
}

async function clearLinuxTraces(cutoffMs, log, tally) {
  const recentlyUsed = path.join(home, '.local', 'share', 'recently-used.xbel');
  if (fs.existsSync(recentlyUsed)) {
    try {
      log('Clearing GTK recently-used files list');
      const stat = fs.statSync(recentlyUsed);
      fs.unlinkSync(recentlyUsed);
      tally.files += 1; tally.bytes += stat.size;
    } catch { tally.skipped += 1; }
  }
  await clearShellHistory(log, tally);
}

async function clearShellHistory(log, tally) {
  const candidates = ['.bash_history', '.zsh_history', '.python_history'];
  for (const c of candidates) {
    const full = path.join(home, c);
    if (fs.existsSync(full)) {
      try {
        log(`Clearing ${c}`);
        const stat = fs.statSync(full);
        fs.unlinkSync(full);
        tally.files += 1; tally.bytes += stat.size;
      } catch { tally.skipped += 1; }
    }
  }
}

/**
 * @param {number|null} cutoffMs
 * @param {(msg:string)=>void} log
 * @param {import('electron').Clipboard} clipboard  Electron's clipboard module, passed in from main
 */
async function clearActivityTraces(cutoffMs, log, clipboard) {
  const tally = { files: 0, bytes: 0, skipped: 0 };

  if (process.platform === 'win32') await clearWindowsTraces(cutoffMs, log, tally);
  else if (process.platform === 'darwin') await clearMacTraces(cutoffMs, log, tally);
  else await clearLinuxTraces(cutoffMs, log, tally);

  if (clipboard) {
    log('Clearing system clipboard');
    clipboard.clear();
  }

  return tally;
}

module.exports = { clearActivityTraces };
