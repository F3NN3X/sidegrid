// A display's way to the server. Its key is in the address after the #: a browser sends that to nobody, and a bookmark keeps it.
import type { WirePair, WirePaired } from "../formats/types";

/** What it waits with, so a page that is loaded again goes on showing the same code. */
const WAITS = "sidegrid-pair";
const LOOK = 2000;
const LATER = 5000;

export const hasKey = () => location.hash.length > 1;

const as = (given: string, options: RequestInit) => {
  const headers = new Headers(options.headers);
  headers.set("Authorization", `Bearer ${given}`);
  return { ...options, headers };
};

/** Asks the server, as this display. */
export const ask = (path: string, options: RequestInit = {}) => fetch(path, as(location.hash.slice(1), options));

export const send = (path: string, body: unknown, options: RequestInit = {}) =>
  ask(path, {
    ...options,
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

/** Shows a code until somebody lets this display in, and puts its key in the address. `stop` ends it. */
export async function pair(
  show: (code: string, pc: string) => void,
  trouble: (say: string) => void,
  stop: AbortSignal,
) {
  const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
  const kept = sessionStorage.getItem(WAITS);
  let waits: WirePair | undefined = kept ? JSON.parse(kept) : undefined;
  while (!stop.aborted) {
    try {
      if (!waits) {
        const answer = await fetch("/api/pair", { method: "POST" });
        const said = await answer.json();
        if (!answer.ok) {
          trouble(said.say);
          await pause(LATER);
          continue;
        }
        waits = said as WirePair;
        sessionStorage.setItem(WAITS, JSON.stringify(waits));
      }
      show(waits.code, waits.pc);
      const answer = await fetch("/api/pair", as(waits.secret, {}));
      if (answer.status === 200) {
        const paired = (await answer.json()) as WirePaired;
        // The key is given once: it is in the address before anything else happens.
        if (paired.as === "display") history.replaceState(null, "", `#${paired.key}`);
        sessionStorage.removeItem(WAITS);
        if (paired.as === "display") return;
        waits = undefined;
      } else if (answer.status === 404) {
        sessionStorage.removeItem(WAITS);
        waits = undefined;
      } else await pause(LOOK);
    } catch {
      trouble("The server doesn't answer.");
      await pause(LATER);
    }
  }
}
