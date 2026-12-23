// What of the island is open: what somebody touched, for a while, and an alert until it has been there long enough.
import { type RefObject, useCallback, useEffect, useState } from "react";
import type { WireIslandShow } from "../../../formats/types";
import type { Scope } from "../../scope";

/** Milliseconds it stays open after the last touch on it. */
const STAYS = 6000;

/** What a touch opened, by its id. It goes with whatever else is opened, with another page and with Escape. */
export function useOpen({ opened, fingers }: Scope, node: RefObject<HTMLElement | null>) {
  const [id, open] = useState<string>();
  const close = useCallback(() => open(undefined), []);
  useEffect(() => {
    if (id === undefined) return;
    let timer = setTimeout(close, STAYS);
    const leave = opened.take(close);
    const deaf = fingers.hear((path) => {
      if (!node.current || !path.includes(node.current)) return;
      clearTimeout(timer);
      timer = setTimeout(close, STAYS);
    });
    return () => {
      clearTimeout(timer);
      leave();
      deaf();
    };
  }, [id, close, opened, fingers, node]);
  return { id, open, close };
}

/** Of the alerts for the island: how many there were, and those that were open long enough. */
export interface Marks {
  all: number;
  marks: readonly string[];
}
export const NO_MARKS: Marks = { all: 0, marks: [] };

/** An alert, and when it began: a server that was started again numbers them from the beginning. */
export const keyOf = ({ id, since }: WireIslandShow) => `${id} ${since}`;

/** What is known once this is shown. With one more alert than before all may open again: it can be one that waits behind a mark. */
export function met(known: Marks, show: WireIslandShow): Marks {
  const all = (show.waiting ?? 0) + 1;
  if (all === known.all) return known;
  return { all, marks: all > known.all ? [] : known.marks };
}

/** Whether this alert was open for so many seconds here, and is only a mark from then on. */
export function useIsMark(show: WireIslandShow | undefined, seconds: number): boolean {
  const [before, setKnown] = useState(NO_MARKS);
  const isAlert = show?.from === "alert";
  const known = isAlert ? met(before, show) : before;
  if (known !== before) setKnown(known);
  const { all, marks } = known;
  const key = isAlert && seconds > 0 ? keyOf(show) : undefined;
  const isMark = key !== undefined && marks.includes(key);
  // biome-ignore lint/correctness/useExhaustiveDependencies: one that comes meanwhile is there as long.
  useEffect(() => {
    if (key === undefined || isMark) return;
    const add = () => setKnown((now) => ({ ...now, marks: [...now.marks, key] }));
    const timer = setTimeout(add, seconds * 1000);
    return () => clearTimeout(timer);
  }, [key, isMark, seconds, all]);
  return isMark;
}
