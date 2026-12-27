import assert from 'node:assert/strict';
import { afterEach, beforeEach, mock, test } from 'node:test';
import { Line } from '../src/online.ts';

let sockets = [];

class FakeSocket {
  static OPEN = 1;
  constructor(url) {
    Object.assign(this, { url, readyState: 0, bufferedAmount: 0, sent: [] });
    sockets.push(this);
  }
  send(bytes) {
    this.sent.push(bytes[0]);
  }
  open() {
    this.readyState = 1;
    this.onopen();
  }
  hear(byte) {
    this.onmessage({ data: Uint8Array.of(byte).buffer });
  }
  close() {
    this.readyState = 3;
    this.onclose?.();
  }
}

beforeEach(() => {
  sockets = [];
  globalThis.WebSocket = FakeSocket;
  mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
});
afterEach(() => mock.timers.reset());

function line() {
  const [news, out] = [[], []];
  const talker = {
    opened: () => out.push(1), receive: (bytes) => news.push(bytes[0]), broken: () => false,
    outgoing: () => (out.length > 0 ? Uint8Array.of(out.shift()) : undefined),
  };
  const made = new Line('ws://main.contoh/ws/match', talker, (on) => news.push(on));
  return { line: made, news, out };
}

test('net_5 sambungan yang putus dicoba lagi', () => {
  const { line: made, news } = line();
  sockets[0].open();
  sockets[0].hear(7);
  assert.deepEqual([sockets[0].sent, news], [[1], [7, true]]);
  sockets[0].close();
  assert.deepEqual(news.splice(0), [7, true, false]);
  mock.timers.tick(250);
  assert.equal(sockets.length, 2);
  made.close();
  mock.timers.tick(60_000);
  assert.equal(sockets.length, 2);
});

test('net_2 setelah laganya selesai, server boleh menutup tanpa terlihat putus', () => {
  const { line: made, news, out } = line();
  sockets[0].open();
  sockets[0].hear(7);
  made.retire();
  out.push(9);
  made.flush();
  assert.deepEqual(sockets[0].sent, [1, 9], 'kabar terakhirnya masih terkirim');
  sockets[0].close();
  mock.timers.tick(60_000);
  assert.deepEqual([sockets.length, news], [1, [7, true]]);
  made.close();
});
