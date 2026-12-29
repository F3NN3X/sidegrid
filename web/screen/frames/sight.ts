// Whether a frame is where it was when a finger came down on it, and as much of it is seen. No React.
import type { Point } from "../../engine/actions/fingers.ts";
import { isOpenSite, type Spot, spotOf } from "../sites/spot.ts";
import { under } from "../under.ts";

/** Left, top, right and bottom, in px of the page. */
export type Place = [number, number, number, number];

/** All of the page can move by a few px, so that no picture burns in (shift.ts). What is over it can become a little wider, as a clock does. */
const MOVES = 8;
/** It is looked at so many places, across and down. */
const [ACROSS, DOWN] = [8, 4];

type Box = Pick<DOMRect, "left" | "top" | "right" | "bottom">;

const isNear = (a: Box, b: Box) =>
  (["left", "top", "right", "bottom"] as const).every((side) => Math.abs(a[side] - b[side]) <= MOVES);

/** What of it is on the display. */
const seen = ({ left, top, right, bottom }: Box): Place => [
  Math.max(left, 0),
  Math.max(top, 0),
  Math.min(right, innerWidth),
  Math.min(bottom, innerHeight),
];

export class Sight {
  readonly frame: Element;
  /** The site it is the place of, if it is no frame. */
  readonly site?: Spot;
  readonly place: Place;
  readonly #box: DOMRect;
  readonly #open: Point[];
  readonly #over: Map<Element, DOMRect>;

  constructor(frame: Element) {
    this.frame = frame;
    if (isOpenSite(frame)) this.site = spotOf(frame);
    this.#box = frame.getBoundingClientRect();
    this.place = seen(this.#box);
    const [left, top, right, bottom] = this.place;
    const all = Array.from({ length: ACROSS * DOWN }, (_, i) => ({
      x: left + (((i % ACROSS) + 0.5) * (right - left)) / ACROSS,
      y: top + ((Math.floor(i / ACROSS) + 0.5) * (bottom - top)) / DOWN,
    }));
    this.#open = all.filter((at) => this.isOpen(at));
    this.#over = this.#overs();
  }

  /** Whether a finger there is on the frame, and on nothing that lies over it. */
  isOpen(at: Point) {
    return under(at) === this.frame;
  }

  /** The place in it that is nearest to that. */
  near({ x, y }: Point): Point {
    const [left, top, right, bottom] = this.place;
    return { x: Math.max(left, Math.min(x, right - 1)), y: Math.max(top, Math.min(y, bottom - 1)) };
  }

  isSame(): boolean {
    // A site that closed is still in its place, and nobody sees it any more.
    if (this.site && !isOpenSite(this.frame)) return false;
    if (!this.frame.isConnected || !isNear(this.frame.getBoundingClientRect(), this.#box)) return false;
    if (!this.#open.every((at) => this.isOpen(at))) return false;
    for (const [one, box] of this.#overs()) {
      const before = this.#over.get(one);
      if (!before || box.width > before.width + MOVES || box.height > before.height + MOVES) return false;
    }
    return true;
  }

  /** The island and an alert, where they lie over it: they can be smaller than what is between two of the places above. */
  #overs(): Map<Element, DOMRect> {
    const all = (this.frame.getRootNode() as ShadowRoot | Document).querySelectorAll(".over > *");
    const [left, top, right, bottom] = this.place;
    const found = new Map<Element, DOMRect>();
    for (const one of all) {
      const box = one.getBoundingClientRect();
      const on = seen(box);
      const [from, to] = [
        { x: Math.max(on[0], left), y: Math.max(on[1], top) },
        { x: Math.min(on[2], right), y: Math.min(on[3], bottom) },
      ];
      if (from.x >= to.x || from.y >= to.y) continue;
      if (!this.isOpen({ x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 })) found.set(one, box);
    }
    return found;
  }
}
