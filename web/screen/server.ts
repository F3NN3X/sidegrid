// A display's way to the server. Its key is in the address after the #: a browser sends that to nobody, and a bookmark keeps it.
import type { WireError, WirePair, WirePaired } from "../formats/types";

/** What it waits with, so a page that is loaded again goes on showing the same code. */
const WAITS = "sidegrid-pair";
const LOOK = 2000;
const LATER = 5000;

export const hasKey = () => location.hash.length > 1;
export const ownKey = () => location.hash.slice(1);

const as = (given: string, options: RequestInit) => {
  const headers = new Headers(options.headers);
  headers.set("Authorization", `Bearer ${given}`);
  return { ...options, headers };
};

/** Asks the server, as this display. */
export const ask = (path: string, options: RequestInit = {}) => fetch(path, as(ownKey(), options));

export const send = (path: string, body: unknown, options: RequestInit = {}) =>
  ask(path, {
    ...options,
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

/** A page that is still here after that didn't get there, and goes when it is told again. */
const STAYS = 5000;
let went = Number.NEGATIVE_INFINITY;

/** The server is at another port now. The rest of the address stays, with this display's key in it. */
export function follow(port: number) {
  const isHere = import.meta.env.DEV || port === Number(location.port);
  if (isHere || performance.now() - went < STAYS) return;
  went = performance.now();
  location.port = String(port);
}

/** Whether this was said at a port that the server has left. It says where it is, and nothing else. */
function isLeft(answer: Response) {
  const place = answer.status === 421 && answer.headers.get("location");
  if (place) follow(Number(new URL(place).port));
  return Boolean(place);
}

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
        if (isLeft(answer)) {
          await pause(LOOK);
          continue;
        }
        const said: WirePair | WireError = await answer.json();
        if (!answer.ok || "error" in said) {
          trouble("error" in said ? said.error.say : `The server answered ${answer.status}.`);
          await pause(LATER);
          continue;
        }
        waits = said;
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
      } else if (isLeft(answer)) await pause(LOOK);
      else if (answer.status === 404) {
        sessionStorage.removeItem(WAITS);
        waits = undefined;
      } else await pause(LOOK);
    } catch {
      trouble("Server not responding. Check the PC running Sidegrid.");
      await pause(LATER);
    }
  }
}
