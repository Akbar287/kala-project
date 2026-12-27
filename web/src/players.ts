// Nama para pemain di laga ini. Yang tidak punya nama disebut menurut nomornya.
import { text } from './i18n';

let names: readonly string[] = [];

export function setNames(next: readonly string[]): void {
  names = next;
}

/** `index` mulai dari nol, seperti di simulasi. */
export function playerName(index: number): string {
  return names[index] || text('player', { number: index + 1 });
}
