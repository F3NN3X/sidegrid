// How something that shows sound moves between the readings, which come 20 times a second. Pure: whoever draws says what time it is.
import { frameTime, nextFrame } from "../../frames";

/** Seconds. A rise or a fall of 0 is at once, and without a hold there is no mark of the loudest. */
export interface Moves {
  rise: number;
  fall: number;
  hold: number;
  /** The mark doesn't fall once it does, but goes at once. */
  drops?: boolean;
}

/** How much of the whole a mark falls in a second once it does, and how near is there. */
const [FALL, NEAR] = [0.5, 0.002];

/** How loud a share of a meter is as an amplitude, and back. One that goes over 60 dB has 3 tens: its lowest is a thousandth, silence. */
const amplitude = (share: number, tens: number) => (share <= 0 ? 0 : 10 ** (tens * (share - 1)));
const shareOf = (loud: number, tens: number) => (loud <= 10 ** -tens ? 0 : 1 + Math.log10(loud) / tens);

/** One level that follows the sound, and the mark of where it was highest. Both are shares, from 0 to 1. */
export class Follower {
  level = 0;
  mark = 0;
  #wanted = 0;
  /** When it was last looked at. Undefined: nothing was read yet, and the first reading is there at once. */
  #at: number | undefined;
  /** When it was last as high as the mark. */
  #there = 0;
  readonly #isLoudness: boolean;
  /** How many powers of ten of an amplitude its shares go over. */
  #tens = 3;

  /** `isLoudness`: it moves as the sound itself does, so that it falls evenly in dB. */
  constructor(isLoudness = false) {
    this.#isLoudness = isLoudness;
  }

  /** Its shares are of other dB from now on: it goes on from what is read next. */
  begin(floor: number) {
    this.#tens = -floor / 20;
    this.#at = undefined;
    this.mark = 0;
  }

  /** What was read. The same again changes nothing. */
  tell(wanted: number, now: number) {
    if (this.#at === undefined) {
      this.level = wanted;
      this.#at = now;
    } else if (wanted !== this.#wanted && this.level === this.#wanted) {
      // It rested until now, so it begins to move only now, and was there until now.
      this.#at = now;
      if (this.level >= this.mark) this.#there = now;
    }
    this.#wanted = wanted;
  }

  /** Moves on to `now`. Gives in how many ms there is something to draw again: 0 is the next frame, and undefined never. */
  step(now: number, { rise, fall, hold, drops }: Moves): number | undefined {
    const seconds = Math.max(now - (this.#at ?? now), 0) / 1000;
    const took = this.#wanted > this.level ? rise : fall;
    if (took <= 0) this.level = this.#wanted;
    else {
      const by = 1 - Math.exp(-seconds / took);
      const on = (from: number, to: number) => from + (to - from) * by;
      this.level = this.#isLoudness
        ? shareOf(on(amplitude(this.level, this.#tens), amplitude(this.#wanted, this.#tens)), this.#tens)
        : on(this.level, this.#wanted);
      if (Math.abs(this.level - this.#wanted) < NEAR) this.level = this.#wanted;
    }
    const isMoving = this.level !== this.#wanted;
    const until = this.#there + hold * 1000;
    const since = Math.max(this.#at ?? now, until);
    this.#at = now;
    if (hold <= 0 || this.level >= this.mark) {
      this.mark = this.level;
      this.#there = now;
      return isMoving ? 0 : undefined;
    }
    if (drops && now >= until) this.mark = this.level;
    else if (now > until) this.mark = Math.max(this.mark - ((now - since) / 1000) * FALL, this.level);
    if (isMoving || now >= until) return isMoving || this.mark > this.level ? 0 : undefined;
    return until - now;
  }
}

/** The soonest of these. */
export const soonest = (all: (number | undefined)[]): number | undefined =>
  all.reduce((a, b) => (a === undefined ? b : b === undefined ? a : Math.min(a, b)), undefined);

/**
 * Fewer ms than this after the last drawing there is nothing new to see, on a display that is faster than 60 Hz. It is a little less than
 * the 13.3 to 13.9 ms of one frame at 72 and 75 Hz and of two at 144 Hz, which would be missed by a hair otherwise.
 */
export const FRAME = 12;

/** Draws when it is told to, and goes on by itself only as long as `draw` says that something still moves. */
export class Drawing {
  readonly #draw: (now: number) => number | undefined;
  /** Calls off the next one. */
  #next: (() => void) | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #last = 0;
  /** So many ms are between two drawings of something that moves. */
  least: number;

  constructor(draw: (now: number) => number | undefined, least = FRAME) {
    this.#draw = draw;
    this.least = least;
  }

  /** Something is another. What is moving already takes it with its next frame. */
  wake() {
    if (this.#next) return;
    if (frameTime() > 0) this.#ask();
    else this.now();
  }

  now = () => {
    this.close();
    this.#last = performance.now();
    const next = this.#draw(this.#last);
    if (next === 0) this.#ask();
    else if (next !== undefined) this.#timer = setTimeout(() => this.wake(), next);
  };

  #ask() {
    this.#next = nextFrame(() => {
      if (performance.now() - this.#last < this.least) this.#ask();
      else this.now();
    });
  }

  close() {
    this.#next?.();
    clearTimeout(this.#timer);
    this.#next = undefined;
  }
}
