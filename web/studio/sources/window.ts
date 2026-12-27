import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { theLive } from "../live.ts";

/** How many more are drawn over and under what is in view at least, so there is something when it is scrolled fast. */
const MORE = 16;
/** They come and go so many at once: a gentle step of the wheel then mostly draws nothing new. */
const STEP = 4;

/**
 * Which of many rows are in view: from the first to before the last. `list` is what scrolls, with nothing over the rows, and each of them
 * is `height` high.
 */
export function useInView(list: RefObject<HTMLElement | null>, count: number, height: number): [number, number] {
  const [[first, last], setView] = useState<[number, number]>([0, MORE + STEP]);
  // Without any there is no list, and with the next one it is another.
  const isThere = count > 0;
  useLayoutEffect(() => {
    const own = isThere ? list.current : null;
    if (!own) return;
    const look = () => {
      const { scrollTop, clientHeight } = own;
      const first = Math.floor(Math.max(scrollTop / height - MORE, 0) / STEP) * STEP;
      const last = Math.ceil(((scrollTop + clientHeight) / height + MORE) / STEP) * STEP;
      setView((now) => (now[0] === first && now[1] === last ? now : [first, last]));
    };
    look();
    // In the very frame that is scrolled. Left to React it comes one later, and the rows are seen to follow.
    const scrolled = () => flushSync(look);
    own.addEventListener("scroll", scrolled, { passive: true });
    const size = new ResizeObserver(look);
    size.observe(own);
    return () => {
      own.removeEventListener("scroll", scrolled);
      size.disconnect();
    };
  }, [list, isThere, height]);
  return [Math.min(first, count), Math.min(last, count)];
}

/** Milliseconds in which scrolling comes to rest: what only goes by isn't asked for. */
export const REST = 150;

/** Follows these values, and no others. */
export function useFollowed(ids: readonly string[]) {
  const followed = useRef(new Map<string, () => void>());
  const wanted = ids.join(" ");
  useEffect(() => {
    const timer = setTimeout(() => {
      const next = new Set(wanted.split(" ").filter(Boolean));
      const now = followed.current;
      for (const id of next)
        if (!now.has(id))
          now.set(
            id,
            theLive().listen(id, () => {}),
          );
      for (const [id, stop] of now) {
        if (next.has(id)) continue;
        stop();
        now.delete(id);
      }
    }, REST);
    return () => clearTimeout(timer);
  }, [wanted]);
  useEffect(() => {
    const all = followed.current;
    return () => {
      for (const stop of all.values()) stop();
      all.clear();
    };
  }, []);
}
