// The cards whose title has no room on the page that is drawn, by the word of the engine: what is said beside the title in the panel.
import { useLayoutEffect, useSyncExternalStore } from "react";
import type { Fitted } from "../../../engine/fit/card.ts";
import type { DeskApi } from "../desk/api.ts";
import { FITTED } from "./small.ts";

let now: ReadonlySet<string> = new Set();
const listeners = new Set<() => void>();

function put(card: string, isUntitled: boolean) {
  if (now.has(card) === isUntitled) return;
  const next = new Set(now);
  if (isUntitled) next.add(card);
  else next.delete(card);
  now = next;
  for (const call of listeners) call();
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};
/** Whether the title that somebody gave this card isn't shown, as nothing else would have room beside it. */
export const useUntitled = (card: string) => useSyncExternalStore(listen, () => now.has(card));

/** Hears it of the cards of the canvas, and of no other picture of them. */
export function useHearUntitled({ node }: Pick<DeskApi, "node">) {
  useLayoutEffect(() => {
    const hear = (event: Event) => {
      const card = (event.composedPath()[0] as Element).parentElement;
      const id = card?.dataset.card;
      if (id === undefined || node(id) !== card) return;
      const { isTooSmall, isUntitled } = (event as CustomEvent<Fitted>).detail;
      put(id, isUntitled && !isTooSmall);
    };
    document.addEventListener(FITTED, hear);
    return () => document.removeEventListener(FITTED, hear);
  }, [node]);
}
