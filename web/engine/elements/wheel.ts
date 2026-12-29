// How many steps a wheel means. Pure.

/** So many px from a touchpad are one step. */
const FAR = 100;
/** From so many px on, one of them is a notch: 100 px at the usual zoom, and fewer in a page that is zoomed in. */
const NOTCH = 50;
/** What a browser of today also says of a notch, however far the page is zoomed. */
const TOLD = 120;
/** Milliseconds without one, and the next begins anew. */
const PAUSE = 300;

type Turned = Pick<WheelEvent, "deltaY" | "deltaMode" | "timeStamp"> & { wheelDeltaY?: number };

export class Wheel {
  #far = 0;
  #at = Number.NEGATIVE_INFINITY;

  /** The steps of this one: above 0 is towards the user. A notch is one, whatever it is said to be, and small ones add up to one. */
  steps({ deltaY, deltaMode, timeStamp, wheelDeltaY: told = 0 }: Turned): number {
    const isNew = timeStamp - this.#at > PAUSE || Math.sign(this.#far) === -Math.sign(deltaY);
    this.#at = timeStamp;
    if (isNew) this.#far = 0;
    const isTold = told !== 0 && told % TOLD === 0;
    // 0: in px. Otherwise in lines or pages, as only a wheel has them.
    if (deltaMode !== 0 || isTold || Math.abs(deltaY) >= NOTCH) {
      this.#far = 0;
      return Math.sign(deltaY) * (isTold ? Math.abs(told) / TOLD : 1);
    }
    this.#far += deltaY;
    const steps = Math.trunc(this.#far / FAR);
    this.#far -= steps * FAR;
    return steps;
  }
}
