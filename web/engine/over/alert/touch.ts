// A touch on an alert. It came by itself, so a finger can be on its way to what lay there a moment before: that one says nothing of it.
import { type RefObject, useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { WireAlert } from "../../../formats/types";
import { type Fingers, type Press, pressed } from "../../actions/fingers";

/** Milliseconds in which nothing counts after an alert was seen to come, or to come out from under something. */
const COMES = 500;

const isIn = ({ left, right, top, bottom }: DOMRect, { clientX: x, clientY: y }: MouseEvent) =>
  x >= left && x <= right && y >= top && y <= bottom;
const isSame = (a: DOMRect, b: DOMRect) =>
  (["left", "right", "top", "bottom"] as const).every((side) => Math.abs(a[side] - b[side]) < 1);

/** A click of a screen reader has no place. */
const isOfFinger = (event: Event): event is MouseEvent =>
  event.type === "pointerdown" || (event instanceof MouseEvent && event.detail !== 0);

/** Which ground of an alert is new: all of it when it came, and what it took since when it grew or moved. */
class Ground {
  /** Since when people can see it, on the clock that says when a finger came down. Not before it is drawn, which a busy page does late. */
  #since = Number.POSITIVE_INFINITY;
  /** Where it was before. Undefined: nowhere. */
  #was?: DOMRect;
  #box?: DOMRect;
  #drawn = 0;
  #settled: ReturnType<typeof setTimeout> | undefined;

  comes(node: HTMLElement | null) {
    this.#begin(node, undefined);
  }

  /** It was laid out: it can lie elsewhere now. */
  laid(node: HTMLElement) {
    const now = node.getBoundingClientRect();
    if (!this.#box || isSame(this.#box, now)) return;
    // As long as the last change is new, what was there before that is what people know.
    if (this.#settled === undefined) this.#begin(node, this.#box);
  }

  isNew(event: Event): boolean {
    if (event.timeStamp - this.#since >= COMES) return false;
    // A key of a keyboard means the alert, wherever that is.
    return !this.#was || (isOfFinger(event) && !isIn(this.#was, event));
  }

  end() {
    cancelAnimationFrame(this.#drawn);
    clearTimeout(this.#settled);
    this.#settled = undefined;
  }

  #begin(node: HTMLElement | null, was: DOMRect | undefined) {
    this.end();
    this.#since = Number.POSITIVE_INFINITY;
    this.#was = was;
    const settle = () => {
      this.#settled = undefined;
      this.#box = node?.getBoundingClientRect();
    };
    // Marked at once: until it is drawn it is as new.
    this.#settled = setTimeout(settle, COMES);
    this.#drawn = requestAnimationFrame(() => {
      this.#since = performance.now();
      clearTimeout(this.#settled);
      this.#settled = setTimeout(settle, COMES);
    });
  }
}

interface Given {
  fingers: Fingers;
  seen: (alert: WireAlert) => void;
  /** The page under it can't be touched, so a swipe turns none. */
  covers: boolean;
  isUnder: boolean;
  /** It has a key of its own for what an agent asks. */
  asks: boolean;
}

/** For the ref of the alert. All of it is one key, and what is on it can have keys of its own. */
export function useTouch(node: RefObject<HTMLDivElement | null>, alert: WireAlert | undefined, given: Given) {
  const { fingers, isUnder, asks } = given;
  const now = useRef({ alert, ...given });
  const [ground] = useState(() => new Ground());
  useLayoutEffect(() => {
    now.current = { alert, ...given };
  });
  // A server that was started again numbers them from the beginning.
  const key = alert && `${alert.id} ${alert.since}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another one, or the same one uncovered or with another key on it.
  useLayoutEffect(() => {
    ground.comes(node.current);
    return () => ground.end();
  }, [key, isUnder, asks]);

  const ref = useMemo(() => {
    const start = (): Press | undefined => {
      const { alert, covers } = now.current;
      const here = node.current;
      if (!alert || !here) return undefined;
      pressed(here, true);
      return {
        isUsed: () => covers,
        // Of the one the finger came down on: another can have taken its place since.
        end: (how) => {
          pressed(here, false);
          if (how === "up") now.current.seen(alert);
        },
      };
    };
    return (here: HTMLDivElement | null) => {
      if (!here) return undefined;
      node.current = here;
      const leave = fingers.add(here, { start });
      const stop = new AbortController();
      const early = (event: Event) => {
        if (!ground.isNew(event)) return;
        event.stopPropagation();
        // Nor does it turn the page that is covered now.
        if (event instanceof PointerEvent && event.type === "pointerdown" && now.current.covers)
          fingers.spend(event.pointerId);
      };
      // A click is what a screen reader does: it has no finger.
      for (const name of ["pointerdown", "keydown", "click"])
        here.addEventListener(name, early, { signal: stop.signal, capture: true });
      return () => {
        stop.abort();
        leave();
        node.current = null;
      };
    };
  }, [fingers, node, ground]);
  const laid = useCallback((here: HTMLElement) => ground.laid(here), [ground]);
  return { ref, laid };
}
