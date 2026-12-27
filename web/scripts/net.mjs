// Satu pemain uji di mesin Wasm (`UJI-9`): kode worker yang sama dengan di browser, dimainkan bot.
// Dipanggil `storm`. Tiap 100 tick menulis hash-nya, dan berhenti kalau masukannya ditutup.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { Line } from '../src/online.ts';

const [, , module, core, nations, url, build, token, seed, speed, forgets] = process.argv;
const { Online, Sim } = createRequire(import.meta.url)(module);
const say = (message) => process.stdout.write(`${JSON.stringify(message)}\n`);
const now = () => performance.now() * Number(speed);

let online;
let sim;
let line;
let last = -1;
let over = false;

function start() {
  online = new Online(build, token);
  sim = undefined;
  line = new Line(url, {
    opened: () => online.opened(),
    receive: (bytes) => {
      const text = online.receive(bytes);
      if (text === undefined) return;
      const event = JSON.parse(text);
      if (event.type === 'welcome') {
        const codes = [...new Set(event.info.nations)].filter((code) => code !== '');
        const packs = codes.map((code) => new Uint8Array(readFileSync(`${nations}/${code}.bin`)));
        sim = Sim.join(online, new Uint8Array(readFileSync(core)), packs);
        sim.autopilot('normal', Number(seed));
      } else {
        say(event);
        if (event.type === 'gone') line.close();
      }
    },
    outgoing: (crowded) => online.outgoing(crowded),
    broken: () => online.is_broken(),
  }, (connected) => connected || say({ type: 'cut' }));
}

function loop() {
  const until = performance.now() + 40;
  while (sim?.follow(online, now()) && performance.now() < until) {
    const tick = sim.tick();
    // Juga di tick terakhir, saat laganya selesai.
    const ends = sim.is_over() && !over;
    if (tick === last + 1 && (ends || (tick % 100 === 0 && !over))) say({ type: 'hash', tick, hash: sim.hash() });
    [last, over] = [tick, sim.is_over()];
  }
  sim?.forward(online);
  line.flush();
  setTimeout(loop, Math.max(1, Math.min(20, online.wait(now()) / Number(speed))));
}

start();
loop();
// Sesekali halamannya "dimuat ulang", jadi keadaannya hilang dan harus disalin dari pemain lain (`NET-5`).
if (Number(forgets) > 0) {
  setInterval(() => {
    line.close();
    say({ type: 'reload' });
    start();
  }, (Number(forgets) * 1000) / Number(speed));
}
process.stdin.on('end', () => process.exit(0));
process.stdin.resume();
