import type { WireError } from "../formats/types.ts";
import { isEditor, SHUT, type Shut } from "./editor.ts";
import { standInFor } from "./stand-ins.ts";

// The studio's way to the server. The app gives this page a token each time it is loaded, and a new one when the server was started
// again. It is only in the page's memory.
let token: string | null = null;
const waiting = new Set<() => void>();

window.addEventListener("sidegrid-token", (event) => {
  token = (event as CustomEvent<string>).detail;
  // Only a page at the server's own port is given one, and who waits asks right away.
  isStillIts = undefined;
  for (const call of waiting) call();
});

/** Calls this when the server is there for this page: now or soon, and again after it was gone. */
export function onServer(call: () => void): () => void {
  waiting.add(call);
  if (token) call();
  return () => waiting.delete(call);
}

/** Set while the server is somewhere else: whether the port here is still its own. Another program can have it after that. */
let isStillIts: (() => Promise<boolean>) | undefined;
export const askOnlyWhile = (how: typeof isStillIts) => {
  isStillIts = how;
};

/** Why the key of another PC that edits isn't good now. Undefined: it is, whatever else the answer says. */
async function shutBy(answer: Response): Promise<Shut | undefined> {
  if (answer.status === 401) return "away";
  if (answer.status !== 403) return undefined;
  const said = (await answer.clone().json()) as WireError;
  return said.error.code === "edit-off" ? "off" : undefined;
}

/** The same for another PC. Without a good key it is as if the server was gone: what was typed stays until there is one. */
async function askAsEditor(path: string, options: RequestInit): Promise<Response> {
  const key = token;
  if (key === null) throw new TypeError("this PC is not let in");
  const instead = standInFor(path, options.method ?? "GET", ask);
  if (instead) return instead;
  const headers = new Headers(options.headers);
  headers.set("Authorization", `Bearer ${key}`);
  const answer = await fetch(path, { ...options, headers });
  const how = await shutBy(answer);
  if (!how) return answer;
  if (token === key) {
    token = null;
    window.dispatchEvent(new CustomEvent(SHUT, { detail: { how, key } }));
  }
  throw new TypeError("this PC may not edit now");
}

/** Asks the server, as the app or as another PC that edits. */
export async function ask(path: string, options: RequestInit = {}): Promise<Response> {
  if (isStillIts && !(await isStillIts())) throw new TypeError("the server is at another port");
  if (isEditor) return askAsEditor(path, options);
  const headers = new Headers(options.headers);
  headers.set("Authorization", `Bearer ${token ?? ""}`);
  return fetch(path, { ...options, headers });
}

/** Sends something as JSON. */
export const send = (method: string, path: string, body: unknown) =>
  ask(path, { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

/** Why something was refused, in the server's words. */
export async function whyNot(answer: Response): Promise<string> {
  return ((await answer.json()) as WireError).error.say;
}

/** What is said when no answer came. */
export const NOT_THERE = "Server not responding. Check that Sidegrid is running.";

/** Why what was asked wasn't done, in a sentence. Undefined: it was. */
export async function whyNotDone(asked: Promise<Response>): Promise<string | undefined> {
  try {
    const answer = await asked;
    return answer.ok ? undefined : await whyNot(answer);
  } catch {
    return NOT_THERE;
  }
}
