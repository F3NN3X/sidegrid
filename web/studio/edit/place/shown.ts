// What letting go would do now, as it is shown over the page. There is one for the window: what is dragged can come from the page or from
// the list of widgets, and only what shows it is drawn again.
import { useSyncExternalStore } from "react";
import { type Editing, titleOf } from "../editing.ts";
import type { At, Lands, Lying, Pulled } from "./rules.ts";

export interface Shown {
  at: At;
  /** The cards that would lie elsewhere. */
  others: Lying[];
  words?: string;
  /** It goes no further, or it can't be let go here at all. */
  is?: "stopped" | "refused";
}

let now: Shown | undefined;
const listeners = new Set<() => void>();

export function show(next: Shown | undefined) {
  if (JSON.stringify(next) === JSON.stringify(now)) return;
  now = next;
  for (const call of listeners) call();
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};
export const useShown = () => useSyncExternalStore(listen, () => now);

const sizeOf = ([, , w, h]: At) => `${w} × ${h}`;

/** `size`: the one it had, or would like to have. `title`: of one that is new, and that nobody sees yet. */
export function shownOf(edit: Editing, lands: Lands, [width, height]: [number, number], title?: string): Shown {
  const { at } = lands;
  if (lands.kind === "no") return { at, others: [], words: lands.why, is: "refused" };
  if (lands.kind === "free") {
    const isWhole = at[2] === width && at[3] === height;
    return { at, others: [], words: [title, !isWhole && sizeOf(at)].filter(Boolean).join(", ") };
  }
  if (lands.kind === "into") return { at, others: [], words: lands.does };
  const on = edit.page.cards.find(({ id }) => id === lands.on);
  const does = { replace: "replaces", swap: "swaps with", share: "shares the room with" }[lands.kind];
  const words = `${title ?? ""} ${does} ${on ? titleOf(on, edit) : ""}`.trim();
  return { at, others: lands.others, words: title ? words : `${words[0]?.toUpperCase()}${words.slice(1)}` };
}

export const shownPull = ({ at, others, why }: Pulled): Shown => ({
  at,
  others,
  words: why ? `${sizeOf(at)}. ${why}` : sizeOf(at),
  is: why ? "stopped" : undefined,
});
