'use strict';

const { app, BrowserWindow, ipcMain, clipboard } = require('electron');
const path = require('path');

const { detectBrowsers } = require('./lib/browsers');
const { cleanBrowser } = require('./lib/cleaner');
const { flushDns } = require('./lib/dns');
const { cleanSystemTemp } = require('./lib/system');
const { clearActivityTraces } = require('./lib/traces');

let win;

function createWindow() {
  win = new BrowserWindow({
    width: 1180,
    height: 780,
    minWidth: 860,
    minHeight: 620,
    backgroundColor: '#F1F2F4',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  win.setMenuBarVisibility(false);
  win.loadFile(path.join(__dirname, 'renderer', 'index.html'));
}

app.whenReady().then(createWindow);

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});

app.on('activate', () => {
  if (BrowserWindow.getAllWindows().length === 0) createWindow();
});

// ---- helpers -----------------------------------------------------------

function cutoffFromPeriod(periodKey) {
  const now = Date.now();
  const HOUR = 60 * 60 * 1000;
  switch (periodKey) {
    case '1h': return now - 1 * HOUR;
    case '24h': return now - 24 * HOUR;
    case '7d': return now - 7 * 24 * HOUR;
    case '30d': return now - 30 * 24 * HOUR;
    case 'all':
    default:
      return null;
  }
}

function sendLog(event, channel, message) {
  event.sender.send(`${channel}:log`, message);
}

// ---- IPC handlers -------------------------------------------------------

ipcMain.handle('scan-browsers', async () => {
  return detectBrowsers().map((b) => ({ id: b.id, name: b.name, engine: b.engine, profileCount: b.profiles.length }));
});

ipcMain.handle('clean-browsers', async (event, { periodKey }) => {
  const cutoffMs = cutoffFromPeriod(periodKey);
  const browsers = detectBrowsers();
  const totals = { files: 0, bytes: 0, skipped: 0, browsers: [] };
  for (const b of browsers) {
    sendLog(event, 'clean-browsers', `Starting cleanup: ${b.name}`);
    const t = cleanBrowser(b, cutoffMs, (msg) => sendLog(event, 'clean-browsers', msg));
    totals.files += t.files;
    totals.bytes += t.bytes;
    totals.skipped += t.skipped;
    totals.browsers.push({ name: b.name, ...t });
    sendLog(event, 'clean-browsers', `${b.name}: ${t.files} files removed, ${t.skipped} skipped (in use)`);
  }
  return totals;
});

ipcMain.handle('flush-dns', async (event) => {
  sendLog(event, 'flush-dns', `Running platform DNS flush (${process.platform})`);
  const result = await flushDns((msg) => sendLog(event, 'flush-dns', msg));
  sendLog(event, 'flush-dns', result.output);
  return result;
});

ipcMain.handle('clean-system-temp', async (event, { periodKey }) => {
  const cutoffMs = cutoffFromPeriod(periodKey);
  const t = cleanSystemTemp(cutoffMs, (msg) => sendLog(event, 'clean-system-temp', msg));
  sendLog(event, 'clean-system-temp', `Removed ${t.files} files, skipped ${t.skipped} (in use)`);
  return t;
});

ipcMain.handle('clean-activity-traces', async (event, { periodKey }) => {
  const cutoffMs = cutoffFromPeriod(periodKey);
  const t = await clearActivityTraces(cutoffMs, (msg) => sendLog(event, 'clean-activity-traces', msg), clipboard);
  sendLog(event, 'clean-activity-traces', `Removed ${t.files} files, skipped ${t.skipped}`);
  return t;
});
