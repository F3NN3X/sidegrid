// The card that fills the display, if one does: one at a time, for the whole stage. It is only drawn larger, and never built again for it, so
// a web page or a video on it goes on.
import type { Went } from "../source";

/** `of` is the page it is on. After `minutes` without a touch it goes back by itself: 0 is never. */
interface Grown {
  id: string;
  minutes: number;
  of: string;
}

/** A second tap this soon, in ms, belongs to the first: the button that opens can lie where the one that closes is then. */
const TWICE = 500;

export class Wide {
  #now: Grown | undefined;
  #turned = Number.NEGATIVE_INFINITY;
  readonly #listeners = new Set<() => void>();
  /** The page that is shown, and its cards that can fill the display. */
  on: { of: string; ids: ReadonlySet<string> } = { of: "", ids: new Set() };

  get now() {
    return this.#now;
  }

  /** Has the card fill the display, or go back when it does: by a tap, of which the second of two does nothing. */
  turn(id: string, minutes: number): Went {
    const { of, ids } = this.on;
    if (this.#isTwice) return { isDone: true };
    if (this.#now?.id === id && this.#now.of === of) this.#put(undefined);
    else if (!ids.has(id)) return { isDone: false, why: "Only a card on a page can fill the display." };
    else this.#put({ id, minutes, of });
    this.#turned = performance.now();
    return { isDone: true };
  }

  /** The way back by a tap. */
  back() {
    if (this.#isTwice) return;
    this.#put(undefined);
    this.#turned = performance.now();
  }

  /** By anything else. The next tap is one of its own then. */
  close = () => {
    this.#turned = Number.NEGATIVE_INFINITY;
    this.#put(undefined);
  };

  get #isTwice() {
    return performance.now() - this.#turned < TWICE;
  }

  #put(now: Grown | undefined) {
    if (now === this.#now) return;
    this.#now = now;
    for (const listener of [...this.#listeners]) listener();
  }

  listen = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };
}
