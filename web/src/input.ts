// Kontrol `UI-3`: mouse, papan ketik, dan sentuh. Memilih unit menyusul di M1.

export interface Controls {
  pan(dx: number, dy: number): void;
  zoom(factor: number, x: number, y: number): void;
  order(x: number, y: number): void;
}

interface Contact {
  x: number;
  y: number;
  startX: number;
  startY: number;
  button: number;
  moved: boolean;
}

/** Gerak lebih kecil dari ini masih dihitung klik atau ketukan, dalam piksel. */
const CLICK_SLOP = 8;
const EDGE = 6;
const PAN_PER_SECOND = 900;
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
  let mouse: { x: number; y: number } | undefined;
  /** Setelah cubitan, jari yang tersisa tidak boleh dianggap ketukan. */
  let pinched = false;

  world.addEventListener('contextmenu', (event) => event.preventDefault());

  world.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    world.focus({ preventScroll: true });
    world.setPointerCapture(event.pointerId);
    const { clientX: x, clientY: y, button } = event;
    contacts.set(event.pointerId, { x, y, startX: x, startY: y, button, moved: false });
    if (contacts.size > 1) pinched = true;
  });

  world.addEventListener('pointermove', (event) => {
    if (event.pointerType === 'mouse') mouse = { x: event.clientX, y: event.clientY };
    const contact = contacts.get(event.pointerId);
    if (!contact) return;
    const { clientX: x, clientY: y } = event;
    if (Math.hypot(x - contact.startX, y - contact.startY) > CLICK_SLOP) contact.moved = true;
    const other = [...contacts].find(([id]) => id !== event.pointerId)?.[1];
    if (other) {
      const before = Math.hypot(contact.x - other.x, contact.y - other.y);
      const after = Math.hypot(x - other.x, y - other.y);
      if (before > 0 && after > 0) controls.zoom(before / after, (x + other.x) / 2, (y + other.y) / 2);
      controls.pan((contact.x - x) / 2, (contact.y - y) / 2);
    } else if (contact.moved && (event.pointerType !== 'mouse' || contact.button === 1)) {
      controls.pan(contact.x - x, contact.y - y);
    }
    contact.x = x;
    contact.y = y;
  });

  const release = (event: PointerEvent, cancelled: boolean): void => {
    const contact = contacts.get(event.pointerId);
    contacts.delete(event.pointerId);
    if (contact && !cancelled && !contact.moved && !pinched && contact.button !== 1) {
      controls.order(event.clientX, event.clientY);
    }
    if (contacts.size === 0) pinched = false;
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

  world.addEventListener('keydown', (event) => {
    if (!(event.code in KEYS) || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    held.add(event.code);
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
