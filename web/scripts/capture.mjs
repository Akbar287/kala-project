// Membuka halaman di browser Chromium tanpa jendela, lalu menyimpan tangkapan layar (`UJI-7`).
// Pakai: node web/scripts/capture.mjs <program browser> <url> <hasil.png> [aksi...]
// Aksi: wait:<detik>  click:<x>,<y>  right:<x>,<y>  drag:<x>,<y>,<x>,<y>  move:<x>,<y>  wheel:<piksel>
//       key:<kode>,<detik>  press:<selektor CSS>  eval:<kode JavaScript>  until:<syarat JavaScript>
//       size:<lebar>x<tinggi>  touch  title:<teks yang ditunggu>  shot:<nama.png>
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
  setTimeout(() => reject(new Error(`browser tidak siap:\n${log}`)), 60_000).unref();
}).catch((error) => {
  // Tanpa ini browsernya tetap berjalan setelah skrip berhenti.
  child.kill();
  throw error;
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
const evaluate = async (expression) => {
  const { result, exceptionDetails } = await call('Runtime.evaluate', { expression, returnByValue: true });
  if (exceptionDetails) problems.push(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result?.value;
};
const shoot = async (file) => {
  const { data } = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync(file, Buffer.from(data, 'base64'));
};
const click = async (x, y, button, touch) => {
  if (touch) {
    await call('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await call('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    return;
  }
  const mouse = { x, y, button, clickCount: 1 };
  await call('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await call('Input.dispatchMouseEvent', { type: 'mousePressed', ...mouse });
  await call('Input.dispatchMouseEvent', { type: 'mouseReleased', ...mouse });
};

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
    if (name === 'click' || name === 'right') {
      const [x, y] = value.split(',').map(Number);
      await click(x, y, name === 'right' ? 'right' : 'left', touch);
    }
    if (name === 'drag') {
      const [x, y, toX, toY] = value.split(',').map(Number);
      const mouse = { button: 'left', buttons: 1, clickCount: 1 };
      await call('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, ...mouse });
      for (let step = 1; step <= 8; step += 1) {
        const at = { x: x + ((toX - x) * step) / 8, y: y + ((toY - y) * step) / 8 };
        await call('Input.dispatchMouseEvent', { type: 'mouseMoved', ...at, ...mouse });
        await sleep(0.03);
      }
      await call('Input.dispatchMouseEvent', { type: 'mouseReleased', x: toX, y: toY, ...mouse, buttons: 0 });
    }
    if (name === 'move') {
      const [x, y] = value.split(',').map(Number);
      await call('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      await sleep(0.3);
    }
    if (name === 'press') {
      const at = await evaluate(`(() => {
        const box = document.querySelector(${JSON.stringify(value)})?.getBoundingClientRect();
        return box && box.width > 0 ? [box.x + box.width / 2, box.y + box.height / 2] : null;
      })()`);
      if (at) await click(at[0], at[1], 'left', touch);
      else problems.push(`tombol tidak ditemukan: ${value}`);
      await sleep(0.3);
    }
    if (name === 'eval') console.log(`  ${value.slice(0, 60)} → ${JSON.stringify(await evaluate(value))}`);
    if (name === 'until') {
      let waited = 0;
      while (waited < 90 && !(await evaluate(value))) {
        await sleep(0.25);
        waited += 0.25;
      }
      if (waited >= 90) problems.push(`tidak pernah terjadi: ${value}`);
    }
    if (name === 'shot') await shoot(value);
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
  await shoot(output);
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
