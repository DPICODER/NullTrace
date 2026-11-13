'use strict';

const { contextBridge, ipcRenderer } = require('electron');

function withLog(channel) {
  return {
    run: (args) => ipcRenderer.invoke(channel, args),
    onLog: (cb) => {
      const listener = (_event, msg) => cb(msg);
      ipcRenderer.on(`${channel}:log`, listener);
      return () => ipcRenderer.removeListener(`${channel}:log`, listener);
    },
  };
}

contextBridge.exposeInMainWorld('nulltrace', {
  scanBrowsers: () => ipcRenderer.invoke('scan-browsers'),
  cleanBrowsers: withLog('clean-browsers'),
  flushDns: withLog('flush-dns'),
  cleanSystemTemp: withLog('clean-system-temp'),
  cleanActivityTraces: withLog('clean-activity-traces'),
});
