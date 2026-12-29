// Fingers on a web page in a frame, or on a site behind our page (sites/). Nothing that this page says to a frame is a touch there, so in a window of the app the engine does it
// (desktop/src/fingers.rs). Everywhere else a finger that is read over USB does nothing on a frame. No React.
import type { Point } from "../../engine/actions/fingers.ts";
import { EDGES, type Edge, isNear } from "../../engine/over/edges.ts";
import { isOpenSite } from "../sites/spot.ts";
import { above } from "../under.ts";
import { type Finger, Passes, type Send } from "./passes.ts";
import { Sight } from "./sight.ts";

/** Fingers have the numbers below this one there. */
const MOST = 10;
/** How often it is looked whether the frame is still as it was, and how often is said that they are still there, in ms. */
const [LOOK, SAYS] = [50, 300];

/** Whether a swipe from the edge can begin there, which brings in what is pinned. */
function isAtEdge(frame: Element, { x, y }: Point) {
  for (let node: Element | null | undefined = frame; node; node = above(node)) {
    const edges = node.getAttribute(EDGES);
    if (edges === null) continue;
    const box = node.getBoundingClientRect();
    return edges.split(" ").some((edge) => edge && isNear(edge as Edge, [x - box.left, y - box.top], box));
  }
  return false;
}

export class Frames {
  /** Told of each finger on a frame that gets no further, as the engine refused the ones before. */
  refused?: () => void;
  readonly #passes: Passes;
  #isRefused = false;
  /** The one that has fingers. They are by the numbers that they have here. */
  #now?: { sight: Sight; fingers: Map<number, Finger>; timer: ReturnType<typeof setInterval>; said: number };

  constructor(send: Send) {
    this.#passes = new Passes(send, {
      lost: (on) => {
        if (!on || on === this.#now?.sight) this.#forget();
      },
      refused: () => {
        this.#isRefused = true;
        this.refused?.();
      },
    });
  }

  /** Whether this finger is the web page's from now on. One frame has fingers at a time. */
  down(pointer: number, on: Element, at: Point): boolean {
    if (!(on instanceof HTMLIFrameElement || isOpenSite(on)) || isAtEdge(on, at)) return false;
    if (this.#isRefused) {
      this.refused?.();
      return false;
    }
    if (this.#now && !this.#now.sight.isSame()) this.letGo();
    if (this.#now && this.#now.sight.frame !== on) return false;
    const taken = [...(this.#now?.fingers.values() ?? [])].map(({ id }) => id);
    const id = Array.from({ length: MOST }, (_, id) => id).find((id) => !taken.includes(id));
    if (id === undefined) return false;
    this.#now ??= {
      sight: new Sight(on),
      fingers: new Map(),
      timer: setInterval(() => this.#look(), LOOK),
      said: 0,
    };
    this.#now.fingers.set(pointer, { id, ...this.#now.sight.near(at) });
    this.#say("down", [...this.#now.fingers.values()]);
    return true;
  }

  move(pointer: number, to: Point) {
    const finger = this.#now?.fingers.get(pointer);
    if (!this.#now || !finger) return;
    const at = this.#now.sight.near(to);
    // Where something of ours lies over it, the engine would tell that. It stays where it was until it is on the frame again.
    if ((at.x === finger.x && at.y === finger.y) || !this.#now.sight.isOpen(at)) return;
    this.#now.fingers.set(pointer, { ...finger, ...at });
    this.#say("move", [...this.#now.fingers.values()]);
  }

  up(pointer: number) {
    const finger = this.#now?.fingers.get(pointer);
    if (!this.#now || !finger) return;
    // It would press what nobody sees any more.
    if (!this.#now.sight.isSame()) return this.letGo();
    this.#now.fingers.delete(pointer);
    this.#say("up", [finger]);
    if (this.#now.fingers.size === 0) this.#forget();
  }

  /** All are gone, and none of them has pressed anything by that. What they do from here on is nothing. */
  letGo() {
    // Fingers that went can still wait for a page that is busy.
    if (!this.#now && this.#passes.isIdle) return;
    this.#forget();
    this.#passes.cancel();
  }

  #forget() {
    clearInterval(this.#now?.timer);
    this.#now = undefined;
  }

  #say(is: "down" | "move" | "here" | "up", fingers: Finger[]) {
    if (!this.#now) return;
    this.#now.said = performance.now();
    const { sight } = this.#now;
    this.#passes.push({ is, frame: sight.place, fingers, site: sight.site }, sight);
  }

  #look() {
    if (!this.#now) return;
    if (!this.#now.sight.isSame()) return this.letGo();
    if (performance.now() - this.#now.said >= SAYS) this.#say("here", [...this.#now.fingers.values()]);
  }
}
