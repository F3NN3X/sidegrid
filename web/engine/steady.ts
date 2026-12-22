// What something means decides colours, drawings and what is there at all, so it changes no more than three times a second: more would
// flash. Numbers, and how full something is, go on as they come.

const [MOST, SECOND] = [3, 1000];

/** One thing that means something, as it is shown. */
export class Steady<T> {
  readonly #again: () => void;
  #now: T | undefined;
  /** When it was another one the last times, the first of them first. */
  #changes: number[] = [];
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** `again` is called when it can be another one, and somebody said so before. */
  constructor(again: () => void) {
    this.#again = again;
  }

  /** What to show when it is `next`: that, or for a moment still the one before. */
  take(next: T): T {
    const at = performance.now();
    const isOther = this.#changes.length === 0 || next !== this.#now;
    const left = this.#changes.length < MOST ? 0 : this.#changes[0] + SECOND - at;
    if (isOther && left > 0) {
      this.#timer ??= setTimeout(() => {
        this.#timer = undefined;
        this.#again();
      }, left);
      return this.#now as T;
    }
    clearTimeout(this.#timer);
    this.#timer = undefined;
    if (isOther) {
      this.#now = next;
      this.#changes = [...this.#changes, at].slice(-MOST);
    }
    return next;
  }
}
