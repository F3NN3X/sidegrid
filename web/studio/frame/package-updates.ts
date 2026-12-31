// How the installed packages stand to what is on Themely, as the server says it.
import type { WireMarketUpdates } from "../../formats/types.ts";
import { isEditor } from "../editor.ts";
import { ask, NOT_THERE, onServer, whyNot } from "../server.ts";
import { watched } from "./every.ts";
import { say } from "./messages.tsx";

const EVERY = 5000;
/** Undefined until it is known, and while the server doesn't answer. */
const updates = watched<WireMarketUpdates>(begin);
export const useUpdates = updates.use;

/** Asks the server again, for whoever just changed something. */
export async function lookAgain() {
  try {
    const answer = await ask("/api/market-updates");
    updates.put(answer.ok ? ((await answer.json()) as WireMarketUpdates) : undefined);
  } catch {
    updates.put(undefined);
  }
}

/** Has Themely looked at now. What wants nothing more goes in with it. */
export async function lookNow() {
  try {
    const answer = await ask("/api/market-updates", { method: "POST" });
    if (answer.ok) updates.put((await answer.json()) as WireMarketUpdates);
    else say(await whyNot(answer));
  } catch {
    say(NOT_THERE);
  }
}

function begin() {
  // Another PC isn't told which packages there are.
  if (isEditor) return () => {};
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
