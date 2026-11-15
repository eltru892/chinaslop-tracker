// Start the local web tracker, then open the browser once its page is ready.
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const url = 'http://127.0.0.1:4317/';
const trackerDirectory = fileURLToPath(new URL('../tracker/', import.meta.url));

if (Number(process.versions.node.split('.')[0]) < 24) {
  console.error('Install Node.js 24 or newer from https://nodejs.org/ then try again.');
  process.exit(1);
}

const server = spawn(process.execPath, ['server.mjs'], {
  cwd: trackerDirectory,
  env: { ...process.env, PORT: '4317' },
  stdio: 'inherit',
});
let stopped = false;

server.once('error', (error) => {
  stopped = true;
  console.error(`Could not start the tracker: ${error.message}`);
  process.exitCode = 1;
});
server.once('exit', (code) => {
  stopped = true;
  process.exitCode = code ?? 0;
});
for (const signal of ['SIGINT', 'SIGTERM']) {
  process.once(signal, () => {
    stopped = true;
    server.kill(signal);
  });
}

// A failed start must not open an unrelated service already using this port.
const deadline = Date.now() + 30_000;
while (!stopped && Date.now() < deadline) {
  await delay(300);
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(1000) });
    const page = response.ok ? await response.text() : '';
    if (stopped || !page.includes('<title>Chinaslop Tracker</title>')) continue;

    const command = process.platform === 'win32' ? 'explorer.exe' : 'open';
    const browser = spawn(command, [url], { stdio: 'ignore', windowsHide: true });
    browser.once('error', () => console.log(`Open the tracker in your browser: ${url}`));
    browser.unref();
    console.log(`Tracker ready: ${url}\nKeep this window open. Press Ctrl+C to stop.`);
    break;
  } catch {
    // The server may still be loading; retry until it starts or exits.
  }
}
if (!stopped && Date.now() >= deadline) {
  console.log(`The browser could not open automatically. Try ${url} once startup finishes.`);
}
