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

/** What a fitted screen keeps from the bars, what its name and size over it take, and the line round it. */
const [APART, NAME, LINE] = [8, 28, 1];
/** So small a fitted screen can be: what is larger than the canvas by more isn't a display. */
const LEAST = 0.02;

/** How far a message keeps from the bars under it. */
const OVER = 8;
const SIDES = ["left", "right", "low"] as const;

/** Only when it is another: all of the page is styled again for it, and while the window gets another size it mostly stays. */
function tell(side: (typeof SIDES)[number], px: number) {
  const { style } = document.documentElement;
  const [name, next] = [`--canvas-${side}`, `${px}px`];
  if (style.getPropertyValue(name) !== next) style.setProperty(name, next);
}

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
    const { left, top } = box.current.getBoundingClientRect();
    tell("left", left + free.left);
    tell("right", innerWidth - left - free.right);
    tell("low", innerHeight - top - free.bottom + OVER);
  }, [free, box]);
  useLayoutEffect(
    () => () => {
      for (const side of SIDES) document.documentElement.style.removeProperty(`--canvas-${side}`);
    },
    [],
  );
  return free;
}

/** As large as there is room for, in the middle of that, with its name over it. `beside`: what something at the left takes of it. */
export function fitted(free: Free, { width, height }: Size, beside = 0): { k: number } & Pick<Box, "left" | "top"> {
  const [left, top] = [free.left + beside + LINE, free.top + APART + NAME];
  const [across, down] = [free.right - LINE - left, free.bottom - APART - top];
  const k = Math.max(LEAST, Math.min(1, across / width, down / height));
  return { k, left: left + (across - width * k) / 2, top: top + (down - height * k) / 2 };
}
