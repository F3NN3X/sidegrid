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
/** How long a page that was asked for is waited for, in ms. */
const COMES = 2000;

/** What is shown: the name of the screen and the page, its cards that can fill the display, and those of them that are on every page. */
interface Shown {
  screen?: string;
  page?: string;
  ids: ReadonlySet<string>;
  pinned: ReadonlySet<string>;
}

/** A screen and a page of it that were asked for, or only one of them. */
export interface To {
  screen?: string;
  page?: string;
}

export class Wide {
  #now: Grown | undefined;
  #turned = Number.NEGATIVE_INFINITY;
  readonly #listeners = new Set<() => void>();
  readonly #waiting = new Set<() => void>();
  #on: Shown = { ids: new Set(), pinned: new Set() };

  set on(on: Shown) {
    this.#on = on;
    for (const look of [...this.#waiting]) look();
  }

  /** The page that is shown. */
  get of() {
    return `${this.#on.screen} ${this.#on.page}`;
  }

  /**
   * Until that is shown, which was asked for: it can come before the answer to that, or after it. False: it didn't in time.
   */
  comes({ screen, page }: To): Promise<boolean> {
    const isThere = () =>
      (screen === undefined || this.#on.screen === screen) && (page === undefined || this.#on.page === page);
    if (isThere()) return Promise.resolve(true);
    return new Promise((done) => {
      const end = (hasCome: boolean) => {
        clearTimeout(timer);
        this.#waiting.delete(look);
        done(hasCome);
      };
      const look = () => isThere() && end(true);
      const timer = setTimeout(() => end(false), COMES);
      this.#waiting.add(look);
    });
  }

  get now() {
    return this.#now;
  }

  /**
   * Has the card fill the display, or go back when it does: by a tap, of which the second of two does nothing. `from` is the page that was
   * touched: on another one only what is pinned on this screen is still the same card.
   */
  turn(id: string, minutes: number, from = this.of): Went {
    const { of } = this;
    const { screen, ids, pinned } = this.#on;
    const isSame = from === of || (pinned.has(id) && from.startsWith(`${screen} `));
    if (this.#isTwice) return { isDone: true };
    if (this.#now?.id === id && this.#now.of === of) this.#put(undefined);
    else if (!isSame) return { isDone: false, why: "This card isn't on the page that is open now." };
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
