// A finger that turns something round. It counts how far it went round, never where it came down, so nothing jumps to it. Pure.
import type { Point } from "./fingers";

/** A circle on the page, in its px. */
export interface Ring extends Point {
  radius: number;
}

/** How far round it goes from its lowest to its highest, in degrees. The rest is the gap at its foot. */
export const SWEEP = 270;
/** Nearer to the middle than this part of the radius nobody can tell which way a finger goes round. */
const MIDDLE = 0.35;
/** Farther out than this part of the radius it is beside the ring, where a swipe turns the page. */
const BESIDE = 1.2;
/** More than this at once is no turn: the finger went across. */
const MOST = 90;

const RIGHT = 180 / Math.PI;

export class Turn {
  readonly #ring: Ring;
  readonly #from: Point;
  /** Where it was last, in degrees. Undefined while it is in the middle. */
  #at: number | undefined;

  constructor(ring: Ring, from: Point) {
    [this.#ring, this.#from] = [ring, from];
    this.#at = this.#angle(from);
  }

  /** Whether it came down on the ring, and not in the middle of it or beside it. */
  get isOn() {
    return this.#angle(this.#from) !== undefined && this.#far(this.#from) <= this.#ring.radius * BESIDE;
  }

  #far = ({ x, y }: Point) => Math.hypot(x - this.#ring.x, y - this.#ring.y);

  #angle(at: Point): number | undefined {
    if (this.#far(at) < this.#ring.radius * MIDDLE) return undefined;
    return Math.atan2(at.y - this.#ring.y, at.x - this.#ring.x) * RIGHT;
  }

  /** The px it went along the ring since it came down, and those toward or away from the middle. */
  ways(to: Point): [number, number] {
    const across = Math.abs(this.#far(to) - this.#far(this.#from));
    const all = Math.hypot(to.x - this.#from.x, to.y - this.#from.y);
    return [Math.sqrt(Math.max(all ** 2 - across ** 2, 0)), across];
  }

  /** The degrees it went round since it was asked last: above 0 is the way of a clock. */
  by(to: Point): number {
    const [had, now] = [this.#at, this.#angle(to)];
    this.#at = now;
    if (had === undefined || now === undefined) return 0;
    const by = ((now - had + 540) % 360) - 180;
    return Math.abs(by) > MOST ? 0 : by;
  }
}
