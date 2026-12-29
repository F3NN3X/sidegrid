// Fingers and the mouse on a site. It lies behind our page, so they are all ours first: what Sidegrid itself needs stays its own, as with a
// web page in a frame that is touched over USB, and the rest goes to the site. Only where the site itself is on top. No React.
import type { Frames } from "../frames/frames.ts";
import { Glass, type Reading } from "../panel/glass.ts";
import type { Mice, Mouse } from "./mouse.ts";
import { isOpenSite, spotOf } from "./spot.ts";

/** Far from the numbers that the fingers over USB have (panel/glass.ts). */
const FIRST = 2_000_000;
/** How often time goes on for fingers that lie still, and how long after the last one went, in ms. */
const [STEP, AFTER] = [30, 200];
/** The engine only says what shape the mouse has there after two more moves. So these come by themselves when it lies still, in ms. */
const STILL = 60;
/** What a wheel can say at once. */
const MOST = 32_767;
/** What a browser says besides, for a page that only knows a mouse. */
const ECHOES = ["mousedown", "mouseup", "click", "dblclick", "auxclick", "contextmenu"];

const onSite = (event: Event) => {
  const [first] = event.composedPath();
  return isOpenSite(first) ? first : undefined;
};

export class Input {
  readonly #glass: Glass;
  readonly #mice: Mice;
  /** The fingers that came down on a site. */
  readonly #down = new Set<number>();
  /** The site that the mouse is on, and whether its button is down there. */
  #over: { node: HTMLElement; isHeld: boolean } | undefined;
  #timer: ReturnType<typeof setInterval> | undefined;
  #still: ReturnType<typeof setTimeout> | undefined;
  #went = 0;

  constructor(frames: Frames, mice: Mice) {
    this.#glass = new Glass(frames, FIRST);
    this.#mice = mice;
    // Not the cursor itself: a display without a pointer has none on a site either.
    mice.shaped = (shape) => this.#over?.node.style.setProperty("--cursor", shape);
  }

  /** How fingers are read on this display. */
  set reading(reading: Reading) {
    this.#glass.reading = reading;
  }

  /** Listens on all of the page, before anybody else does. Returns how to stop. */
  on(): () => void {
    const stop = new AbortController();
    const how = { capture: true, passive: false, signal: stop.signal };
    const { signal } = stop;
    addEventListener("pointerdown", (event) => this.#came(event), how);
    addEventListener("pointermove", (event) => this.#moved(event), how);
    addEventListener("pointerup", (event) => this.#left(event), how);
    addEventListener("pointercancel", (event) => this.#left(event), how);
    addEventListener("wheel", (event) => this.#turned(event), how);
    document.documentElement.addEventListener("pointerleave", () => this.#leave(), { signal });
    for (const name of ECHOES) {
      const taken = (event: Event) => {
        if (!event.isTrusted || !onSite(event)) return;
        event.preventDefault();
        event.stopImmediatePropagation();
      };
      addEventListener(name, taken, how);
    }
    return () => {
      stop.abort();
      this.#leave();
      this.letGo();
    };
  }

  /** Every finger is gone, and none has pressed anything by that. */
  letGo() {
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#down.clear();
    this.#glass.letGo();
  }

  #came(event: PointerEvent) {
    const node = event.isTrusted ? onSite(event) : undefined;
    if (!node) return;
    event.stopImmediatePropagation();
    if (event.pointerType !== "mouse") {
      this.#down.add(event.pointerId);
      return this.#finger("down", event);
    }
    if (event.button !== 0) return;
    // It was a touch of the display, for whoever waits for one, and it presses nothing here.
    const { pointerId, clientX, clientY } = event;
    const as = { bubbles: true, composed: true, pointerId, pointerType: "mouse", clientX, clientY };
    for (const name of ["pointerdown", "pointercancel"]) node.dispatchEvent(new PointerEvent(name, as));
    node.setPointerCapture(pointerId);
    this.#on(node).isHeld = true;
    this.#say(node, "down", event);
  }

  #moved(event: PointerEvent) {
    if (!event.isTrusted) return;
    if (this.#down.has(event.pointerId)) {
      event.stopImmediatePropagation();
      return this.#finger("move", event);
    }
    if (event.pointerType !== "mouse") return;
    const node = this.#over?.isHeld ? this.#over.node : onSite(event);
    if (!node) return this.#leave();
    event.stopImmediatePropagation();
    const held = this.#on(node).isHeld;
    this.#say(node, "move", event, { held });
    if (!held) this.#settle(node, event, 2);
  }

  /** It moves on the spot so many times. */
  #settle(node: HTMLElement, event: PointerEvent, times: number) {
    if (times === 0) return;
    this.#still = setTimeout(() => {
      this.#say(node, "move", event, { held: false });
      this.#settle(node, event, times - 1);
    }, STILL);
  }

  #left(event: PointerEvent) {
    if (!event.isTrusted) return;
    if (this.#down.has(event.pointerId)) {
      event.stopImmediatePropagation();
      if (event.type === "pointercancel") return this.letGo();
      this.#finger("up", event);
      this.#down.delete(event.pointerId);
      return;
    }
    if (!this.#over?.isHeld || event.pointerType !== "mouse") return;
    event.stopImmediatePropagation();
    this.#over.isHeld = false;
    this.#say(this.#over.node, "up", event);
  }

  #turned(event: WheelEvent) {
    const node = event.isTrusted ? onSite(event) : undefined;
    if (!node) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    // As Windows counts it, which this has too, and nothing newer does.
    const { wheelDeltaX = 0, wheelDeltaY = 0 } = event as { wheelDeltaX?: number; wheelDeltaY?: number };
    const within = (by: number) => Math.max(-MOST, Math.min(Math.round(by), MOST));
    if (wheelDeltaY) this.#say(node, "wheel", event, { by: within(wheelDeltaY) });
    if (wheelDeltaX) this.#say(node, "across", event, { by: within(-wheelDeltaX) });
  }

  #on(node: HTMLElement) {
    if (this.#over?.node !== node) {
      this.#leave();
      this.#over = { node, isHeld: false };
    }
    return this.#over as { node: HTMLElement; isHeld: boolean };
  }

  #leave() {
    clearTimeout(this.#still);
    const over = this.#over;
    this.#over = undefined;
    over?.node.style.removeProperty("--cursor");
    const spot = over && spotOf(over.node);
    if (spot) void this.#mice.say(spot, { is: "leave", x: 0, y: 0 });
  }

  #say(node: HTMLElement, is: Mouse["is"], { clientX: x, clientY: y }: MouseEvent, more?: Partial<Mouse>) {
    clearTimeout(this.#still);
    const spot = spotOf(node);
    if (spot) void this.#mice.say(spot, { is, x, y, ...more });
  }

  #finger(is: "down" | "move" | "up", { pointerId: id, clientX, clientY, timeStamp: ms }: PointerEvent) {
    this.#went = ms;
    this.#glass.hear({ fingers: [{ id, is, x: clientX / innerWidth, y: clientY / innerHeight, ms }], ms });
    // How long one is there is only known by what is said of it.
    this.#timer ??= setInterval(() => {
      const now = performance.now();
      this.#glass.hear({ fingers: [], ms: now });
      if (this.#down.size > 0 || now - this.#went < AFTER) return;
      clearInterval(this.#timer);
      this.#timer = undefined;
    }, STEP);
  }
}
