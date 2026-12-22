// The one owner of the pointer on a stage. Everything that can be touched says so here, and is told when a finger comes down on it, moves
// and goes. Enter and the space bar are a finger too. Whatever ends a press early (the link, another page, a dark display, the browser)
// ends it in one place, so nothing stays down. No React.
import { mark } from "../write";

/** How far a finger may move and still be a tap, and the least an area for one is, in px. */
export const SLOP = 12;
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
  /** The fingers that did something, until all have heard that they went: also those whose press is over. */
  readonly #used = new Set<number>();
  readonly #swiped = new Map<Element, Swiped>();
  readonly #heard = new Set<(path: EventTarget[]) => void>();
  /** Where what a key has to say is written: over everything on the page. */
  layer: HTMLElement | null = null;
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

  /** Ends every press there is. */
  letGo(say?: string) {
    for (const id of [...this.#down.keys()]) this.#end(id, "lost", say);
  }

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

  #start(id: number, path: EventTarget[], from: Point, isTyped: boolean) {
    this.last = performance.now();
    this.#used.delete(id);
    if (this.isShut) return void this.#used.add(id);
    for (const heard of this.#heard) heard(path);
    const at = this.#at(path, isTyped ? undefined : from);
    // A second finger on the same key changes nothing.
    if (!at || [...this.#down.values()].some(({ node }) => node === at[0])) return;
    const press = at[1].start(from, isTyped);
    if (press) this.#down.set(id, { node: at[0], press, from });
  }

  #move(id: number, at: Point) {
    const one = this.#down.get(id);
    if (!one) return;
    const isIn = one.press.move ? one.press.move(at) : Math.hypot(at.x - one.from.x, at.y - one.from.y) <= SLOP;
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
      this.#start(event.pointerId, event.composedPath(), of(event), false);
    });
    // On the window: what the finger came down on can be gone by now, and a mouse can leave the page.
    listen<PointerEvent>(window, "pointermove", (event) => this.#move(event.pointerId, of(event)), true);
    listen<PointerEvent>(
      window,
      "pointerup",
      (event) => {
        this.#move(event.pointerId, of(event));
        this.#end(event.pointerId, "up");
      },
      true,
    );
    listen<PointerEvent>(window, "pointercancel", (event) => this.#end(event.pointerId, "away"), true);
    // Last of all: by now whoever turns pages has asked.
    for (const name of ["pointerup", "pointercancel"])
      listen<PointerEvent>(window, name, ({ pointerId }) => this.#used.delete(pointerId));
    listen<KeyboardEvent>(host, "keydown", (event) => {
      const path = event.composedPath();
      if (!isKey(event) || !path.some((one) => this.#all.has(one as Element))) return;
      event.preventDefault();
      if (!event.repeat && !this.#down.has(TYPED)) this.#start(TYPED, path, { x: 0, y: 0 }, true);
    });
    listen<KeyboardEvent>(
      window,
      "keyup",
      (event) => {
        if (!isKey(event) || !this.#down.has(TYPED)) return;
        event.preventDefault();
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
      at?.[1].start({ x: 0, y: 0 }, true)?.end("up");
    });
    // A finger that is held would open the browser's own menu, and be taken away.
    listen(host, "contextmenu", (event) => {
      if (this.isDown || performance.now() - this.last < 1000) event.preventDefault();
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
