// How this PC is let in: it shows a code, and somebody types that on the PC that runs Sidegrid. Its key is kept by the browser for this page
// alone, and is never in an address.
import type { WireError, WirePair, WirePaired } from "../formats/types.ts";

const KEY = "sidegrid-editor";
/** What it waits with, so a page that is loaded again goes on showing the same code. */
const WAITS = "sidegrid-editor-pair";
const LOOK = 2000;
const LATER = 5000;

export const keptKey = () => localStorage.getItem(KEY);
/** Another tab was let in. */
export const isKey = ({ key, newValue }: StorageEvent) => key === KEY && newValue !== null;
/** It was sent away: what it had is no good any more, unless another tab has a new one already. */
export const forget = (key: string) => keptKey() === key && localStorage.removeItem(KEY);

export const as = (key: string) => ({ headers: { Authorization: `Bearer ${key}` } });

function kept(): WirePair | undefined {
  try {
    return JSON.parse(sessionStorage.getItem(WAITS) ?? "") as WirePair;
  } catch {
    return undefined;
  }
}

interface Said {
  code: (code: string, pc: string) => void;
  trouble: (say: string) => void;
}

/** Shows a code until somebody lets this PC in, and gives its key. `stop` ends it. */
export async function pair({ code, trouble }: Said, stop: AbortSignal): Promise<string | undefined> {
  const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
  let waits = kept();
  /** What stays to be said when the server answers again. */
  let advice = "";
  const over = () => {
    waits = undefined;
    sessionStorage.removeItem(WAITS);
  };
  while (!stop.aborted) {
    try {
      if (!waits) {
        const answer = await fetch("/api/pair", { method: "POST" });
        const said = await answer.json();
        if (!answer.ok) {
          trouble((said as WireError).error.say);
          await pause(LATER);
          continue;
        }
        waits = said as WirePair;
        sessionStorage.setItem(WAITS, JSON.stringify(waits));
      }
      code(waits.code, waits.pc);
      const answer = await fetch("/api/pair", as(waits.secret));
      if (answer.status < 500) trouble(advice);
      if (answer.status === 200) {
        const paired = (await answer.json()) as WirePaired;
        // The key is given once: it is kept before anything else happens.
        if (paired.as === "editor") localStorage.setItem(KEY, paired.key);
        over();
        if (paired.as === "editor") return paired.key;
        advice = "Code used for a different device type. Select PC with editing access and enter the new code.";
      } else if (answer.status === 404) over();
      else await pause(LOOK);
    } catch {
      trouble("Server not responding. Check the PC running Sidegrid.");
      await pause(LATER);
    }
  }
  return undefined;
}
