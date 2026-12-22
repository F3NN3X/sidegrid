// What the server does with a whole screen or widget of the user's own: copies it, throws it away and puts it back.
import type { WireError, WireMakeCopy } from "../../formats/types.ts";
import { AGAIN, isAway } from "../draw/around.ts";
import { ask, send } from "../server.ts";

export const MINE = "mine/";
/** As long as the name people see can be. */
export const LONGEST = 60;
export const NOT_THERE = "The server doesn't answer.";
type Kind = "screens" | "widgets";

/** No answer came, so nobody knows whether it was done. */
export const GONE = "gone";
export type Not = Pick<WireError["error"], "code" | "say">;

/** Why it wasn't done. Undefined: it was, also when the displays don't have it yet. */
export async function whyNot(asked: Promise<Response>): Promise<Not | undefined> {
  try {
    const answer = await asked;
    if (answer.ok) return undefined;
    const { error } = (await answer.json()) as WireError;
    return error.code === "late" ? undefined : error;
  } catch {
    return { code: GONE, say: NOT_THERE };
  }
}

export const pathOf = (kind: Kind, id: string) => `/api/files/${kind}/${encodeURIComponent(id)}`;

/** A name for the folder, made from the title, that no other one has. `what` it is called when the title gives none. */
export function idFor(title: string, taken: ReadonlySet<string>, what: string): string {
  const words =
    title
      .normalize("NFD")
      .toLowerCase()
      .match(/[a-z0-9]+/g) ?? [];
  const front = words.join("-").slice(0, 40).replace(/-$/, "") || what;
  // Windows has no folder with one of these names.
  return nextId(/^(con|prn|aux|nul|com\d|lpt\d)$/.test(front) ? `${what}-${front}` : front, taken);
}

/** This one, or the first with a number after it that is free. */
export function nextId(name: string, taken: ReadonlySet<string>): string {
  for (let n = 1; ; n++) {
    const id = n === 1 ? name : `${name.slice(0, 44).replace(/-$/, "")}-${n}`;
    if (!taken.has(id)) return id;
  }
}

export const copy = (kind: Kind, id: string, asked: WireMakeCopy) =>
  whyNot(send("POST", `${pathOf(kind, id)}/copy`, asked));

/** The version it has now, and none when it isn't there. `why`: that can't be told. */
export async function versionOf(kind: Kind, id: string): Promise<{ version?: string; why?: string }> {
  try {
    const answer = await ask(pathOf(kind, id));
    if (answer.ok) return { version: answer.headers.get("etag") ?? "" };
    return answer.status === 404 ? {} : { why: ((await answer.json()) as WireError).error.say };
  } catch {
    return { why: NOT_THERE };
  }
}

/** The same, asked until the server can tell. */
export async function versionWhenBack(kind: Kind, id: string): Promise<string | undefined> {
  for (;;) {
    const answer = await ask(pathOf(kind, id)).catch(() => undefined);
    if (!isAway(answer)) return answer.status === 404 ? undefined : (answer.headers.get("etag") ?? "");
    await new Promise((done) => setTimeout(done, AGAIN));
  }
}

export const throwAway = (kind: Kind, id: string, version: string) =>
  whyNot(ask(pathOf(kind, id), { method: "DELETE", headers: { "If-Match": version } }));

/**
 * The one that was thrown away in this version is there again, under another name when its own is taken by now. Its name, or why it isn't
 * there. `isGone`: it can't come back any more.
 */
export async function putBack(
  kind: Kind,
  name: string,
  version: string,
): Promise<{ id: string } | { why: string; isGone: boolean }> {
  const tried = new Set<string>();
  for (;;) {
    const id = nextId(name, tried);
    const headers = { "If-Match": version };
    const not = await whyNot(ask(`${pathOf(kind, id)}/back`, { method: "POST", headers }));
    if (not?.code === "stale") tried.add(id);
    else if (not && !(not.code === GONE && (await versionWhenBack(kind, id)) === version))
      return { why: not.say, isGone: not.code === "missing" };
    else return { id };
  }
}
