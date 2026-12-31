// What Help shows, and what it showed before. It stays when Help is closed, so it opens again where it was.
import { useSyncExternalStore } from "react";
import { held } from "../frame/held.ts";

export interface Step {
  /** An article, a heading in one, or "" for the list. */
  to: string;
  /** What is searched for. It is shown instead then. */
  typed: string;
  /** How far down it was read. */
  top: number;
}

interface Steps {
  all: readonly Step[];
  at: number;
  /** Another number each time something is to be shown from its beginning, and has the focus. */
  turn: number;
}

const step = (to: string): Step => ({ to, typed: "", top: 0 });
const steps = held<Steps>({ all: [step("")], at: 0, turn: 0 });
const set = (next: Partial<Steps>) => steps.set({ ...steps.get(), ...next });

function here(): Step {
  const { all, at } = steps.get();
  return all[at] as Step;
}
/** The one that is shown with this in it. */
const withThis = (more: Partial<Step>) => ({ all: steps.get().all.with(steps.get().at, { ...here(), ...more }) });

/** Shows it from its beginning, also the one that is shown already. */
export function show(to: string) {
  const { to: before, typed } = here();
  const now = steps.get();
  const isSame = before === to && typed === "";
  // A list that nobody looked anything up in is nothing to go back to at the start.
  const kept = now.at === 0 && before === "" && typed === "" && now.turn === 0 ? [] : now.all.slice(0, now.at + 1);
  if (isSame) set({ all: now.all.with(now.at, step(to)), turn: now.turn + 1 });
  else set({ all: [...kept, step(to)], at: kept.length, turn: now.turn + 1 });
}

export function goBy(by: -1 | 1) {
  const { at, turn } = steps.get();
  set({ at: at + by, turn: turn + 1 });
}

/** Keeps it with what is shown now. */
export const type = (typed: string) => set(withThis({ typed, top: 0 }));
export const readTo = (top: number) => set(withThis({ top }));

/** Where Help is, for who asks once. */
export const shown = () => here().to;

export function useSteps() {
  // How far something is read makes another object of it, and no news.
  useSyncExternalStore(steps.listen, () => `${steps.get().at} ${steps.get().turn} ${here().to} ${here().typed}`);
  const now = steps.get();
  return { ...here(), turn: now.turn, canBack: now.at > 0, canForward: now.at < now.all.length - 1 };
}
