// Pictures that the server makes as wide as they are drawn, such as the covers of games: a list can have hundreds. Each is asked for once it
// is seen, and again only when it has become larger.
import type { Source } from "../source";
import { type Held, Shown } from "./pictures";

/** How such an address ends. The number is how wide, in px: one of these (WIDTHS in store/library.rs). */
const SIZED = /\?wide=\d+$/;
const WIDTHS = [160, 320, 480, 640, 960, 1280, 1920];

/** A list that scrolls has so much of itself asked for before it is seen. A browser that doesn't know of it asks once it is seen. */
const SOON = { scrollMargin: "300px 300px" };

/** Everything that waits to be seen, in one place: each by itself would be asked for every frame. */
class Looks {
  readonly #hears = new WeakMap<Element, (box: DOMRectReadOnly | undefined) => void>();
  readonly #seen: IntersectionObserver;
  /** Told anew, it says where it is now also when it was seen before. */
  readonly #grows = new ResizeObserver((all) => {
    for (const { target } of all) this.#again(target);
  });

  constructor(options?: IntersectionObserverInit) {
    this.#seen = new IntersectionObserver((all) => {
      for (const { target, isIntersecting, boundingClientRect } of all)
        this.#hears.get(target)?.(isIntersecting ? boundingClientRect : undefined);
    }, options);
  }

  #again(place: Element) {
    this.#seen.unobserve(place);
    if (this.#hears.has(place)) this.#seen.observe(place);
  }

  /** Calls it with the box of `place` while that is seen, and with none when it isn't. */
  hear(place: Element, call: (box: DOMRectReadOnly | undefined) => void) {
    this.#hears.set(place, call);
    this.#grows.observe(place);
  }

  /** Nobody asks any more until it has another size. */
  rest(place: Element) {
    this.#seen.unobserve(place);
  }

  leave(place: Element) {
    this.#hears.delete(place);
    this.#seen.unobserve(place);
    this.#grows.unobserve(place);
  }
}
let now: Looks | undefined;
let soon: Looks | undefined;

/** As `Shown`, and for such an address only once `place` is seen, in the size of that. One that `waits` is asked for shortly before, whatever its address. */
export class InSize extends Shown {
  readonly #place: Element;
  readonly #waits: boolean;
  readonly #looks: Looks;
  #name: string | undefined;
  #wide = 0;
  /** It has come, so there is nothing to wait for until its place is larger. */
  #isHere = false;
  #isCovered = false;

  constructor(
    source: Source,
    place: Element,
    changed: (now: Held | undefined, isRefused: boolean) => void,
    waits = false,
  ) {
    super(source, (now, isRefused) => {
      this.#isHere = now !== undefined;
      if (now) this.#looks.rest(place);
      changed(now, isRefused);
    });
    if (waits) soon ??= new Looks(SOON);
    else now ??= new Looks();
    [this.#place, this.#waits, this.#looks] = [place, waits, (waits ? soon : now) as Looks];
  }

  override show(name: string | undefined) {
    if (name === this.#name) return;
    this.#name = name;
    this.#leave();
    this.#wide = 0;
    if (!name || !(this.#waits || SIZED.test(name))) return super.show(name);
    if (this.#waits) {
      // The one before was another picture, and nobody knows when this one comes.
      super.show(undefined);
      this.#isHere = false;
    }
    if (!this.#isCovered) this.#listen(name);
  }

  /** Whether its place can't be seen for another reason than where it is. What is there stays. */
  cover(is: boolean) {
    if (is === this.#isCovered) return;
    this.#isCovered = is;
    if (is) {
      this.#looks.leave(this.#place);
      if (this.#name && !this.#isHere) this.#seen(this.#name, undefined);
    } else if (this.#name) this.#listen(this.#name);
  }

  #listen(name: string) {
    this.#looks.hear(this.#place, (box) => this.#seen(name, box));
  }

  #seen(name: string, box: DOMRectReadOnly | undefined) {
    if (!box) {
      // Scrolled past before it came: those that are seen now go first.
      if (!this.#isHere && this.#wide > 0) super.show(undefined);
      if (!this.#isHere) this.#wide = 0;
      return;
    }
    const { width, height } = box;
    // One that fills its place can be wider than that, when it is a flat one.
    const needs = Math.max(width, height) * devicePixelRatio;
    const wide = WIDTHS.find((one) => one >= needs) ?? (WIDTHS.at(-1) as number);
    if (needs === 0 || wide <= this.#wide) return;
    this.#wide = wide;
    super.show(name.replace(SIZED, `?wide=${wide}`));
  }

  #leave() {
    this.#looks.leave(this.#place);
  }
}
