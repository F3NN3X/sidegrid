// What lies over a page because somebody opened it, or because a rule of a widget did: one thing at a time, for the whole stage.
import type { MoreKeys, WireLiveAsk } from "../../formats/types";
import type { Fingers } from "../actions/fingers";
import type { Deed } from "../actions/key";
import type { Scope } from "../scope";
import type { Search } from "../source";

/** More keys to choose from, with the title of the one that opened them, or a request of an agent. `asked`: how the one key goes on, when that
 * it needs a second touch was known only once it was sent. `searches`: the search in Spotify. */
export type Panel =
  | { keys: MoreKeys["keys"]; scope: Scope; title?: string; asked?: Partial<Deed> }
  | { ask: string }
  | { searches: Search; scope: Scope; View: Awaited<ReturnType<Search["panel"]>> };

/** Milliseconds in which a rule doesn't open the same item again, and in which none opens anything after a touch. */
const [ONCE, TOUCHED] = [300_000, 10_000];

export class Opened {
  readonly #fingers: Fingers;
  readonly #listeners = new Set<() => void>();
  /** How to close what is open. */
  #close: (() => void) | undefined;
  /** When a rule opened each item, by its card, the rule and the item. */
  readonly #recently = new Map<string, number>();
  panel: Panel | undefined;
  /** Another number each time all that was open went: what is still on its way then opens no more. */
  closed = 0;
  /** Where a panel lies: over the page and under an alert. */
  host: HTMLElement | null = null;
  asks: readonly WireLiveAsk[] = [];

  constructor(fingers: Fingers) {
    this.#fingers = fingers;
  }

  /** Says that this is open now, and closes what was. Returns how to say that it is not. */
  take(close: () => void): () => void {
    const before = this.#close;
    this.#close = close;
    before?.();
    return () => {
      if (this.#close === close) this.#close = undefined;
    };
  }

  show(panel: Panel) {
    const free = this.take(() => {
      free();
      this.#put(undefined);
    });
    this.#put(panel);
  }

  get isOpen() {
    return this.#close !== undefined;
  }

  /** Closes a panel. */
  hide = () => {
    if (this.panel) this.close();
  };

  /** Another page is shown. */
  close() {
    this.closed++;
    this.#close?.();
  }

  /** The display dims: whoever typed on it is gone, and so is what they typed. */
  leave() {
    this.closed++;
    if (this.panel && "searches" in this.panel) this.close();
  }

  #put(panel: Panel | undefined) {
    if (panel === this.panel) return;
    this.panel = panel;
    this.#say();
  }

  put(asks: readonly WireLiveAsk[]) {
    if (asks === this.asks) return;
    this.asks = asks;
    const { panel } = this;
    // Somebody answered it elsewhere.
    if (panel && "ask" in panel && !asks.some(({ id }) => id === panel.ask)) this.hide();
    this.#say();
  }

  /** Whether a rule may open this now: nothing else is open, nobody touches, and it wasn't opened a moment ago. */
  mayOpen(what: string, now: number): boolean {
    for (const [one, at] of this.#recently) if (now - at >= ONCE) this.#recently.delete(one);
    if (this.#close || this.#fingers.isDown || now - this.#fingers.last < TOUCHED || this.#recently.has(what))
      return false;
    this.#recently.set(what, now);
    return true;
  }

  listen = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };
  #say() {
    for (const listener of [...this.#listeners]) listener();
  }
}
