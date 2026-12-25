// Keterangan yang muncul di dekat tombol, untuk kursor, papan ketik, dan pembaca layar.
import { make } from './dom';

const BOX = make('div', 'tooltip');
BOX.id = 'tooltip';
BOX.setAttribute('role', 'tooltip');
BOX.hidden = true;

let current: { element: HTMLElement; content: () => Node[] } | undefined;

function place(element: HTMLElement): void {
  const target = element.getBoundingClientRect();
  const box = BOX.getBoundingClientRect();
  const left = Math.max(8, Math.min(target.left + target.width / 2 - box.width / 2, innerWidth - box.width - 8));
  const above = target.top - box.height - 8;
  BOX.style.left = `${left}px`;
  BOX.style.top = `${above > 8 ? above : Math.min(target.bottom + 8, innerHeight - box.height - 8)}px`;
}

/** Menyusun ulang isi keterangan yang sedang tampil, misalnya setelah biaya berubah. */
export function refreshTooltip(): void {
  if (!current) return;
  const content = current.element.isConnected ? current.content() : [];
  BOX.hidden = content.length === 0;
  BOX.replaceChildren(...content);
  if (!BOX.hidden) place(current.element);
}

export function hideTooltip(): void {
  current = undefined;
  BOX.hidden = true;
}

export function describe(element: HTMLElement, content: () => Node[]): void {
  const show = (): void => {
    if (!BOX.isConnected) document.body.append(BOX);
    current = { element, content };
    refreshTooltip();
  };
  const hide = (): void => {
    if (current?.element === element) hideTooltip();
  };
  element.setAttribute('aria-describedby', BOX.id);
  element.addEventListener('pointerenter', (event) => event.pointerType === 'mouse' && show());
  element.addEventListener('pointerleave', hide);
  element.addEventListener('focus', () => element.matches(':focus-visible') && show());
  element.addEventListener('blur', hide);
}
