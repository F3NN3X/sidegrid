// How the installed packages stand to what is on Themely, as the server says it.
import { useSyncExternalStore } from "react";
import type { WireMarketUpdates } from "../../formats/types.ts";
import { isEditor } from "../editor.ts";
import { ask, onServer, whyNot } from "../server.ts";
import { say } from "./messages.tsx";

const EVERY = 5000;
const listeners = new Set<() => void>();
/** Undefined until it is known, and while the server doesn't answer. */
let now: WireMarketUpdates | undefined;
/** Ends the looking. Undefined while nobody wants to know. */
let end: (() => void) | undefined;

function put(told: WireMarketUpdates | undefined) {
  if (JSON.stringify(told) === JSON.stringify(now)) return;
  now = told;
  for (const call of listeners) call();
}

/** Asks the server again, for whoever just changed something. */
export async function lookAgain() {
  try {
    const answer = await ask("/api/market-updates");
    put(answer.ok ? ((await answer.json()) as WireMarketUpdates) : undefined);
  } catch {
    put(undefined);
  }
}

/** Has Themely looked at now. What wants nothing more goes in with it. */
export async function lookNow() {
  try {
    const answer = await ask("/api/market-updates", { method: "POST" });
    if (answer.ok) put((await answer.json()) as WireMarketUpdates);
    else say(await whyNot(answer));
  } catch {
    say("Server not responding. Check that Sidegrid is running.");
  }
}

function begin() {
  let isThere = false;
  const stop = onServer(() => {
    isThere = true;
    void lookAgain();
  });
  const timer = setInterval(() => isThere && lookAgain(), EVERY);
  return () => {
    stop();
    clearInterval(timer);
  };
}

const listen = (call: () => void) => {
  // Another PC isn't told which packages there are.
  if (isEditor) return () => {};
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
export const useUpdates = () => useSyncExternalStore(listen, () => now);
