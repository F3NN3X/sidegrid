import { useSyncExternalStore } from "react";
import type { WireDisplay, WireDisplays } from "../../formats/types.ts";
import { ask, onServer } from "../server.ts";

/** The displays there are, and what each shows now. Undefined: nobody knows yet. "gone": the server doesn't answer. */
type Displays = readonly WireDisplay[] | "gone" | undefined;

const EVERY = 3000;
const listeners = new Set<() => void>();
let displays: Displays;
/** Ends the looking. Undefined while nobody wants to know. */
let end: (() => void) | undefined;

function put(now: Displays) {
  if (JSON.stringify(now) === JSON.stringify(displays)) return;
  displays = now;
  for (const call of listeners) call();
}

/** Looks now, for whoever just changed something. */
export async function look() {
  try {
    const answer = await ask("/api/displays");
    if (!answer.ok) throw new Error(answer.statusText);
    put(((await answer.json()) as WireDisplays).displays);
  } catch {
    put("gone");
  }
}

function begin() {
  let isThere = false;
  const stop = onServer(() => {
    isThere = true;
    void look();
  });
  const timer = setInterval(() => isThere && look(), EVERY);
  return () => {
    stop();
    clearInterval(timer);
  };
}

const listen = (call: () => void) => {
  listeners.add(call);
  end ??= begin();
  return () => {
    listeners.delete(call);
    if (listeners.size > 0) return;
    end?.();
    end = undefined;
  };
};

/** Asked for once for the whole window, however many want to know. */
export const useDisplays = () => useSyncExternalStore(listen, () => displays);
