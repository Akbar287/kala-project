import assert from 'node:assert/strict';
import { beforeEach, mock, test } from 'node:test';
import { invitedTo, inviteLink, RoomLine, socketUrl } from '../src/room.ts';

/** WebSocket tiruan yang dikendalikan test. */
class Wire {
  static OPEN = 1;
  static all = [];
  readyState = 1;
  sent = [];
  constructor(url) {
    this.url = url;
    Wire.all.push(this);
  }
  send(text) {
    this.sent.push(JSON.parse(text));
  }
  close() {
    this.readyState = 3;
  }
  tell(message) {
    this.onmessage({ data: JSON.stringify(message) });
  }
}
globalThis.WebSocket = Wire;
const kept = new Map();
globalThis.localStorage = {
  getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => kept.set(key, value), removeItem: (key) => kept.delete(key),
};

const room = (change) => ({ type: 'room', room: { code: 'ABCDEFGHJK', token: 'f0', seat: 0, host: 0, playing: false, round: 0, ...change } });
const open = () => {
  const heard = [];
  const line = new RoomLine('ws://x/ws/lobby', 'b1', {
    room: (view) => heard.push(view.code), refused: (why) => heard.push(why), connected: (on) => heard.push(on),
  });
  return { line, heard };
};

beforeEach(() => {
  Wire.all = [];
  kept.clear();
  mock.timers.reset();
  mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
});

test('8_2 tautan undangan hanya memuat kode ruangnya', () => {
  assert.equal(inviteLink('https://kala.test/main/?gl&lang=en&room=LAMA#x', 'ABCDEFGHJK'), 'https://kala.test/main/?room=ABCDEFGHJK');
  assert.equal(invitedTo('?gl&room=abcdefghjk'), 'ABCDEFGHJK');
  assert.equal(invitedTo('?room=%3Cb%3E'), undefined);
  assert.equal(invitedTo('?play'), undefined);
  assert.equal(socketUrl('https://kala.test/main/?gl', 'lobby'), 'wss://kala.test/main/ws/lobby');
  assert.equal(socketUrl('http://localhost:5173/', 'match'), 'ws://localhost:5173/ws/match');
});

test('8_2 yang memuat ulang halaman kembali ke kursinya', () => {
  const { line } = open();
  line.create('Ana', 'IDN');
  const [first] = Wire.all;
  first.onopen();
  assert.deepEqual(first.sent, [{ type: 'create', build: 'b1', name: 'Ana', nation: 'IDN' }]);
  first.tell(room());
  line.close();

  const again = open();
  assert.ok(RoomLine.knows('ABCDEFGHJK'));
  assert.ok(!RoomLine.knows('ZZZZZZZZZZ'));
  again.line.join('ABCDEFGHJK', '', '');
  Wire.all[1].onopen();
  assert.deepEqual(Wire.all[1].sent, [{ type: 'join', build: 'b1', room: 'ABCDEFGHJK', name: '', nation: '', token: 'f0' }]);
});

test('8_2 sambungan lobi yang putus dibuka lagi di kursi yang sama', () => {
  const { line, heard } = open();
  line.create('Ana', 'IDN');
  Wire.all[0].onopen();
  Wire.all[0].tell(room());
  Wire.all[0].onclose();
  assert.deepEqual(heard, [true, 'ABCDEFGHJK', false]);
  mock.timers.tick(300);
  assert.equal(Wire.all.length, 2);
  Wire.all[1].onopen();
  assert.equal(Wire.all[1].sent[0].token, 'f0');
  // Pemain yang sudah duduk terus mencoba, sesering apa pun gagalnya.
  for (let tries = 0; tries < 6; tries += 1) {
    Wire.all.at(-1).onclose();
    mock.timers.tick(5000);
  }
  assert.equal(Wire.all.length, 8);
  assert.ok(!heard.includes('unreachable'));
  // Kabar dari sambungan lama tidak dihiraukan lagi.
  Wire.all[0].tell(room({ code: 'LAMA' }));
  assert.equal(heard.includes('LAMA'), false);
});

test('8_2 yang ditolak server tidak mencoba terus', () => {
  const { line, heard } = open();
  line.join('ABCDEFGHJK', 'Ana', 'IDN');
  Wire.all[0].onopen();
  Wire.all[0].tell({ type: 'refused', why: 'no-room' });
  Wire.all[0].onclose?.();
  mock.timers.tick(60_000);
  assert.deepEqual([heard, Wire.all.length], [['no-room'], 1]);
  assert.ok(!RoomLine.knows('ABCDEFGHJK'));
});

test('8_2 server yang tidak menjawab sejak awal disebut tidak bisa dihubungi', () => {
  const { line, heard } = open();
  line.create('Ana', 'IDN');
  for (let tries = 0; tries < 4; tries += 1) {
    Wire.all.at(-1).onclose();
    mock.timers.tick(5000);
  }
  assert.deepEqual([heard.at(-1), Wire.all.length], ['unreachable', 3]);
});

test('8_2 lobi yang sepi tetap berdenyut', () => {
  const { line } = open();
  line.create('Ana', 'IDN');
  Wire.all[0].onopen();
  Wire.all[0].tell(room());
  mock.timers.tick(25_000);
  assert.deepEqual(Wire.all[0].sent.at(-1), { type: 'pulse' });
});
