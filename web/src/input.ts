// Kontrol `UI-3`: mouse, papan ketik, dan sentuh. Arti kliknya ditentukan oleh `Controls`.

export interface Point {
  x: number;
  y: number;
}

export interface Controls {
  pan(dx: number, dy: number): void;
  zoom(factor: number, x: number, y: number): void;
  /** Klik kiri. `add` menambah ke pilihan, `same` memilih semua yang sejenis. */
  select(at: Point, add: boolean, same: boolean): void;
  selectBox(from: Point, to: Point, add: boolean): void;
  /** Alt+klik: menunjuk tempat ke pemain lain. Salah kalau tidak ada yang bisa diberi tahu. */
  ping(at: Point): boolean;
  /** Klik kanan: perintah cerdas. */
  order(at: Point, queued: boolean): void;
  /** Ketukan jari: memilih atau memberi perintah, tergantung apa yang sedang dipilih. */
  tap(at: Point, same: boolean): void;
  /** Kursor bergerak tanpa menyeret. `pressed` kalau tombol kiri sedang ditahan. */
  hover(at: Point, pressed: boolean): void;
  /** Kotak pilih yang sedang ditarik, atau kosong kalau selesai. */
  band(from?: Point, to?: Point): void;
  /** Sedang memilih tempat bangunan, jadi seretan kiri bukan kotak pilih. */
  isPlacing(): boolean;
  /** Tombol papan ketik selain kamera. `true` kalau dipakai. */
  key(event: KeyboardEvent): boolean;
}

interface Contact extends Point {
  startX: number;
  startY: number;
  button: number;
  touch: boolean;
  moved: boolean;
  /** Sudah ditahan cukup lama, jadi seretannya menarik kotak pilih. */
  held: boolean;
  timer: ReturnType<typeof setTimeout> | undefined;
}

/** Gerak lebih kecil dari ini masih dihitung klik atau ketukan, dalam piksel. */
const CLICK_SLOP = 8;
const HOLD_MS = 350;
const DOUBLE_MS = 350;
const EDGE = 4;
const PAN_PER_SECOND = 1100;
const LEFT = 0;
const MIDDLE = 1;
const RIGHT = 2;
const KEYS: Record<string, readonly [number, number]> = {
  KeyW: [0, -1],
  ArrowUp: [0, -1],
  KeyS: [0, 1],
  ArrowDown: [0, 1],
  KeyA: [-1, 0],
  ArrowLeft: [-1, 0],
  KeyD: [1, 0],
  ArrowRight: [1, 0],
};

/** Memasang semua kontrol. Hasilnya dipanggil tiap frame untuk geseran yang terus-menerus. */
export function attachInput(world: HTMLElement, controls: Controls): (elapsed: number) => void {
  const contacts = new Map<number, Contact>();
  const held = new Set<string>();
  let mouse: Point | undefined;
  /** Setelah cubitan, jari yang tersisa tidak boleh dianggap ketukan. */
  let pinched = false;
  let lastClick = { x: 0, y: 0, at: -DOUBLE_MS };

  const isDouble = (x: number, y: number): boolean => {
    const now = performance.now();
    const double = now - lastClick.at < DOUBLE_MS && Math.hypot(x - lastClick.x, y - lastClick.y) < CLICK_SLOP * 2;
    lastClick = { x, y, at: double ? -DOUBLE_MS : now };
    return double;
  };
  const boxing = (contact: Contact): boolean =>
    contact.touch ? contact.held : contact.button === LEFT && !controls.isPlacing();

  world.addEventListener('contextmenu', (event) => event.preventDefault());

  world.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    world.focus({ preventScroll: true });
    world.setPointerCapture(event.pointerId);
    const { clientX: x, clientY: y, button } = event;
    const touch = event.pointerType !== 'mouse';
    const contact: Contact = {
      x, y, startX: x, startY: y, button, touch, moved: false, held: false, timer: undefined,
    };
    if (touch) {
      contact.timer = setTimeout(() => {
        if (contact.moved || contacts.size > 1) return;
        contact.held = true;
        controls.band({ x, y }, { x, y });
      }, HOLD_MS);
    } else if (button === LEFT) {
      controls.hover({ x, y }, true);
    }
    contacts.set(event.pointerId, contact);
    if (contacts.size > 1) {
      pinched = true;
      for (const other of contacts.values()) {
        clearTimeout(other.timer);
        other.held = false;
      }
      controls.band();
    }
  });

  world.addEventListener('pointermove', (event) => {
    const { clientX: x, clientY: y } = event;
    if (event.pointerType === 'mouse') mouse = { x, y };
    const contact = contacts.get(event.pointerId);
    if (!contact) {
      controls.hover({ x, y }, false);
      return;
    }
    if (!contact.moved && Math.hypot(x - contact.startX, y - contact.startY) > CLICK_SLOP) {
      contact.moved = true;
      if (!contact.held) clearTimeout(contact.timer);
    }
    const other = [...contacts.entries()].find(([id]) => id !== event.pointerId)?.[1];
    if (other) {
      const before = Math.hypot(contact.x - other.x, contact.y - other.y);
      const after = Math.hypot(x - other.x, y - other.y);
      if (before > 0 && after > 0) controls.zoom(before / after, (x + other.x) / 2, (y + other.y) / 2);
      controls.pan((contact.x - x) / 2, (contact.y - y) / 2);
    } else if (contact.moved && boxing(contact)) {
      controls.band({ x: contact.startX, y: contact.startY }, { x, y });
    } else if (contact.moved && (contact.touch || contact.button === MIDDLE)) {
      controls.pan(contact.x - x, contact.y - y);
    } else {
      controls.hover({ x, y }, contact.button === LEFT);
    }
    contact.x = x;
    contact.y = y;
  });

  const release = (event: PointerEvent, cancelled: boolean): void => {
    const contact = contacts.get(event.pointerId);
    contacts.delete(event.pointerId);
    clearTimeout(contact?.timer);
    const wasPinched = pinched;
    if (contacts.size === 0) pinched = false;
    if (!contact) return;
    controls.band();
    if (cancelled || wasPinched) return;
    const at = { x: event.clientX, y: event.clientY };
    if (contact.moved) {
      if (boxing(contact)) controls.selectBox({ x: contact.startX, y: contact.startY }, at, event.shiftKey);
    } else if (contact.touch) {
      if (!contact.held) controls.tap(at, isDouble(at.x, at.y));
    } else if (contact.button === LEFT && event.altKey && controls.ping(at)) {
      // Pilihannya tetap.
    } else if (contact.button === LEFT) {
      const same = event.ctrlKey || event.metaKey || isDouble(at.x, at.y);
      controls.select(at, event.shiftKey, same);
    } else if (contact.button === RIGHT) {
      controls.order(at, event.shiftKey);
    }
  };
  world.addEventListener('pointerup', (event) => release(event, false));
  world.addEventListener('pointercancel', (event) => release(event, true));
  // Tanpa ini kamera terus bergeser setelah mouse keluar lewat tepi jendela.
  document.documentElement.addEventListener('mouseleave', () => {
    mouse = undefined;
  });

  world.addEventListener(
    'wheel',
    (event) => {
      event.preventDefault();
      // Firefox melaporkan baris, browser lain piksel.
      const pixels = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? event.deltaY * 32 : event.deltaY;
      controls.zoom(Math.exp(Math.max(-240, Math.min(240, pixels)) * 0.0015), event.clientX, event.clientY);
    },
    { passive: false },
  );

  // Didengar di seluruh halaman, supaya kamera tetap bergerak setelah tombol panel diklik.
  window.addEventListener('keydown', (event) => {
    const { target } = event;
    if (target instanceof HTMLElement && target.closest('dialog, input, select')) return;
    if (event.code in KEYS && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      held.add(event.code);
    } else if (controls.key(event)) {
      event.preventDefault();
    }
  });
  window.addEventListener('keyup', (event) => held.delete(event.code));
  window.addEventListener('blur', () => {
    held.clear();
    mouse = undefined;
  });

  return (elapsed) => {
    let [dx, dy] = [0, 0];
    for (const code of held) {
      const step = KEYS[code];
      if (step) {
        dx += step[0];
        dy += step[1];
      }
    }
    if (mouse && contacts.size === 0) {
      dx += Number(mouse.x >= innerWidth - EDGE) - Number(mouse.x < EDGE);
      dy += Number(mouse.y >= innerHeight - EDGE) - Number(mouse.y < EDGE);
    }
    if (dx !== 0 || dy !== 0) {
      const length = Math.hypot(dx, dy);
      controls.pan((dx / length) * PAN_PER_SECOND * elapsed, (dy / length) * PAN_PER_SECOND * elapsed);
    }
  };
}
