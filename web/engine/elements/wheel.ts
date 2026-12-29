// How many steps a wheel means. Pure.

/** So many px from a touchpad are one step. */
const FAR = 100;
/** From so many px on, one of them is a notch: 100 px at the usual zoom, and fewer in a page that is zoomed in. */
const NOTCH = 50;
/** What a browser of today also says of a notch, however far the page is zoomed. */
const TOLD = 120;
/** Milliseconds in which a touchpad makes one step at most: a flick goes on by itself, with an event for each picture. */
const MOMENT = 200;
/** On a touchpad a browser says this many times the px instead. */
const BY_PX = -3;
/** Milliseconds without one, and the next begins anew. */
const PAUSE = 300;

type Turned = Pick<WheelEvent, "deltaY" | "deltaMode" | "timeStamp"> & { wheelDeltaY?: number };

export class Wheel {
  #far = 0;
  #at = Number.NEGATIVE_INFINITY;
  /** When a touchpad made its last step. */
  #stepped = Number.NEGATIVE_INFINITY;

  /** The steps of this one: above 0 is towards the user. A notch is one, whatever it is said to be, and small ones add up to one. */
  steps({ deltaY, deltaMode, timeStamp, wheelDeltaY: told = 0 }: Turned): number {
    const isNew = timeStamp - this.#at > PAUSE || Math.sign(this.#far) === -Math.sign(deltaY);
    this.#at = timeStamp;
    if (isNew) this.#far = 0;
    const isTold = told !== 0 && told % TOLD === 0;
    const isWheel = isTold && Math.abs(told - BY_PX * deltaY) > 1;
    // 0: in px. Otherwise in lines or pages, as only a wheel has them.
    if (deltaMode !== 0 || isWheel) {
      this.#far = 0;
      return Math.sign(deltaY) * (isTold ? Math.abs(told) / TOLD : 1);
    }
    this.#far += deltaY;
    // This large it can be a notch as well as a flick.
    if (!isTold && Math.abs(deltaY) < NOTCH && Math.abs(this.#far) < FAR) return 0;
    this.#far = 0;
    if (timeStamp - this.#stepped < MOMENT) return 0;
    this.#stepped = timeStamp;
    return Math.sign(deltaY);
  }
}
