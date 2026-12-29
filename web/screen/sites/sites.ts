// The sites that keep the user signed in, in a display's own window of the app. Each runs behind our page (desktop/src/sites), and is seen
// through a hole that our page has where its card is. The app hears again and again which cards are where, and says how each site is. The
// hole is only open while the site is there and its card stands still: until then the card is as it is without anything on it. No React.
import type { Sites as Kept, SiteIs, SiteRefused } from "../../engine/source.ts";
import type { Reading } from "../panel/glass.ts";
import { Holes } from "./holes.ts";
import type { Input } from "./input.ts";
import { type Spot, spotOf } from "./spot.ts";

/** How often it is looked where they are, in ms. */
const LOOK = 100;
/** How often the app hears that they are still there, and how often when it isn't known yet how one is, in ms. */
const [SAYS, SOON] = [2000, 250];
/** The page as a whole can move by so many px (shift.ts), and the site goes along at once. */
const SHIFTS = 2.5;
/** How long the card says what the site didn't get, in ms. */
const TELLS = 6000;

/** Left, top, right and bottom, in px of the page. */
type Place = [number, number, number, number];
export type Placed = Spot & { at: Place };
export interface Said {
  is: SiteIs;
  refused?: SiteRefused | null;
}
/** Has the app show these and no others. Gives how each is, in that order. */
export type Send = (sites: Placed[]) => Promise<Said[]>;

interface One {
  told: (is: SiteIs, refused?: SiteRefused) => void;
  /** Where it was at the last look, and whether it was there at the one before too. */
  at?: Place;
  isStill: boolean;
  /** Where the app was told that it is. */
  put?: Place;
  is: SiteIs;
  refused?: { what: SiteRefused; until: number };
}

const placeOf = (node: Element): Place => {
  const { left, top, right, bottom } = node.getBoundingClientRect();
  return [left, top, right, bottom];
};
const far = (a: Place, b: Place) => Math.max(...a.map((side, i) => Math.abs(side - b[i])));
const isSameSize = (a: Place, b: Place) =>
  Math.abs(a[2] - a[0] - b[2] + b[0]) < 0.5 && Math.abs(a[3] - a[1] - b[3] + b[1]) < 0.5;
const isOnPage = ([left, top, right, bottom]: Place) =>
  right - left >= 1 &&
  bottom - top >= 1 &&
  left >= -8 &&
  top >= -8 &&
  right <= innerWidth + 8 &&
  bottom <= innerHeight + 8;

/** Whether its card is on its way, as when another page comes. What goes on for ever doesn't count. */
function isMoving(node: Element) {
  const all = node.closest(".card")?.getAnimations() ?? [];
  return all.some(({ playState, effect }) => {
    const { iterations = 1 } = effect?.getTiming() ?? {};
    return playState === "running" && iterations !== Number.POSITIVE_INFINITY;
  });
}

export class Sites implements Kept {
  readonly #send: Send;
  readonly #again: (site: Spot) => Promise<unknown>;
  readonly #makes: () => Input;
  readonly #holes = new Holes();
  readonly #all = new Map<HTMLElement, One>();
  readonly #sizes = new ResizeObserver(() => this.#look());
  #input: Input | undefined;
  #reading: Reading | undefined;
  #stop: (() => void) | undefined;
  #isBusy = false;
  /** Something is another way than the app was told. */
  #isNew = false;
  #said = Number.NEGATIVE_INFINITY;

  /** `makes` is only called once there is a site. */
  constructor(send: Send, again: (site: Spot) => Promise<unknown>, makes: () => Input) {
    [this.#send, this.#again, this.#makes] = [send, again, makes];
  }

  set reading(reading: Reading) {
    this.#reading = reading;
    if (this.#input) this.#input.reading = reading;
  }

  keep(node: HTMLElement, told: One["told"]): () => void {
    this.#all.set(node, { told, is: "waits", isStill: false });
    this.#sizes.observe(node);
    this.#stop ??= this.#start();
    this.#look();
    return () => {
      this.#sizes.unobserve(node);
      this.#all.delete(node);
      node.removeAttribute("data-open");
      // Before the next picture: what was behind it is hidden a moment later.
      this.#draw();
      this.#isNew = true;
      // Another card can come right away, as with another page.
      queueMicrotask(() => {
        if (this.#all.size > 0) return;
        this.#stop?.();
        this.#stop = undefined;
        void this.#say();
      });
    };
  }

  again(node: HTMLElement) {
    const spot = spotOf(node);
    if (!spot) return;
    const isAsked = () => {
      this.#isNew = true;
    };
    // An app that didn't take it still says that the site ended.
    this.#again(spot).then(isAsked, isAsked);
  }

  #start() {
    this.#input ??= this.#makes();
    if (this.#reading) this.#input.reading = this.#reading;
    const off = this.#input.on();
    const timer = setInterval(() => {
      this.#look();
      const waits = [...this.#all.values()].some(({ is }) => is === "waits");
      if (this.#isNew || performance.now() - this.#said >= (waits ? SOON : SAYS)) void this.#say();
    }, LOOK);
    return () => {
      clearInterval(timer);
      off();
    };
  }

  #look() {
    const now = performance.now();
    for (const [node, one] of this.#all) {
      const at = placeOf(node);
      const isNear = one.at !== undefined && far(one.at, at) <= SHIFTS && isSameSize(one.at, at);
      one.isStill = isNear && !isMoving(node) && isOnPage(at);
      one.at = at;
      if (one.isStill && (!one.put || far(one.put, at) > 0)) this.#isNew = true;
      if (one.refused && one.refused.until <= now) {
        one.refused = undefined;
        one.told(one.is);
      }
    }
    this.#draw();
  }

  /** Opens and closes the holes, as each site is now. */
  #draw() {
    const isOpen = ({ is, isStill, at, put }: One) =>
      is === "there" &&
      isStill &&
      at !== undefined &&
      put !== undefined &&
      far(at, put) <= SHIFTS &&
      isSameSize(at, put);
    const open = [...this.#all].filter(([, one]) => isOpen(one)).map(([node]) => node);
    for (const node of this.#all.keys()) node.toggleAttribute("data-open", open.includes(node));
    this.#holes.show(open);
  }

  /** One at a time: the app has to hear the last of them last. */
  async #say() {
    if (this.#isBusy) return;
    [this.#isBusy, this.#isNew, this.#said] = [true, false, performance.now()];
    const placed: { one: One; at: Place; spot: Spot }[] = [];
    for (const [node, one] of this.#all) {
      const spot = spotOf(node);
      // One on its way stays where it was, and nobody sees it there.
      const at = one.isStill ? one.at : one.put;
      if (spot && at) placed.push({ one, at, spot });
    }
    const said = await this.#send(placed.map(({ at, spot }) => ({ ...spot, at }))).catch(() => undefined);
    this.#isBusy = false;
    placed.forEach(({ one, at }, i) => {
      // Without an answer nobody knows, and it is asked again soon.
      const { is, refused } = said?.[i] ?? { is: "waits" as const };
      one.put = said ? at : undefined;
      if (refused) one.refused = { what: refused, until: performance.now() + TELLS };
      if (is === one.is && !refused) return;
      one.is = is;
      one.told(is, one.refused?.what);
    });
    this.#draw();
    // The last one went while the app was asked, and nobody looks any more.
    if (this.#all.size === 0 && this.#isNew) void this.#say();
  }
}
