import { useLayoutEffect, useRef, useState } from "react";
import type { DeskApi } from "../desk/api.ts";

/** What the engine tells of each card when it has found its size, and when it has none: see engine/fit/card.ts. */
export const FITTED = "sidegrid-fitted";

/** The cards that can't show anything in the room they have, by the word of who draws them. `told` hears each time what is known of one. */
export function useTooSmall(
  { node }: Pick<DeskApi, "node">,
  told: (card: string, isSmall: boolean) => void,
): ReadonlySet<string> {
  const [small, setSmall] = useState<ReadonlySet<string>>(new Set());
  const now = useRef(told);
  now.current = told;
  useLayoutEffect(() => {
    const hear = (event: Event) => {
      // Other pictures of the page say it too, and so do the details on a card.
      const card = (event.composedPath()[0] as Element).parentElement;
      const id = card?.dataset.card;
      if (id === undefined || node(id) !== card) return;
      const isSmall = (event as CustomEvent<{ isTooSmall: boolean }>).detail.isTooSmall;
      setSmall((before) => {
        if (before.has(id) === isSmall) return before;
        const next = new Set(before);
        if (isSmall) next.add(id);
        else next.delete(id);
        return next;
      });
      now.current(id, isSmall);
    };
    document.addEventListener(FITTED, hear);
    return () => document.removeEventListener(FITTED, hear);
  }, [node]);
  return small;
}
