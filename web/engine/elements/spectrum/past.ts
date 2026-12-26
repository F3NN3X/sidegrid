// How loud it was in the last seconds, for the drawing that runs to the left. Pure: whoever draws says what time it is.

/** So many ms are between two of its moments: as often as readings come. */
export const STEP = 50;
/** After so many ms without being drawn nobody knows what was in between. */
const LOST = 1000;
/** The most moments it is asked for. */
const MOST = 200;

/** How loud all of them are together, from 0 to 1. The loud ones count for more, as they do to the ear. */
const loudness = (levels: number[]) =>
  Math.sqrt(levels.reduce((sum, level) => sum + level * level, 0) / Math.max(levels.length, 1));

export class Past {
  readonly #kept = new Float32Array(MOST);
  /** Where the next one goes. */
  #next = 0;
  #at: number | undefined;
  /** The last one, and how many like it there were in a row: silence, or a reading that nothing came after. */
  #last = 0;
  #same = MOST;

  #keep(level: number) {
    this.#kept[this.#next] = level;
    this.#next = (this.#next + 1) % MOST;
    this.#same = level === this.#last ? Math.min(this.#same + 1, MOST) : 1;
    this.#last = level;
  }

  /** Goes on to `now`, with how loud it is. Gives whether something still runs through `count` moments. */
  on(now: number, levels: number[], count: number): boolean {
    const level = loudness(levels);
    // Once all it shows is alike nothing is seen to run, and it begins again only with another reading.
    const isAtRest = this.#at === undefined || this.#same >= count;
    if (isAtRest && level === this.#last) return false;
    const since = now - (this.#at ?? now);
    const isLost = !isAtRest && since > LOST;
    const steps = isAtRest ? 1 : Math.floor(since / STEP);
    for (let i = Math.min(steps, MOST); i > 0; i--) this.#keep(isLost && i > 1 ? 0 : level);
    // What is left over counts for the next, so that it runs evenly.
    if (isAtRest) this.#at = now;
    else if (steps > 0) this.#at = now - (since % STEP);
    return this.#same < count;
  }

  /** The last `count` moments, the latest at the end, none lower than `least`. */
  into(shown: number[], count: number, least: number) {
    shown.length = count;
    for (let i = 0; i < count; i++) shown[i] = Math.max(this.#kept[(this.#next - count + i + MOST) % MOST], least);
  }
}
