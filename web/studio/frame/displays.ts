import type { WireDisplay, WireDisplays } from "../../formats/types.ts";
import { ask } from "../server.ts";
import { everySeen, watched } from "./every.ts";

const EVERY = 3000;
/** The displays there are, and what each shows now. Undefined: nobody knows yet. "gone": the server doesn't answer. */
const displays = watched<readonly WireDisplay[] | "gone">(() => everySeen(EVERY, look));

/** Looks now, for whoever just changed something. */
export async function look() {
  try {
    const answer = await ask("/api/displays");
    if (!answer.ok) throw new Error(answer.statusText);
    displays.put(((await answer.json()) as WireDisplays).displays);
  } catch {
    displays.put("gone");
  }
}

/** How long it is looked again for what somebody just changed, and how often, in milliseconds. */
const [SOON, STEP] = [2500, 250];

/** Looks until this is so of them. It takes a moment until the server has made of a saved file what the displays show, and some never say it. */
export async function lookUntil(isSo: (displays: readonly WireDisplay[]) => boolean) {
  for (const end = Date.now() + SOON; ; ) {
    await look();
    const now = displays.get();
    if (!Array.isArray(now) || isSo(now) || Date.now() > end) return;
    await new Promise((done) => setTimeout(done, STEP));
  }
}

export const useDisplays = displays.use;
