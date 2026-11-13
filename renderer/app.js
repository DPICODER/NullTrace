'use strict';

// ---------- theme ----------

const root = document.documentElement;
const themeSwitch = document.getElementById('themeSwitch');
const themeLabel = document.getElementById('themeLabel');

function setTheme(mode) {
  root.setAttribute('data-theme', mode);
  themeLabel.textContent = mode.toUpperCase();
}
themeSwitch.addEventListener('click', () => {
  const next = root.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
  setTheme(next);
});
setTheme('light'); // default per spec

// ---------- progress bar segments ----------

const SEGMENTS = 24;
document.querySelectorAll('[data-track]').forEach((track) => {
  for (let i = 0; i < SEGMENTS; i++) {
    const span = document.createElement('span');
    track.appendChild(span);
  }
});

function fillSegments(stepEl, fraction) {
  const spans = stepEl.querySelectorAll('[data-track] span');
  const onCount = Math.round(spans.length * fraction);
  spans.forEach((s, i) => {
    if (i < onCount && !s.classList.contains('on')) {
      setTimeout(() => s.classList.add('on'), i * 12);
    }
  });
}

const STEP_LABELS = {
  scan: 'SCAN',
  browsers: 'BROWSERS',
  dns: 'DNS',
  temp: 'TEMP',
  traces: 'TRACES',
};

function timestamp() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, '0');
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

const consoleBody = document.getElementById('consoleBody');

function consoleLog(stepKey, text, isError) {
  // drop the placeholder "log is empty" line the first time something real arrives
  const placeholder = consoleBody.querySelector('.empty');
  if (placeholder) placeholder.remove();

  const line = document.createElement('div');
  line.className = 'line' + (isError ? ' line--error' : '');
  line.innerHTML = `<span class="line__time">${timestamp()}</span><span class="line__step">${STEP_LABELS[stepKey] || stepKey}</span><span class="line__text"></span>`;
  line.querySelector('.line__text').textContent = text;
  consoleBody.appendChild(line);
  consoleBody.scrollTop = consoleBody.scrollHeight;
}

function logLine(stepEl, text) {
  const isError = /^error/i.test(text);
  const logEl = stepEl.querySelector('[data-log]');
  logEl.classList.add('open');
  const line = document.createElement('div');
  line.textContent = `› ${text}`;
  logEl.appendChild(line);
  logEl.scrollTop = logEl.scrollHeight;
  // keep log short
  while (logEl.children.length > 40) logEl.removeChild(logEl.firstChild);

  consoleLog(stepEl.dataset.step, text, isError);
}

// ---------- console drawer ----------

const consoleEl = document.getElementById('console');
const logsToggle = document.getElementById('logsToggle');
const consoleClose = document.getElementById('consoleClose');
const consoleClear = document.getElementById('consoleClear');
const consoleCopy = document.getElementById('consoleCopy');

function setConsoleOpen(open) {
  consoleEl.dataset.open = String(open);
  logsToggle.setAttribute('aria-expanded', String(open));
}
logsToggle.addEventListener('click', () => setConsoleOpen(consoleEl.dataset.open !== 'true'));
consoleClose.addEventListener('click', () => setConsoleOpen(false));
consoleClear.addEventListener('click', () => {
  consoleBody.innerHTML = '<div class="empty">› Log cleared. Waiting for the next run...</div>';
});
consoleCopy.addEventListener('click', async () => {
  const text = [...consoleBody.querySelectorAll('.line')]
    .map((l) => l.textContent.replace(/\s+/g, ' ').trim())
    .join('\n');
  try {
    await navigator.clipboard.writeText(text || 'Nothing logged yet.');
    consoleCopy.textContent = 'COPIED';
    setTimeout(() => { consoleCopy.textContent = 'COPY'; }, 1200);
  } catch {
    // clipboard permissions can be restricted in some Electron configs — fail quietly
  }
});

function setStepState(stepEl, state, label) {
  stepEl.dataset.state = state;
  stepEl.querySelector('[data-state-label]').textContent = label;
}

// ---------- global status ----------

const statusEl = document.getElementById('status');
const statusLabel = document.getElementById('statusLabel');
function setRunning(isRunning) {
  statusEl.dataset.active = String(isRunning);
  statusLabel.textContent = isRunning ? 'RUNNING' : 'IDLE';
}

// ---------- summary ----------

const sumFiles = document.getElementById('sumFiles');
const sumBytes = document.getElementById('sumBytes');
const sumSkipped = document.getElementById('sumSkipped');
const totals = { files: 0, bytes: 0, skipped: 0 };

function fmtBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

function addTotals(delta) {
  totals.files += delta.files || 0;
  totals.bytes += delta.bytes || 0;
  totals.skipped += delta.skipped || 0;
  sumFiles.textContent = totals.files.toLocaleString();
  sumBytes.textContent = fmtBytes(totals.bytes);
  sumSkipped.textContent = totals.skipped.toLocaleString();
}

// ---------- sequential run ----------

const runBtn = document.getElementById('runBtn');
const periodSelect = document.getElementById('period');
const stepEls = {
  scan: document.querySelector('[data-step="scan"]'),
  browsers: document.querySelector('[data-step="browsers"]'),
  dns: document.querySelector('[data-step="dns"]'),
  temp: document.querySelector('[data-step="temp"]'),
  traces: document.querySelector('[data-step="traces"]'),
};

async function runStep(stepEl, { onStart, task }) {
  setStepState(stepEl, 'active', 'RUNNING');
  fillSegments(stepEl, 0.15);
  if (onStart) onStart();
  await sleep(250); // brief pacing so the sweep animation is visible even on fast tasks
  try {
    const result = await task();
    fillSegments(stepEl, 1);
    setStepState(stepEl, 'done', 'DONE');
    return result;
  } catch (err) {
    fillSegments(stepEl, 1);
    setStepState(stepEl, 'error', 'FAILED');
    logLine(stepEl, `Error: ${err.message || err}`);
    throw err;
  }
}

function sleep(ms) { return new Promise((r) => setTimeout(r, ms)); }

async function runAll() {
  runBtn.disabled = true;
  setRunning(true);
  Object.values(stepEls).forEach((el) => {
    setStepState(el, 'idle', 'IDLE');
    el.querySelectorAll('[data-track] span').forEach((s) => s.classList.remove('on'));
    el.querySelector('[data-log]').innerHTML = '';
    el.querySelector('[data-log]').classList.remove('open');
  });
  addTotals({ files: -totals.files, bytes: -totals.bytes, skipped: -totals.skipped });

  const sep = document.createElement('div');
  sep.className = 'line';
  sep.innerHTML = `<span class="line__time">${timestamp()}</span><span class="line__step" style="width:auto">— NEW RUN (${periodSelect.value.toUpperCase()}) —</span>`;
  consoleBody.querySelector('.empty')?.remove();
  consoleBody.appendChild(sep);
  consoleBody.scrollTop = consoleBody.scrollHeight;

  const periodKey = periodSelect.value;

  try {
    // 01 — scan
    const browsers = await runStep(stepEls.scan, {
      task: async () => {
        logLine(stepEls.scan, 'Checking known browser install paths...');
        const found = await window.nulltrace.scanBrowsers();
        if (!found.length) logLine(stepEls.scan, 'No supported browsers found on this machine.');
        found.forEach((b) => logLine(stepEls.scan, `Found ${b.name} (${b.profileCount} profile${b.profileCount === 1 ? '' : 's'})`));
        return found;
      },
    });

    // 02 — browser cleanup
    await runStep(stepEls.browsers, {
      task: () => new Promise((resolve, reject) => {
        const off = window.nulltrace.cleanBrowsers.onLog((msg) => logLine(stepEls.browsers, msg));
        window.nulltrace.cleanBrowsers.run({ periodKey })
          .then((res) => { off(); addTotals(res); resolve(res); })
          .catch((e) => { off(); reject(e); });
      }),
    });

    // 03 — dns flush
    await runStep(stepEls.dns, {
      task: () => new Promise((resolve, reject) => {
        const off = window.nulltrace.flushDns.onLog((msg) => logLine(stepEls.dns, msg));
        window.nulltrace.flushDns.run()
          .then((res) => {
            off();
            if (!res.ok) { reject(new Error(res.output)); return; }
            resolve(res);
          })
          .catch((e) => { off(); reject(e); });
      }),
    });

    // 04 — system temp
    await runStep(stepEls.temp, {
      task: () => new Promise((resolve, reject) => {
        const off = window.nulltrace.cleanSystemTemp.onLog((msg) => logLine(stepEls.temp, msg));
        window.nulltrace.cleanSystemTemp.run({ periodKey })
          .then((res) => { off(); addTotals(res); resolve(res); })
          .catch((e) => { off(); reject(e); });
      }),
    });

    // 05 — activity traces
    await runStep(stepEls.traces, {
      task: () => new Promise((resolve, reject) => {
        const off = window.nulltrace.cleanActivityTraces.onLog((msg) => logLine(stepEls.traces, msg));
        window.nulltrace.cleanActivityTraces.run({ periodKey })
          .then((res) => { off(); addTotals(res); resolve(res); })
          .catch((e) => { off(); reject(e); });
      }),
    });

  } catch (err) {
    // a step already marked itself as failed & logged the error; stop the chain here
  } finally {
    setRunning(false);
    runBtn.disabled = false;
  }
}

runBtn.addEventListener('click', runAll);
