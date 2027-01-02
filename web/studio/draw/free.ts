// The room that a screen has on a canvas: what the bars round it leave free, and how large it is shown there.
import { type RefObject, useLayoutEffect, useState } from "react";
import { flushSync } from "react-dom";
import type { Box, Size } from "../../engine/grid/place.ts";

/** What is free between the bars, in px from the top left of the canvas. */
export interface Free {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** What a fitted screen keeps from the bars, and what its name and size over it take. */
const [APART, NAME] = [8, 28];
/** So small a fitted screen can be: what is larger than the canvas by more isn't a display. */
const LEAST = 0.02;

/** How far a message keeps from the bars under it. */
const OVER = 8;

/**
 * Measures it, now and each time something is another. `above` is what lies over the canvas at the top, and `under` at the bottom: that one
 * goes from where the canvas is free at the left to where it is at the right. Undefined until both are there.
 */
export function useFree(
  box: RefObject<HTMLElement | null>,
  above: HTMLElement | null,
  under: HTMLElement | null,
): Free | undefined {
  const [free, setFree] = useState<Free>();
  useLayoutEffect(() => {
    const canvas = box.current;
    if (!canvas || !above || !under) return;
    const look = () => {
      const left = under.offsetLeft;
      const next = {
        left,
        top: above.offsetTop + above.offsetHeight,
        right: left + under.offsetWidth,
        bottom: under.offsetTop,
      };
      setFree((now) =>
        now && Object.entries(next).every(([side, px]) => now[side as keyof Free] === px) ? now : next,
      );
    };
    look();
    // Done at once, before the window is painted in its new size. A picture later, the screen would lie under the bars for that long.
    const observer = new ResizeObserver(() => flushSync(look));
    for (const one of [canvas, above, under]) observer.observe(one);
    return () => observer.disconnect();
  }, [box, above, under]);
  useLayoutEffect(() => {
    if (!free || !box.current) return;
    // A message stands in the middle of it, over the bars (messages.module.css).
    const { style } = document.documentElement;
    const { left, top } = box.current.getBoundingClientRect();
    style.setProperty("--canvas-left", `${left + free.left}px`);
    style.setProperty("--canvas-right", `${innerWidth - left - free.right}px`);
    style.setProperty("--canvas-low", `${innerHeight - top - free.bottom + OVER}px`);
    return () => {
      for (const side of ["left", "right", "low"]) style.removeProperty(`--canvas-${side}`);
    };
  }, [free, box]);
  return free;
}

/** As large as there is room for, in the middle of that, with its name over it. `beside`: what something at the left takes of it. */
export function fitted(free: Free, { width, height }: Size, beside = 0): { k: number } & Pick<Box, "left" | "top"> {
  const [left, top] = [free.left + beside, free.top + APART + NAME];
  const [across, down] = [free.right - left, free.bottom - APART - top];
  const k = Math.max(LEAST, Math.min(1, across / width, down / height));
  return { k, left: left + (across - width * k) / 2, top: top + (down - height * k) / 2 };
}
