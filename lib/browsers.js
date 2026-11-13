'use strict';
/**
 * Browser detection.
 * Returns a list of browsers that are actually installed on this machine,
 * along with the on-disk paths that hold cookies / cache / history for
 * each detected browser profile.
 *
 * We detect by checking for the known user-data directory of each browser
 * rather than by querying the registry / package manager — this is more
 * reliable across browser channels (stable/beta/dev) and portable installs.
 */

const fs = require('fs');
const os = require('os');
const path = require('path');

const platform = process.platform; // 'win32' | 'darwin' | 'linux'
const home = os.homedir();

function winAppData(kind) {
  // kind: 'local' -> %LOCALAPPDATA%, 'roaming' -> %APPDATA%
  if (kind === 'roaming') return process.env.APPDATA || path.join(home, 'AppData', 'Roaming');
  return process.env.LOCALAPPDATA || path.join(home, 'AppData', 'Local');
}

/**
 * Each entry describes where a Chromium-based browser keeps its profile.
 * `root` is the directory that contains one or more profile folders
 * (Default, Profile 1, Profile 2, ...). We walk all of them.
 */
function chromiumCandidates() {
  const list = [];
  if (platform === 'win32') {
    list.push({ id: 'chrome', name: 'Google Chrome', root: path.join(winAppData('local'), 'Google', 'Chrome', 'User Data') });
    list.push({ id: 'edge', name: 'Microsoft Edge', root: path.join(winAppData('local'), 'Microsoft', 'Edge', 'User Data') });
    list.push({ id: 'brave', name: 'Brave', root: path.join(winAppData('local'), 'BraveSoftware', 'Brave-Browser', 'User Data') });
    list.push({ id: 'opera', name: 'Opera', root: path.join(winAppData('roaming'), 'Opera Software', 'Opera Stable') });
    list.push({ id: 'vivaldi', name: 'Vivaldi', root: path.join(winAppData('local'), 'Vivaldi', 'User Data') });
  } else if (platform === 'darwin') {
    const appSupport = path.join(home, 'Library', 'Application Support');
    list.push({ id: 'chrome', name: 'Google Chrome', root: path.join(appSupport, 'Google', 'Chrome') });
    list.push({ id: 'edge', name: 'Microsoft Edge', root: path.join(appSupport, 'Microsoft Edge') });
    list.push({ id: 'brave', name: 'Brave', root: path.join(appSupport, 'BraveSoftware', 'Brave-Browser') });
    list.push({ id: 'opera', name: 'Opera', root: path.join(appSupport, 'com.operasoftware.Opera') });
    list.push({ id: 'vivaldi', name: 'Vivaldi', root: path.join(appSupport, 'Vivaldi') });
  } else {
    // linux
    list.push({ id: 'chrome', name: 'Google Chrome', root: path.join(home, '.config', 'google-chrome') });
    list.push({ id: 'chromium', name: 'Chromium', root: path.join(home, '.config', 'chromium') });
    list.push({ id: 'edge', name: 'Microsoft Edge', root: path.join(home, '.config', 'microsoft-edge') });
    list.push({ id: 'brave', name: 'Brave', root: path.join(home, '.config', 'BraveSoftware', 'Brave-Browser') });
    list.push({ id: 'opera', name: 'Opera', root: path.join(home, '.config', 'opera') });
    list.push({ id: 'vivaldi', name: 'Vivaldi', root: path.join(home, '.config', 'vivaldi') });
  }
  return list;
}

function firefoxCandidates() {
  if (platform === 'win32') {
    return [{ id: 'firefox', name: 'Mozilla Firefox', root: path.join(winAppData('roaming'), 'Mozilla', 'Firefox', 'Profiles') }];
  } else if (platform === 'darwin') {
    return [{ id: 'firefox', name: 'Mozilla Firefox', root: path.join(home, 'Library', 'Application Support', 'Firefox', 'Profiles') }];
  }
  return [{ id: 'firefox', name: 'Mozilla Firefox', root: path.join(home, '.mozilla', 'firefox') }];
}

function safeListDirs(root) {
  try {
    return fs.readdirSync(root, { withFileTypes: true })
      .filter((d) => d.isDirectory())
      .map((d) => path.join(root, d.name));
  } catch {
    return [];
  }
}

/**
 * Scan the machine and return only browsers that are actually installed
 * (i.e. their user-data root exists), each with a list of profile folders.
 */
function detectBrowsers() {
  const found = [];

  for (const c of chromiumCandidates()) {
    if (fs.existsSync(c.root)) {
      const profiles = safeListDirs(c.root).filter((p) => {
        const base = path.basename(p);
        return base === 'Default' || /^Profile \d+$/.test(base);
      });
      found.push({ id: c.id, name: c.name, engine: 'chromium', root: c.root, profiles: profiles.length ? profiles : [c.root] });
    }
  }

  for (const c of firefoxCandidates()) {
    if (fs.existsSync(c.root)) {
      const profiles = safeListDirs(c.root);
      found.push({ id: c.id, name: c.name, engine: 'gecko', root: c.root, profiles: profiles.length ? profiles : [c.root] });
    }
  }

  return found;
}

module.exports = { detectBrowsers };
