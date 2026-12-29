// The card that fills the display, if one does: one at a time, for the whole stage. It is only drawn larger, and never built again for it, so
// a web page or a video on it goes on.
import type { Went } from "../source";

/** `of` is the page it is on. After `minutes` without a touch it goes back by itself: 0 is never. */
interface Grown {
  id: string;
  minutes: number;
  of: string;
}

export class Wide {
  #now: Grown | undefined;
  readonly #listeners = new Set<() => void>();
  /** The page that is shown, and its cards that can fill the display. */
  on: { of: string; ids: ReadonlySet<string> } = { of: "", ids: new Set() };

  get now() {
    return this.#now;
  }

  /** Has the card fill the display, or go back when it does. */
  turn(id: string, minutes: number): Went {
    const { of, ids } = this.on;
    if (this.#now?.id === id && this.#now.of === of) this.close();
    else if (!ids.has(id)) return { isDone: false, why: "Only a card on a page can fill the display." };
    else this.#put({ id, minutes, of });
    return { isDone: true };
  }

  close = () => this.#put(undefined);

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
