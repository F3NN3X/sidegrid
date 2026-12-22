// What Help shows, and what it showed before. It stays when Help is closed, so it opens again where it was.
import { useSyncExternalStore } from "react";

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
let now: Steps = { all: [step("")], at: 0, turn: 0 };
const listeners = new Set<() => void>();

function set(next: Partial<Steps>) {
  now = { ...now, ...next };
  for (const call of listeners) call();
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => {
    listeners.delete(call);
  };
};

const here = () => now.all[now.at] as Step;

/** Shows it from its beginning, also the one that is shown already. */
export function show(to: string) {
  const { to: before, typed } = here();
  const isSame = before === to && typed === "";
  // A list that nobody looked anything up in is nothing to go back to at the start.
  const kept = now.at === 0 && before === "" && typed === "" && now.turn === 0 ? [] : now.all.slice(0, now.at + 1);
  if (isSame) set({ all: now.all.with(now.at, step(to)), turn: now.turn + 1 });
  else set({ all: [...kept, step(to)], at: kept.length, turn: now.turn + 1 });
}

export const goBy = (by: -1 | 1) => set({ at: now.at + by, turn: now.turn + 1 });

/** Keeps it with what is shown now. Nobody has to hear how far it is read. */
export function type(typed: string) {
  set({ all: now.all.with(now.at, { ...here(), typed, top: 0 }) });
}

export function readTo(top: number) {
  now = { ...now, all: now.all.with(now.at, { ...here(), top }) };
}

/** Where Help is, for who asks once. */
export const shown = () => here().to;

/** How often something was gone to. */
export const useTurn = () => useSyncExternalStore(listen, () => now.turn);

export function useSteps() {
  // How far something is read makes another object of it, and no news.
  useSyncExternalStore(listen, () => `${now.at} ${now.turn} ${here().to} ${here().typed}`);
  return { ...here(), turn: now.turn, canBack: now.at > 0, canForward: now.at < now.all.length - 1 };
}
