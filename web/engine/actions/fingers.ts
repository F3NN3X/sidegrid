// The one owner of the pointer on a stage. Everything that can be touched says so here, and is told when a finger comes down on it, moves
// and goes. Enter and the space bar are a finger too. Whatever ends a press early (the link, another page, a dark display, the browser)
// ends it in one place, so nothing stays down. No React.
import { mark } from "../write";
import { type Gesture, USUAL } from "./strokes";

/** The least an area for a finger is, in px. */
const FINGER = 40;

export interface Point {
  x: number;
  y: number;
}

/**
 * How a press ends. up: the finger was taken off where it came down. away: it moved off, or the browser took it. lost: what it stood on
 * went, and `say` is why, for whoever still has a finger there.
 */
export type End = "up" | "away" | "lost";

/** What goes on as long as a finger is there. */
export interface Press {
  /** Something is done already, or is being dragged: this finger turns no page any more. */
  isUsed(): boolean;
  /** Only what is dragged goes on when the finger moves. False: that finger isn't for this. */
  move?(at: Point): boolean;
  end(how: End, say?: string): void;
}

export interface Touched {
  /** `isTyped`: with a key of the keyboard, which is nowhere. Undefined: nothing can be done with it now. */
  start(at: Point, isTyped: boolean): Press | undefined;
}

/** What a finger does that swipes from here. */
export interface Swiped {
  /** Not now: then it is for what this is in, or for the display. */
  isOn(): boolean;
  /** 1 is on, to the left. */
  run(by: 1 | -1): void;
}

/** What lies over the stage and only takes a hold: everything else a finger does there is for what is under it. */
export interface Hold {
  /** How long it takes, in ms. */
  lasts: number;
  begin(): void;
  /** It went, moved, or did something else before that. */
  leave(): void;
  run(): void;
}
/** Whoever has something there says so in this. */
export interface Holds {
  at?(point: Point): Hold | undefined;
}

/** Runs it when a finger was there for so many ms. Gives how to let that be. */
export type After = (ms: number, run: () => void) => () => void;
const byPage: After = (ms, run) => {
  const timer = setTimeout(run, ms);
  return () => clearTimeout(timer);
};
/**
 * For a finger that comes down with this event: how long it is there is known by another clock than the page's. On a busy page a timer can
 * run out before it is heard that the finger went long ago.
 */
export const clocks = new WeakMap<Event, After>();

interface Down {
  node: Element;
  press: Press;
  from: Point;
}

const isKey = ({ key }: KeyboardEvent) => key === "Enter" || key === " ";
/** The keyboard, among the numbers of the fingers. */
const TYPED = -1;

/** What of a node can be seen: a row can be scrolled out of its list. */
function seen(node: Element) {
  let { left, top, right, bottom } = node.getBoundingClientRect();
  for (let on = node; on.parentElement && !on.matches(".card"); ) {
    on = on.parentElement;
    if (getComputedStyle(on).overflow === "visible") continue;
    const box = on.getBoundingClientRect();
    [left, top] = [Math.max(left, box.left), Math.max(top, box.top)];
    [right, bottom] = [Math.min(right, box.right), Math.min(bottom, box.bottom)];
  }
  return { left, top, width: right - left, height: bottom - top };
}

/** How far a point is from the area a finger needs on a node, or undefined when it is outside. */
function off(node: Element, { x, y }: Point): number | undefined {
  const { left, top, width, height } = seen(node);
  const [far, down] = [Math.abs(x - left - width / 2), Math.abs(y - top - height / 2)];
  const isIn = width > 0 && height > 0 && far <= Math.max(width, FINGER) / 2 && down <= Math.max(height, FINGER) / 2;
  return isIn ? Math.hypot(Math.max(far - width / 2, 0), Math.max(down - height / 2, 0)) : undefined;
}

export class Fingers {
  readonly #all = new Map<Element, Touched>();
  readonly #down = new Map<number, Down>();
  /** All that are there, also those that are on nothing. */
  readonly #there = new Set<number>();
  /** The fingers that did something, until all have heard that they went: also those whose press is over. */
  readonly #used = new Set<number>();
  readonly #swiped = new Map<Element, Swiped>();
  #held: { id: number; from: Point; hold: Hold; since: number; leave: () => void } | undefined;
  holds: Holds = {};
  /** Does what several fingers are for on this display. False: nothing. */
  does: ((gesture: Gesture) => boolean) | undefined;
  readonly #heard = new Set<(path: EventTarget[]) => void>();
  /** What is dragged to now, by the places of the values: `placeOf` in names.ts. */
  readonly dragged = new Map<string, number>();
  /** Where what a key has to say is written: over everything on the page. */
  layer: HTMLElement | null = null;
  /** How they are read on this display. */
  tuning = USUAL;
  /** For the finger that comes down now: what is to be done when it was there for a while. */
  after = byPage;
  /** When the finger came that comes down now, by the clock of its events. */
  came = Number.NEGATIVE_INFINITY;
  /** When the last one was let go, by the same clock. */
  went = Number.NEGATIVE_INFINITY;
  /** When it was touched last, by the page's own clock. */
  last = Number.NEGATIVE_INFINITY;
  /** Nobody can press anything now. A finger that comes down does nothing at all, also when that is over before it goes. */
  isShut = false;

  /** From here on this can be touched. Returns how to let it go. */
  add(node: Element, touched: Touched): () => void {
    this.#all.set(node, touched);
    return () => {
      if (this.#all.get(node) !== touched) return;
      this.#all.delete(node);
      for (const [id, one] of [...this.#down]) if (one.node === node) this.#end(id, "lost");
    };
  }

  /** From here on a swipe that begins on this is its own. Returns how to let it go. */
  swipes(node: Element, swiped: Swiped): () => void {
    this.#swiped.set(node, swiped);
    return () => {
      if (this.#swiped.get(node) === swiped) this.#swiped.delete(node);
    };
  }

  /** Whose a swipe is that begins there: the innermost there is. Undefined: the display's. */
  swiped(on: Element | undefined): Swiped | undefined {
    for (let node: Element | null | undefined = on; node; node = node.parentElement) {
      const swiped = this.#swiped.get(node);
      if (swiped?.isOn()) return swiped;
    }
    return undefined;
  }

  /** Calls it with where, for each touch. */
  hear(heard: (path: EventTarget[]) => void): () => void {
    this.#heard.add(heard);
    return () => this.#heard.delete(heard);
  }

  /** Whether a finger is on anything now. */
  get isDown() {
    return this.#down.size > 0;
  }

  /** Whether this finger did something already, so that it turns no page. */
  isUsed = (id: number) => this.#used.has(id) || (this.#down.get(id)?.press.isUsed() ?? false);

  /** Whether what lies over the stage takes the hold of the finger that comes down now: then resting there does nothing under it. */
  get isHoldTaken() {
    return this.#held !== undefined;
  }

  #hold(id: number, from: Point, since: number) {
    const hold = this.holds.at?.(from);
    if (!hold) return;
    const leave = this.after(hold.lasts, () => {
      this.#held = undefined;
      if (this.#down.get(id)?.press.isUsed()) return hold.leave();
      this.#end(id, "away");
      this.#used.add(id);
      hold.run();
    });
    this.#held = { id, from, hold, since, leave };
    hold.begin();
  }

  #leave() {
    this.#held?.leave();
    this.#held?.hold.leave();
    this.#held = undefined;
  }

  /** Ends every press there is. */
  letGo(say?: string) {
    this.#leave();
    for (const id of [...this.#down.keys()]) this.#end(id, "lost", say);
  }

  /** What came over the page wasn't meant: each finger that is there does nothing any more, and turns no page. */
  drop() {
    this.letGo();
    this.#there.forEach(this.spend);
  }

  /** This finger does nothing, and turns no page. */
  spend = (id: number) => {
    this.#used.add(id);
  };

  #end(id: number, how: End, say?: string) {
    const one = this.#down.get(id);
    this.#down.delete(id);
    if (!one) return;
    one.press.end(how, say);
    if (one.press.isUsed()) this.#used.add(id);
  }

  /** What is meant by a touch there: the innermost it is on, or what is so small that its area reaches out of it. */
  #at(path: EventTarget[], point?: Point): [Element, Touched] | undefined {
    const node = path.find((one): one is Element => this.#all.has(one as Element));
    let found = node;
    if (point) {
      // Only within what it is on: what lies beside it, or over it, was not meant.
      const inside =
        node ?? (path.find((one) => one instanceof Element && one.matches(".card")) as Element | undefined);
      let least = Number.POSITIVE_INFINITY;
      for (const one of inside ? this.#all.keys() : []) {
        if (one === node || !inside?.contains(one) || one.closest("[inert]")) continue;
        const far = off(one, point);
        if (far === undefined || far >= least) continue;
        [least, found] = [far, one];
      }
    }
    const touched = found && this.#all.get(found);
    return found && touched && [found, touched];
  }

  #start(id: number, event: Event, from: Point, isTyped: boolean) {
    const path = event.composedPath();
    this.last = performance.now();
    this.came = event.timeStamp;
    this.after = clocks.get(event) ?? byPage;
    this.#used.delete(id);
    if (!isTyped) this.#there.add(id);
    if (this.isShut) return void this.#used.add(id);
    for (const heard of this.#heard) heard(path);
    // Another finger, and it is no hold any more.
    this.#leave();
    // What is over the page has the finger to itself.
    const isOver = path.some((one) => one instanceof Element && one.matches(".panel"));
    if (!isTyped && !isOver) this.#hold(id, from, event.timeStamp);
    const at = this.#at(path, isTyped ? undefined : from);
    // A second finger on the same key changes nothing.
    if (!at || [...this.#down.values()].some(({ node }) => node === at[0])) return;
    const press = at[1].start(from, isTyped);
    if (press) this.#down.set(id, { node: at[0], press, from });
  }

  #move(id: number, at: Point) {
    const isNear = (from: Point) => Math.hypot(at.x - from.x, at.y - from.y) <= this.tuning.slop;
    if (this.#held?.id === id && !isNear(this.#held.from)) this.#leave();
    const one = this.#down.get(id);
    if (!one) return;
    const isIn = one.press.move ? one.press.move(at) : isNear(one.from);
    if (!isIn) this.#end(id, "away");
  }

  /** Listens to all there is on this host. Returns how to stop. */
  on(host: Element): () => void {
    const stop = new AbortController();
    const { signal } = stop;
    const listen = <E extends Event>(target: EventTarget, name: string, run: (event: E) => void, capture = false) =>
      target.addEventListener(name, run as EventListener, { signal, capture });
    const of = ({ clientX: x, clientY: y }: PointerEvent): Point => ({ x, y });
    listen<PointerEvent>(host, "pointerdown", (event) => {
      if (event.button !== 0) return;
      this.#start(event.pointerId, event, of(event), false);
    });
    // On the window: what the finger came down on can be gone by now, and a mouse can leave the page.
    listen<PointerEvent>(window, "pointermove", (event) => this.#move(event.pointerId, of(event)), true);
    listen<PointerEvent>(
      window,
      "pointerup",
      (event) => {
        this.went = event.timeStamp;
        this.#move(event.pointerId, of(event));
        const held = this.#held?.id === event.pointerId ? this.#held : undefined;
        if (held) this.#leave();
        // Whoever held it as long as a hold is didn't mean a tap under it. What was moved there already stays as it is.
        const isLong = held && !this.isUsed(held.id) && event.timeStamp - held.since >= this.tuning.hold;
        this.#end(event.pointerId, isLong ? "away" : "up");
      },
      true,
    );
    const cancelled = ({ pointerId }: PointerEvent) => {
      if (this.#held?.id === pointerId) this.#leave();
      this.#end(pointerId, "away");
    };
    listen<PointerEvent>(window, "pointercancel", cancelled, true);
    // Last of all: by now whoever turns pages has asked.
    for (const name of ["pointerup", "pointercancel"])
      listen<PointerEvent>(window, name, ({ pointerId }) => {
        this.#used.delete(pointerId);
        this.#there.delete(pointerId);
      });
    listen<KeyboardEvent>(host, "keydown", (event) => {
      const path = event.composedPath();
      if (!isKey(event) || !path.some((one) => this.#all.has(one as Element))) return;
      event.preventDefault();
      if (!event.repeat && !this.#down.has(TYPED)) this.#start(TYPED, event, { x: 0, y: 0 }, true);
    });
    listen<KeyboardEvent>(
      window,
      "keyup",
      (event) => {
        if (!isKey(event) || !this.#down.has(TYPED)) return;
        event.preventDefault();
        this.went = event.timeStamp;
        this.#end(TYPED, "up");
      },
      true,
    );
    // Whoever goes elsewhere with the keyboard takes that finger along.
    listen(host, "focusout", () => this.#end(TYPED, "away"));
    listen(window, "blur", () => this.#end(TYPED, "away"));
    // A screen reader only clicks, and has no finger.
    listen<MouseEvent>(host, "click", (event) => {
      if (event.detail !== 0 || this.isShut) return;
      const at = this.#at(event.composedPath());
      this.last = performance.now();
      this.after = byPage;
      [this.came, this.went] = [event.timeStamp, event.timeStamp];
      at?.[1].start({ x: 0, y: 0 }, true)?.end("up");
    });
    // A finger that is held would open the browser's own menu, and be taken away.
    listen(host, "contextmenu", (event) => {
      // Where somebody types, that menu is how they paste.
      if (event.composedPath().some((one) => one instanceof HTMLInputElement)) return;
      if (this.isDown || this.#used.size > 0 || performance.now() - this.last < 1000) event.preventDefault();
    });
    listen(document, "visibilitychange", () => document.hidden && this.letGo());
    return () => {
      stop.abort();
      this.letGo();
    };
  }
}

/** Shows that a finger is on it, for the theme on the part it is. */
export function pressed(node: Element, isPressed: boolean) {
  mark(node, "data-pressed", isPressed ? "" : undefined);
  const part = node.matches("[data-part]") ? undefined : node.closest("[data-part]:not(.card)");
  if (part) mark(part, "data-pressed", isPressed ? "" : undefined);
}
