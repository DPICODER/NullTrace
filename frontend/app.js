'use strict';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const root = document.documentElement;
const themeSwitch = document.getElementById('themeSwitch');
const themeLabel = document.getElementById('themeLabel');
const statusEl = document.getElementById('status');
const statusLabel = document.getElementById('statusLabel');
const consoleEl = document.getElementById('console');
const consoleBody = document.getElementById('consoleBody');
const runBtn = document.getElementById('runBtn');
const periodSelect = document.getElementById('period');
const browserList = document.getElementById('browserList');
const browserCount = document.getElementById('browserCount');
const totals = { files: 0, bytes: 0, skipped: 0 };

const STEP_LABELS = { scan: 'SCAN', browsers: 'BROWSER', dns: 'DNS', temp: 'TEMP', traces: 'TRACES', run: 'RUN', ui: 'UI' };
const stepEls = Object.fromEntries(
  ['scan', 'browsers', 'dns', 'temp', 'traces'].map(key => [key, document.querySelector(`[data-step="${key}"]`)])
);

function setTheme(theme) {
  root.dataset.theme = theme;
  themeLabel.textContent = theme.toUpperCase();
  themeSwitch.setAttribute('aria-label', `Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`);
}
setTheme('dark');
themeSwitch.addEventListener('click', () => setTheme(root.dataset.theme === 'dark' ? 'light' : 'dark'));

function timestamp() {
  const now = new Date();
  return [now.getHours(), now.getMinutes(), now.getSeconds()].map(value => String(value).padStart(2, '0')).join(':');
}

function formatBytes(value) {
  if (value < 1024) return `${value} B`;
  if (value < 1024 ** 2) return `${(value / 1024).toFixed(1)} KB`;
  if (value < 1024 ** 3) return `${(value / 1024 ** 2).toFixed(1)} MB`;
  return `${(value / 1024 ** 3).toFixed(2)} GB`;
}

function renderTotals() {
  document.getElementById('sumFiles').textContent = totals.files.toLocaleString();
  document.getElementById('sumBytes').textContent = formatBytes(totals.bytes);
  document.getElementById('sumSkipped').textContent = totals.skipped.toLocaleString();
}

function addTotals(report) {
  totals.files += Number(report?.files || 0);
  totals.bytes += Number(report?.bytes || 0);
  totals.skipped += Number(report?.skipped || 0);
  renderTotals();
}

function clearTotals() {
  totals.files = 0;
  totals.bytes = 0;
  totals.skipped = 0;
  renderTotals();
}

function setStatus(state, label) {
  statusEl.dataset.active = String(state === 'running');
  statusEl.dataset.failed = String(state === 'failed');
  statusLabel.textContent = label;
}

function consoleLog(step, message, isError = false) {
  consoleBody.querySelector('.empty')?.remove();
  const line = document.createElement('div');
  line.className = `line${isError ? ' line--error' : ''}`;
  for (const [className, value] of [
    ['line__time', timestamp()],
    ['line__step', STEP_LABELS[step] || String(step).toUpperCase()],
    ['line__text', message]
  ]) {
    const span = document.createElement('span');
    span.className = className;
    span.textContent = value;
    line.append(span);
  }
  consoleBody.append(line);
  consoleBody.scrollTop = consoleBody.scrollHeight;
}

function logLine(stepEl, message) {
  const step = stepEl.dataset.step;
  const isError = /^error/i.test(message);
  const log = stepEl.querySelector('[data-log]');
  log.classList.add('open');
  const line = document.createElement('div');
  line.textContent = `› ${message}`;
  log.append(line);
  log.scrollTop = log.scrollHeight;
  while (log.children.length > 30) log.firstElementChild.remove();
  consoleLog(step, message, isError);
}

function setStepState(stepEl, state, label) {
  stepEl.dataset.state = state;
  stepEl.querySelector('[data-state-label]').textContent = label || state.toUpperCase();
}

function setProgress(stepEl, fraction) {
  const progress = stepEl.querySelector('[data-progress]');
  progress.style.width = `${Math.max(0, Math.min(1, fraction)) * 100}%`;
}

function resetSteps() {
  Object.values(stepEls).forEach(stepEl => {
    setStepState(stepEl, 'idle', 'WAITING');
    setProgress(stepEl, 0);
    const log = stepEl.querySelector('[data-log]');
    log.replaceChildren();
    log.classList.remove('open');
  });
}

function browserInitials(name) {
  const normalized = name.replace(/^Mozilla\s+/i, '').replace(/^Google\s+/i, '');
  return normalized.split(/\s+/).slice(0, 2).map(part => part[0]).join('').toUpperCase();
}

function renderBrowsers(browsers) {
  browserCount.textContent = String(browsers.length);
  browserList.replaceChildren();
  if (!browsers.length) {
    const empty = document.createElement('div');
    empty.className = 'inventory-empty';
    const icon = document.createElement('span');
    icon.className = 'inventory-empty__icon';
    icon.textContent = '◎';
    const title = document.createElement('strong');
    title.textContent = 'No supported browsers found';
    const hint = document.createElement('span');
    hint.textContent = 'No matching local browser profile directories were detected.';
    empty.append(icon, title, hint);
    browserList.append(empty);
    return;
  }

  browsers.forEach(browser => {
    const row = document.createElement('div');
    row.className = 'browser-item';
    const mark = document.createElement('span');
    mark.className = 'browser-item__mark';
    mark.textContent = browserInitials(browser.name);
    const details = document.createElement('div');
    details.className = 'browser-item__name';
    const name = document.createElement('div');
    name.textContent = browser.name;
    const engine = document.createElement('div');
    engine.className = 'browser-item__engine';
    engine.textContent = browser.engine || 'browser';
    details.append(name, engine);
    const profiles = document.createElement('span');
    profiles.className = 'browser-item__profiles';
    const count = Number(browser.profileCount || 0);
    profiles.textContent = `${count} ${count === 1 ? 'profile' : 'profiles'}`;
    row.append(mark, details, profiles);
    browserList.append(row);
  });
}

async function withLogs(stepKey, command, args = {}) {
  // Register the listener before invoking the command so the first log line is not lost.
  const unlisten = await listen('cleanup-log', event => {
    if (event.payload?.step === stepKey) logLine(stepEls[stepKey], event.payload.message);
  });
  try {
    return await invoke(command, args);
  } finally {
    unlisten();
  }
}

async function runStep(stepKey, task) {
  const element = stepEls[stepKey];
  setStepState(element, 'active', 'RUNNING');
  setProgress(element, 0.12);
  try {
    const result = await task();
    setProgress(element, 1);
    setStepState(element, 'done', 'COMPLETE');
    return result;
  } catch (error) {
    setProgress(element, 1);
    setStepState(element, 'error', 'FAILED');
    logLine(element, `Error: ${error?.message || error}`);
    throw error;
  }
}

async function runAll() {
  if (runBtn.disabled) return;

  runBtn.disabled = true;
  setStatus('running', 'SCANNING');
  resetSteps();
  clearTotals();
  renderBrowsers([]);
  consoleLog('run', `Preflight scan · ${periodSelect.value.toUpperCase()}`);
  const periodKey = periodSelect.value;
  let finishState = 'ready';
  let finishLabel = 'READY';

  try {
    const browsers = await runStep('scan', async () => {
      const found = await withLogs('scan', 'scan_browsers');
      renderBrowsers(found);
      return found;
    });

    const profileTotal = browsers.reduce((sum, browser) => sum + Number(browser.profileCount || 0), 0);
    const browserSummary = browsers.length
      ? `${browsers.length} browser ${browsers.length === 1 ? 'type' : 'types'} and ${profileTotal} ${profileTotal === 1 ? 'profile' : 'profiles'} detected.`
      : 'No supported browser profiles were detected.';
    const confirmed = window.confirm(
      `Preflight scan complete.\n\n${browserSummary}\n\nContinue with cleanup? Browser database files and selected activity traces are cleared in full. This cannot be undone.`
    );

    if (!confirmed) {
      consoleLog('run', 'Scan complete. Cleanup cancelled; no files were changed.');
      finishLabel = 'SCAN COMPLETE';
      return;
    }

    setStatus('running', 'CLEANING');
    consoleLog('run', 'Cleanup confirmed. Starting the remaining operations.');

    const browserReport = await runStep('browsers', () => withLogs('browsers', 'clean_browsers', { periodKey }));
    addTotals(browserReport);

    await runStep('dns', async () => {
      const result = await withLogs('dns', 'flush_dns');
      if (!result.ok) throw new Error(result.output || 'DNS cache flush failed.');
      return result;
    });

    const tempReport = await runStep('temp', () => withLogs('temp', 'clean_system_temp', { periodKey }));
    addTotals(tempReport);

    const traceReport = await runStep('traces', () => withLogs('traces', 'clean_activity_traces', { periodKey }));
    addTotals(traceReport);
    consoleLog('run', 'Cleanup sequence completed. Review skipped items before closing.');
    finishLabel = 'COMPLETE';
  } catch (error) {
    finishState = 'failed';
    finishLabel = 'INTERRUPTED';
    consoleLog('run', `Run stopped: ${error?.message || error}`, true);
  } finally {
    setStatus(finishState, finishLabel);
    runBtn.disabled = false;
  }
}

runBtn.addEventListener('click', runAll);
document.getElementById('logsToggle').addEventListener('click', event => {
  const open = consoleEl.dataset.open !== 'true';
  consoleEl.dataset.open = String(open);
  event.currentTarget.setAttribute('aria-expanded', String(open));
});
document.getElementById('consoleClose').addEventListener('click', () => {
  consoleEl.dataset.open = 'false';
  document.getElementById('logsToggle').setAttribute('aria-expanded', 'false');
});
document.getElementById('consoleClear').addEventListener('click', () => {
  consoleBody.replaceChildren();
  const empty = document.createElement('div');
  empty.className = 'empty';
  empty.textContent = 'Log cleared. New activity will appear here.';
  consoleBody.append(empty);
});
document.getElementById('consoleCopy').addEventListener('click', async event => {
  const text = [...consoleBody.querySelectorAll('.line')]
    .map(line => line.textContent.replace(/\s+/g, ' ').trim())
    .join('\n');
  try {
    await navigator.clipboard.writeText(text || 'Nothing logged yet.');
    const button = event.currentTarget;
    const original = button.textContent;
    button.textContent = 'Copied';
    window.setTimeout(() => { button.textContent = original; }, 1100);
  } catch (error) {
    consoleLog('ui', `Unable to copy log: ${error?.message || error}`, true);
  }
});

renderTotals();
