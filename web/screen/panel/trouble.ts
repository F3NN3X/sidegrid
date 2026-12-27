// Whether the touchscreen of the display can't be read for long enough to say so: one that is plugged in again is often back within a second.
import { useEffect, useState } from "react";
import { howIs } from "../../engine/actions/touchscreen.ts";
import type { WirePanel, WireUnits } from "../../formats/types.ts";

/** Milliseconds until it is said. */
const SAYS = 3000;

/** What is wrong with it, in words. Only what the server says of the touchscreen itself: whatever is about the page has no time. */
export function useTrouble(panel: WirePanel | undefined, clock: WireUnits["clock"] | undefined): string | undefined {
  const [isLong, setLong] = useState(false);
  const isIn = panel?.since !== undefined;
  useEffect(() => {
    if (!isIn) return;
    const timer = setTimeout(() => setLong(true), SAYS);
    return () => {
      clearTimeout(timer);
      setLong(false);
    };
  }, [isIn]);
  if (!panel || !isIn || !isLong) return undefined;
  return howIs(panel, (since, isToday) =>
    new Date(since).toLocaleString(undefined, {
      ...(!isToday && { day: "numeric", month: "short" }),
      ...{ hour: "2-digit", minute: "2-digit", hour12: clock === "12" },
    }),
  );
}
