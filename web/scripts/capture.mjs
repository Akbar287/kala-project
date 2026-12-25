// Membuka halaman di browser Chromium tanpa jendela, lalu menyimpan tangkapan layar (`UJI-7`).
// Pakai: node web/scripts/capture.mjs <program browser> <url> <hasil.png> [aksi...]
// Aksi: wait:<detik>  click:<x>,<y>  wheel:<piksel>  key:<kode>,<detik>  size:<lebar>x<tinggi>  touch  title:<teks yang ditunggu>
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [browser, url, output, ...actions] = process.argv.slice(2);
const profile = mkdtempSync(join(tmpdir(), 'kala-browser-'));
const child = spawn(browser, [
  '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run',
  '--no-default-browser-check', '--disable-background-networking', '--window-size=1600,900', 'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });

const sleep = (seconds) => new Promise((resolve) => setTimeout(resolve, seconds * 1000));
const endpoint = await new Promise((resolve, reject) => {
  let log = '';
  child.stderr.on('data', (chunk) => {
    log += chunk;
    const match = log.match(/ws:\/\/[^\s]+/);
    if (match) resolve(match[0]);
  });
  child.on('exit', () => reject(new Error(`browser berhenti:\n${log}`)));
  setTimeout(() => reject(new Error(`browser tidak siap:\n${log}`)), 20_000).unref();
});

const { host } = new URL(endpoint);
const page = (await (await fetch(`http://${host}/json`)).json()).find((target) => target.type === 'page');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve) => socket.addEventListener('open', resolve, { once: true }));
const waiting = new Map();
const problems = [];
let nextId = 0;
socket.addEventListener('message', ({ data }) => {
  const message = JSON.parse(data);
  if (message.id) {
    waiting.get(message.id)?.(message.result ?? message);
    waiting.delete(message.id);
  } else if (message.method === 'Runtime.exceptionThrown') {
    const { exception, text } = message.params.exceptionDetails;
    problems.push(exception?.description ?? text);
  } else if (message.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(message.params.type)) {
    problems.push(message.params.args.map((arg) => arg.description ?? arg.value).join(' '));
  } else if (message.method === 'Log.entryAdded' && message.params.entry.level === 'error') {
    problems.push(message.params.entry.text);
  }
});
const call = (method, params = {}) => new Promise((resolve) => {
  nextId += 1;
  waiting.set(nextId, resolve);
  socket.send(JSON.stringify({ id: nextId, method, params }));
});
const evaluate = async (expression) => (await call('Runtime.evaluate', { expression })).result?.value;

try {
  await Promise.all(['Runtime.enable', 'Log.enable', 'Page.enable'].map((method) => call(method)));
  await call('Page.navigate', { url });
  let touch = false;
  for (const action of actions) {
    const [name, value = ''] = action.split(/:(.*)/s);
    if (name === 'wait') await sleep(Number(value));
    if (name === 'touch') {
      touch = true;
      await call('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    }
    if (name === 'size') {
      const [width, height] = value.split('x').map(Number);
      await call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: touch });
    }
    if (name === 'click') {
      const [x, y] = value.split(',').map(Number);
      const mouse = { x, y, button: 'left', clickCount: 1 };
      if (touch) {
        await call('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
        await call('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      } else {
        await call('Input.dispatchMouseEvent', { type: 'mousePressed', ...mouse });
        await call('Input.dispatchMouseEvent', { type: 'mouseReleased', ...mouse });
      }
    }
    if (name === 'wheel') {
      const wheel = { type: 'mouseWheel', x: 800, y: 400, deltaX: 0, deltaY: Number(value) };
      await call('Input.dispatchMouseEvent', wheel);
      await sleep(0.3);
    }
    if (name === 'key') {
      const [code, seconds] = value.split(',');
      await call('Runtime.evaluate', { expression: "document.getElementById('world').focus()" });
      await call('Input.dispatchKeyEvent', { type: 'keyDown', code });
      await sleep(Number(seconds));
      await call('Input.dispatchKeyEvent', { type: 'keyUp', code });
    }
    if (name === 'title') {
      for (let waited = 0; waited < 90 && !(await evaluate('document.title')).includes(value); waited += 0.5) {
        await sleep(0.5);
      }
    }
  }
  const { data } = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync(output, Buffer.from(data, 'base64'));
  console.log(`${output}: ${await evaluate("document.getElementById('stats')?.innerText.replaceAll('\\n', ' ')")}`);
  for (const problem of new Set(problems)) console.log(`  masalah: ${problem}`);
} finally {
  const closed = new Promise((resolve) => child.once('exit', resolve));
  child.removeAllListeners('exit');
  child.once('exit', () => {});
  child.kill();
  await Promise.race([closed, sleep(3)]);
  socket.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit(0);
