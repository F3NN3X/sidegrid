// Pictures that the server makes as wide as they are drawn, such as the covers of games: a list can have hundreds. Each is asked for once it
// is seen, and again only when it has become larger.
import type { Source } from "../source";
import { type Held, Shown } from "./pictures";

/** How such an address ends. The number is how wide, in px: one of these (WIDTHS in store/library.rs). */
const SIZED = /\?wide=\d+$/;
const WIDTHS = [160, 320, 480, 640, 960, 1280, 1920];

/** Everything that waits to be seen, in one place: each by itself would be asked for every frame. */
const hears = new WeakMap<Element, (box: DOMRectReadOnly | undefined) => void>();
let looks: IntersectionObserver | undefined;
const look = () => {
  looks ??= new IntersectionObserver((all) => {
    for (const { target, isIntersecting, boundingClientRect } of all)
      hears.get(target)?.(isIntersecting ? boundingClientRect : undefined);
  });
  return looks;
};
let grows: ResizeObserver | undefined;
const grow = () => {
  // Told anew, it says where it is now also when it was seen before.
  grows ??= new ResizeObserver((all) => {
    for (const { target } of all) {
      look().unobserve(target);
      if (hears.has(target)) look().observe(target);
    }
  });
  return grows;
};

/** As `Shown`, and for such an address only once `place` is seen, in the size of that. */
export class InSize extends Shown {
  readonly #place: Element;
  #name: string | undefined;
  #wide = 0;
  /** It has come, so there is nothing to wait for until its place is larger. */
  #isHere = false;

  constructor(source: Source, place: Element, changed: (now: Held | undefined, isRefused: boolean) => void) {
    super(source, (now, isRefused) => {
      this.#isHere = now !== undefined;
      if (now) looks?.unobserve(place);
      changed(now, isRefused);
    });
    this.#place = place;
  }

  override show(name: string | undefined) {
    if (name === this.#name) return;
    this.#name = name;
    this.#leave();
    if (!name || !SIZED.test(name)) return super.show(name);
    this.#wide = 0;
    hears.set(this.#place, (box) => this.#seen(name, box));
    grow().observe(this.#place);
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
    hears.delete(this.#place);
    looks?.unobserve(this.#place);
    grows?.unobserve(this.#place);
  }
}
