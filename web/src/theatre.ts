// Kendali tonton ulang (`TEK-18`): putar, lompat, kecepatan, dan sudut pandang.
import { button, make, redraw, write } from './dom';
import type { FromWorker, RecordInfo } from './generated/messages';
import { clock, text } from './i18n';
import { playerName } from './players';

export type Playback = Extract<FromWorker, { type: 'playback' }>;

const SPEEDS = [1, 2, 4, 8] as const;

export class Theatre {
  readonly root = make('section', 'panel theatre');
  private readonly play = button('primary', () => this.actions.togglePause());
  private readonly slider = make('input');
  private readonly time = make('span', 'theatre-time');
  private readonly speeds = make('div', 'options');
  private readonly view = make('select');
  private readonly note = make('p', 'status');
  private info: RecordInfo | undefined;
  private last: Playback | undefined;
  private paused = false;
  private speed = 1;
  /** Penunjuknya sedang digeser, jadi tidak boleh ditarik kembali oleh laganya. */
  private dragging = false;

  constructor(private readonly actions: {
    togglePause(): void;
    seek(tick: number): void;
    setSpeed(speed: number): void;
    watchAs(player: number | undefined): void;
  }) {
    this.slider.type = 'range';
    this.slider.addEventListener('input', () => {
      this.dragging = true;
      this.showTime(Number(this.slider.value));
    });
    this.slider.addEventListener('change', () => {
      this.dragging = false;
      this.actions.seek(Number(this.slider.value));
    });
    this.view.addEventListener('change', () => {
      this.actions.watchAs(this.view.value === '' ? undefined : Number(this.view.value));
    });
    this.note.setAttribute('role', 'status');
    this.root.append(
      make('div', 'theatre-row', this.play, this.slider, this.time),
      make('div', 'theatre-row', this.speeds, this.view), this.note,
    );
    this.reset(undefined);
  }

  reset(info: RecordInfo | undefined): void {
    this.root.hidden = info === undefined;
    // Sudut pandang dari rekaman sebelumnya tidak ikut terbawa.
    this.view.replaceChildren();
    [this.info, this.last, this.paused, this.speed, this.dragging] = [info, undefined, false, 1, false];
    this.translate();
  }

  setPaused(paused: boolean): void {
    this.paused = paused;
    write(this.play, text(paused ? 'replay-play' : 'bar-pause'));
  }

  show(playback: Playback): void {
    this.last = playback;
    const { tick, ticks, seeking, astray } = playback;
    this.slider.max = String(ticks);
    this.slider.step = '10';
    if (!this.dragging && !seeking) {
      this.slider.value = String(tick);
      this.showTime(tick);
    }
    const key = seeking ? 'replay-seeking' : astray ? 'replay-astray' : tick >= ticks ? 'replay-over' : undefined;
    write(this.note, key ? text(key, { time: clock(tick / 10) }) : '');
    this.note.hidden = key === undefined;
  }

  private showTime(tick: number): void {
    write(this.time, `${clock(tick / 10)} / ${clock((this.last?.ticks ?? this.info?.ticks ?? 0) / 10)}`);
    this.slider.setAttribute('aria-valuetext', this.time.textContent ?? '');
  }

  translate(): void {
    this.slider.setAttribute('aria-label', text('replay-place'));
    this.view.setAttribute('aria-label', text('replay-view'));
    this.setPaused(this.paused);
    redraw(this.speeds, ...SPEEDS.map((speed) => {
      const element = button('option', () => {
        this.speed = speed;
        this.actions.setSpeed(speed);
        this.translate();
      }, `${speed}×`);
      element.setAttribute('aria-pressed', String(speed === this.speed));
      element.setAttribute('aria-label', text('replay-speed', { speed }));
      return element;
    }));
    const { info } = this;
    if (!info) return;
    const chosen = this.view.options.length > 0 ? this.view.value : String(info.player);
    this.view.replaceChildren(
      ...info.nations.map((_, player) => new Option(text('replay-seat', { player: playerName(player) }), String(player))),
      new Option(text('replay-everyone'), ''),
    );
    this.view.value = chosen;
    if (this.last) this.show(this.last);
  }
}
