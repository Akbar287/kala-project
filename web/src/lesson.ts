// Kartu langkah pelajaran (§8.2). Tujuan, kemajuan, dan penunjuknya datang dari simulasi (`KEP-2`).
import { button, make, write } from './dom';
import type { LessonPanel } from './generated/messages';
import { about, attribute, number, text } from './i18n';
import type { Move } from './pointer';

/** Petunjuk tambahan muncul setelah pemain diam selama ini, dalam tick. */
const IDLE_TICKS = 300;

export class LessonCard {
  readonly root = make('section', 'panel lesson');
  private readonly heading = make('p', 'muted');
  private readonly title = make('h2');
  private readonly why = make('p', 'why');
  private readonly progress = make('div', 'health');
  private readonly note = make('p', 'warn');
  private readonly task = make('p', 'task');
  private readonly hint = make('p', 'hint');
  private readonly show: HTMLButtonElement;
  /** Yang sedang ditunjuk, dan sejak tick berapa. */
  private pointed = '';
  private since = 0;

  constructor(lookAt: () => void) {
    this.show = button('small', lookAt);
    this.progress.append(make('i'), make('span'));
    // Pembaca layar mendengar tindakan yang baru dan alasannya, tanpa mengulang seluruh kartu.
    const advice = make('div', 'advice', this.note, this.task);
    advice.setAttribute('role', 'status');
    advice.setAttribute('aria-atomic', 'true');
    this.root.append(this.heading, this.title, this.why, this.progress, advice, this.hint, this.show);
    this.root.hidden = true;
  }

  /** Pertandingan atau pelajaran baru: hitungan diamnya mulai lagi dari awal. */
  reset(): void {
    [this.pointed, this.since] = ['', 0];
  }

  /** `item` nama tombol yang perlu ditekan. */
  draw(lesson: LessonPanel, move: Move, item: string, tick: number, touch: boolean): void {
    this.root.hidden = lesson.finished || lesson.lost;
    if (this.root.hidden) return;
    const pointed = JSON.stringify([lesson.key, lesson.progress, move.act, item]);
    if (this.pointed !== pointed) [this.pointed, this.since] = [pointed, tick];

    const name = text('lesson-title', { item: text(`lesson-${lesson.id}`) });
    write(this.heading, `${name} · ${text('lesson-step', { step: lesson.step, steps: lesson.steps })}`);
    write(this.title, text(lesson.key));
    write(this.why, about(lesson.key));
    const [have = 0, need = 1] = lesson.progress;
    this.progress.hidden = need < 2;
    this.progress.style.setProperty('--part', `${(have / need) * 100}%`);
    const [, label] = this.progress.children;
    if (label instanceof HTMLElement) write(label, `${number(have)} / ${number(need)}`);

    const task = this.describe(lesson, move, item, touch);
    write(this.task, task);
    this.note.hidden = lesson.note === null || move.act === 'wait';
    write(this.note, lesson.note ? text(lesson.note) : '');
    // Petunjuknya menjelaskan jalan yang biasa, jadi tidak cocok selama ada jalan memutar.
    this.hint.hidden = lesson.note !== null || move.act === 'wait' || tick - this.since < IDLE_TICKS;
    write(this.hint, attribute(lesson.key, touch ? 'touch' : 'hint'));
    this.show.hidden = !('at' in move) || move.at === null;
    write(this.show, text('lesson-show'));
  }

  private describe(lesson: LessonPanel, move: Move, item: string, touch: boolean): string {
    switch (move.act) {
      case 'pick':
        return text(touch ? 'lesson-do-pick-touch' : 'lesson-do-pick');
      case 'place':
        return text(touch ? 'lesson-do-place-touch' : 'lesson-do-place');
      case 'order':
        return text(touch ? 'lesson-do-place-touch' : 'lesson-do-order');
      case 'cancel':
        return text(touch ? 'lesson-do-cancel-touch' : 'lesson-do-cancel', { item });
      case 'rival':
        return text('lesson-do-close');
      case 'army':
      case 'console':
      case 'press':
        return text('lesson-do-press', { item });
      case 'wait':
        return lesson.note ? text(lesson.note) : '';
    }
  }
}
