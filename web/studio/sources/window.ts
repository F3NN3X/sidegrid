import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { theLive } from "../live.ts";

/** How many more are drawn over and under what is in view, so there is something when it is scrolled. */
const MORE = 10;

/** Which of many rows are in view: from the first to before the last. `rows` holds them, and each is `height` high. */
export function useInView(rows: RefObject<HTMLElement | null>, count: number, height: number): [number, number] {
  const [[first, last], setView] = useState<[number, number]>([0, 0]);
  useLayoutEffect(() => {
    const own = rows.current;
    const middle = own?.closest("main");
    if (!own || !middle) return;
    const look = () => {
      const over = middle.getBoundingClientRect().top - own.getBoundingClientRect().top;
      const first = Math.min(Math.max(Math.floor(over / height) - MORE, 0), count);
      const last = Math.min(Math.max(Math.ceil((over + middle.clientHeight) / height) + MORE, first), count);
      setView((now) => (now[0] === first && now[1] === last ? now : [first, last]));
    };
    look();
    middle.addEventListener("scroll", look, { passive: true });
    const size = new ResizeObserver(look);
    size.observe(middle);
    return () => {
      middle.removeEventListener("scroll", look);
      size.disconnect();
    };
  }, [rows, count, height]);
  return [Math.min(first, count), Math.min(last, count)];
}

/** Milliseconds in which scrolling comes to rest: what only goes by isn't asked for. */
const REST = 150;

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
