'use strict';
/**
 * DNS resolver cache flush.
 * Runs the real OS command for the current platform and returns its output.
 * Requires no elevation on most systems, though some enterprise-managed
 * Windows/Linux machines restrict it via policy — in that case the command
 * will fail and we surface the actual error rather than pretending success.
 */

const { exec } = require('child_process');
const util = require('util');
const execAsync = util.promisify(exec);

async function flushDns(log) {
  const platform = process.platform;
  let cmd;

  if (platform === 'win32') {
    cmd = 'ipconfig /flushdns';
  } else if (platform === 'darwin') {
    cmd = 'dscacheutil -flushcache; sudo -n killall -HUP mDNSResponder';
  } else {
    // Linux: try the common resolvers in order; report whichever succeeds.
    cmd = [
      'resolvectl flush-caches',
      'systemd-resolve --flush-caches',
      'sudo -n /etc/init.d/nscd restart',
    ].join(' || ');
  }

  if (log) log(`$ ${cmd}`);

  try {
    const { stdout, stderr } = await execAsync(cmd, { timeout: 15000 });
    return { ok: true, output: (stdout || stderr || 'DNS cache flushed.').trim() };
  } catch (err) {
    return { ok: false, output: (err.stderr || err.message || 'Flush failed.').trim() };
  }
}

module.exports = { flushDns };
