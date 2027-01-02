// What the server does with a whole screen, widget or theme of the user's own: copies it, throws it away and puts it back.
import type { WireError, WireMakeCopy, WireSaved } from "../../formats/types.ts";
import { AGAIN, isAway } from "../draw/around.ts";
import { ask, NOT_THERE, send } from "../server.ts";
import { RESTORED } from "./document.ts";
import { nextId } from "./names.ts";

export { idFor, LONGEST, MINE, nextId } from "./names.ts";

export type Kind = "screens" | "widgets" | "pieces" | "themes";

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

export const copy = (kind: Kind, id: string, asked: WireMakeCopy) =>
  whyNot(send("POST", `${pathOf(kind, id)}/copy`, asked));

/** The same, with what the server says of the copy when it is there. */
export async function copySaying(kind: Kind, id: string, asked: WireMakeCopy): Promise<{ not?: Not; say?: string }> {
  let say: string | undefined;
  const asks = async () => {
    const answer = await send("POST", `${pathOf(kind, id)}/copy`, asked);
    if (answer.ok) ({ say } = (await answer.json()) as WireSaved);
    return answer;
  };
  const not = await whyNot(asks());
  return { not, say };
}

export interface Now {
  version?: string;
  /** As it is called now. */
  title?: string;
  /** What is in its file. Undefined when it isn't there or didn't come whole. */
  doc?: object;
  why?: string;
  /** Which backup was put back last: another word each time. */
  restored?: string;
}

/** The version it has now, and none when it isn't there. `why`: that can't be told. */
export async function versionOf(kind: Kind, id: string): Promise<Now> {
  try {
    const answer = await ask(pathOf(kind, id));
    const restored = answer.headers.get(RESTORED) ?? "";
    if (answer.ok) {
      const doc = (await answer.json().catch(() => undefined)) as { title?: string } | undefined;
      return { version: answer.headers.get("etag") ?? "", title: doc?.title, doc, restored };
    }
    return answer.status === 404 ? { restored } : { why: ((await answer.json()) as WireError).error.say, restored };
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

/** What something that was thrown away goes by on the server, to bring back that one and no other. */
const THROWN_AWAY = "sidegrid-thrown-away";

export async function throwAway(kind: Kind, id: string, version: string): Promise<{ not?: Not; entry?: string }> {
  let entry: string | undefined;
  const asks = async () => {
    const answer = await ask(pathOf(kind, id), { method: "DELETE", headers: { "If-Match": version } });
    entry = answer.headers.get(THROWN_AWAY) ?? undefined;
    return answer;
  };
  const not = await whyNot(asks());
  return { not, entry };
}

/**
 * The one that was thrown away in this version is there again, under another name when its own is taken by now. Its name, or why it isn't
 * there. `isGone`: it can't come back any more. `entry`: as `throwAway` gave it. No answer may have come then.
 */
export async function putBack(
  kind: Kind,
  name: string,
  version: string,
  entry?: string,
): Promise<{ id: string } | { why: string; isGone: boolean }> {
  const tried = new Set<string>();
  for (;;) {
    const id = nextId(name, tried);
    const headers = { "If-Match": version, ...(entry && { [THROWN_AWAY]: entry }) };
    const not = await whyNot(ask(`${pathOf(kind, id)}/back`, { method: "POST", headers }));
    if (not?.code === "stale") tried.add(id);
    else if (not && !(not.code === GONE && (await versionWhenBack(kind, id)) === version))
      return { why: not.say, isGone: not.code === "missing" };
    else return { id };
  }
}
