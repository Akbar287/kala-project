// Pembantu kecil untuk membuat elemen halaman.

export function make<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className = '',
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.append(...children);
  return element;
}

export function find<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id);
  if (found instanceof type) return found;
  throw new Error(`elemen #${id} tidak ada`);
}

/** Mengganti teks hanya kalau berbeda, supaya halaman tidak dihitung ulang tiap panel datang. */
export function write(element: HTMLElement, value: string): void {
  if (element.textContent !== value) element.textContent = value;
}

export function button(className: string, onClick: () => void, ...children: (Node | string)[]): HTMLButtonElement {
  const element = make('button', className, ...children);
  element.type = 'button';
  element.addEventListener('click', onClick);
  return element;
}
