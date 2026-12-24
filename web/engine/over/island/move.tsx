// How the island moves when it says something else: from the size it had to the one it has now, like a spring or smoothly. What is on it has
// its new size at once and is uncovered, so no text breaks anew on the way.
import { Component, type ReactNode, type RefObject } from "react";
import type { Island } from "../../../formats/types";
import { inSteps } from "../../frames";

export type Motion = NonNullable<Island["motion"]>;

interface Size {
  width: number;
  height: number;
}

/** The way of a spring from 0 to 1, as CSS. `duration` is one swing of it in seconds, and `bounce` how far it goes past its end. */
function spring(duration: number, bounce: number): { easing: string; duration: number } {
  const [pace, damped, lasts] = [(2 * Math.PI) / duration, 1 - bounce, duration * 1.6];
  const swing = pace * Math.sqrt(1 - damped ** 2);
  const at = (t: number) => {
    const rest = Math.exp(-damped * pace * t);
    if (bounce === 0) return 1 - rest * (1 + pace * t);
    return 1 - rest * (Math.cos(swing * t) + ((damped * pace) / swing) * Math.sin(swing * t));
  };
  const points = Array.from({ length: 30 }, (_, i) => at((lasts * i) / 30).toFixed(3));
  return { easing: `linear(${points.join(", ")}, 1)`, duration: lasts * 1000 };
}
const [OPENS, CLOSES] = [0.42, 0.32];
const SPRINGS = {
  lively: { opens: spring(OPENS, 0.24), closes: spring(CLOSES, 0.06) },
  smooth: { opens: spring(OPENS, 0), closes: spring(CLOSES, 0) },
};

const LESS = "(prefers-reduced-motion: reduce)";
/** Not in whole px: a text that has a little less than it needs breaks. */
const sizeOf = (node: HTMLElement): Size => {
  const { width, height } = getComputedStyle(node);
  return { width: Number.parseFloat(width), height: Number.parseFloat(height) };
};

const focused = (node: Element) => (node.getRootNode() as ShadowRoot).activeElement;
/** What had the focus can be gone, or be no key any more: then the island has it, or what is a key on it now. */
function keepFocus(node: HTMLElement) {
  const now = focused(node);
  if (now && node.contains(now) && (now !== node || node.hasAttribute("tabindex"))) return;
  const next = node.hasAttribute("tabindex") ? node : node.querySelector("button");
  next?.focus({ preventScroll: true });
}

interface Given {
  /** The island: what is on it is one box. */
  node: RefObject<HTMLElement | null>;
  motion: Motion;
  /** With anything else of this it only has another size, and doesn't move. */
  of: string;
  /** What is on it. It moves for something else, and not for another number in the same. */
  what: string;
  children: ReactNode;
}

interface Before {
  /** Only when it can move from there: to read it has the browser lay out the page. */
  size?: Size;
  /** The keyboard was on it. */
  hasFocus: boolean;
}

export class Moving extends Component<Given> {
  #running: Animation[] = [];

  /** The size it has now, in the middle of a movement too. That ends here, so what comes is measured as it will be. */
  getSnapshotBeforeUpdate(last: Given): Before | null {
    const node = this.props.node.current;
    const isMoving = this.#running.some((one) => one.playState !== "finished");
    const size = node && (isMoving || last.what !== this.props.what) ? sizeOf(node) : undefined;
    const before = node && { size, hasFocus: node.contains(focused(node)) };
    this.#stop();
    return before;
  }

  componentDidUpdate(last: Given, _: unknown, before: Before | null) {
    const { motion, of, node } = this.props;
    if (!before || !node.current) return;
    if (before.hasFocus) keepFocus(node.current);
    if (!before.size) return;
    if (of !== last.of || motion === "none" || matchMedia(LESS).matches) return;
    this.#move(node.current, before.size, SPRINGS[motion]);
  }

  componentWillUnmount() {
    this.#stop();
  }

  #stop() {
    for (const one of this.#running) one.cancel();
    this.#running = [];
  }

  #move(node: HTMLElement, before: Size, { opens, closes }: (typeof SPRINGS)["lively"]) {
    const now = sizeOf(node);
    if (now.width === before.width && now.height === before.height) return;
    const { easing, duration } = now.width * now.height > before.width * before.height ? opens : closes;
    const px = ({ width, height }: Size) => ({ width: `${width}px`, height: `${height}px` });
    const free = { minWidth: "0px", minHeight: "0px", maxWidth: "none", overflow: "clip" };
    this.#running = [
      node.animate(
        [before, now].map((size) => ({ ...px(size), ...free, easing })),
        duration,
      ),
    ];
    const inside = node.firstElementChild;
    const own = { ...px(now), maxWidth: "none" };
    if (inside) this.#running.push(inside.animate([own, own], duration));
    for (const one of this.#running) inSteps(one);
  }

  render() {
    return this.props.children;
  }
}
