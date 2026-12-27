// Peta mini di kiri bawah (`UI-1`). Pikselnya dibuat Rust; di sini hanya ditampilkan dan diklik.
import { make } from './dom';
import type { Client } from './generated/pkg/kala_client/kala_client.js';

interface Actions {
  lookAt(x: number, y: number): void;
  orderAt(x: number, y: number): void;
}

const REFRESH_MS = 250;
const PING_MS = 2500;

export class Minimap {
  readonly root = make('section', 'panel minimap');
  private readonly map = make('canvas');
  private readonly lines = make('canvas');
  /** Tempat yang ditunjuk pelajaran, dalam petak (§8.2). */
  guide: readonly [number, number] | undefined;
  private size = 1;
  private drawnAt = -REFRESH_MS;
  private pings: { x: number; y: number; at: number; colour: string }[] = [];

  constructor(actions: Actions) {
    this.root.append(this.map, this.lines);
    const at = (event: PointerEvent): [number, number] => {
      const box = this.lines.getBoundingClientRect();
      const part = (value: number, start: number, length: number): number =>
        Math.min(Math.max((value - start) / length, 0), 0.999) * this.size;
      return [part(event.clientX, box.left, box.width), part(event.clientY, box.top, box.height)];
    };
    this.lines.addEventListener('contextmenu', (event) => event.preventDefault());
    this.lines.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      if (event.button === 2) {
        actions.orderAt(...at(event));
      } else {
        this.lines.setPointerCapture(event.pointerId);
        actions.lookAt(...at(event));
      }
    });
    this.lines.addEventListener('pointermove', (event) => {
      if (this.lines.hasPointerCapture(event.pointerId)) actions.lookAt(...at(event));
    });
  }

  ping(x: number, y: number, colour = '#ff6a4d'): void {
    this.pings.push({ x, y, at: performance.now(), colour });
  }

  draw(client: Client, size: number, now: number): void {
    if (this.size !== size) {
      this.size = size;
      [this.map.width, this.map.height] = [size, size];
      this.drawnAt = -REFRESH_MS;
    }
    if (now - this.drawnAt >= REFRESH_MS) {
      this.drawnAt = now;
      const pixels = new ImageData(new Uint8ClampedArray(client.minimap()), size, size);
      this.map.getContext('2d')?.putImageData(pixels, 0, 0);
    }
    this.drawLines(client.corners(), now);
  }

  private drawLines(corners: Float32Array, now: number): void {
    const { clientWidth: side } = this.lines;
    const ratio = Math.min(devicePixelRatio, 2);
    const pixels = Math.round(side * ratio);
    if (this.lines.width !== pixels) [this.lines.width, this.lines.height] = [pixels, pixels];
    const context = this.lines.getContext('2d');
    if (!context || side === 0) return;
    const scale = pixels / this.size;
    context.clearRect(0, 0, pixels, pixels);
    context.lineWidth = 1.5 * ratio;
    context.strokeStyle = '#fff';
    context.beginPath();
    for (let index = 0; index < corners.length; index += 2) {
      const [x, y] = [(corners[index] ?? 0) * scale, (corners[index + 1] ?? 0) * scale];
      if (index === 0) context.moveTo(x, y);
      else context.lineTo(x, y);
    }
    context.closePath();
    context.stroke();
    this.pings = this.pings.filter((ping) => now - ping.at < PING_MS);
    for (const ping of this.pings) {
      context.strokeStyle = ping.colour;
      const part = ((now - ping.at) % 800) / 800;
      context.globalAlpha = 1 - part;
      context.beginPath();
      context.arc(ping.x * scale, ping.y * scale, (3 + part * 12) * ratio, 0, Math.PI * 2);
      context.stroke();
    }
    context.globalAlpha = 1;
    if (!this.guide) return;
    const [x, y] = this.guide;
    for (const [colour, width] of [['#0d1220', 5], ['#fff', 2.5]] as const) {
      context.strokeStyle = colour;
      context.lineWidth = width * ratio;
      context.beginPath();
      context.arc(x * scale, y * scale, 6 * ratio, 0, Math.PI * 2);
      context.stroke();
    }
  }
}
