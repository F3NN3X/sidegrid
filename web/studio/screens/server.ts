// What the server does with whole screens: makes one, copies it, throws it away and puts it back.
import type { Screen, WireError } from "../../formats/types.ts";
import { AGAIN, isAway } from "../draw/around.ts";
import { ask, send } from "../server.ts";

export const MINE = "mine/";
export const LONGEST = 60;
const NOT_THERE = "The server doesn't answer.";

/** No answer came, so nobody knows whether it was done. */
export const GONE = "gone";
export type Not = Pick<WireError["error"], "code" | "say">;

/** Why it wasn't done. Undefined: it was, also when the displays don't have it yet. */
async function whyNot(asked: Promise<Response>): Promise<Not | undefined> {
  try {
    const answer = await asked;
    if (answer.ok) return undefined;
    const { error } = (await answer.json()) as WireError;
    return error.code === "late" ? undefined : error;
  } catch {
    return { code: GONE, say: NOT_THERE };
  }
}

const done = async (asked: Promise<Response>) => (await whyNot(asked))?.say;

const pathOf = (id: string) => `/api/files/screens/${encodeURIComponent(id)}`;

/** A name for the folder, made from the title, that no other one has. */
export function idFor(title: string, taken: ReadonlySet<string>): string {
  const words =
    title
      .normalize("NFD")
      .toLowerCase()
      .match(/[a-z0-9]+/g) ?? [];
  const front = words.join("-").slice(0, 40).replace(/-$/, "") || "screen";
  // Windows has no folder with one of these names.
  return nextId(/^(con|prn|aux|nul|com\d|lpt\d)$/.test(front) ? `screen-${front}` : front, taken);
}

/** This one, or the first with a number after it that is free. */
export function nextId(name: string, taken: ReadonlySet<string>): string {
  for (let n = 1; ; n++) {
    const id = n === 1 ? name : `${name.slice(0, 44).replace(/-$/, "")}-${n}`;
    if (!taken.has(id)) return id;
  }
}

type Size = Screen["size"];

/** Cells about as wide as a display is: 12 side by side, and 6 on one that stands. */
function gridFor({ width, height }: Size): Screen["grid"] {
  const columns = width > height ? 12 : 6;
  const rows = 2 * Math.round((columns * height * 16) / (width * 9 * 2));
  return { columns, rows: Math.min(96, Math.max(2, rows)), gap: 8, pad: 8 };
}

const empty = (title: string, size: Size): Screen => ({
  format: 1,
  title,
  size,
  grid: gridFor(size),
  theme: "sidegrid/classic",
  pages: [{ id: "main", title: "Main", icon: "home", cards: [] }],
});

/** Without a size it has that of the one it is made from. */
export const copy = (id: string, from: string, title: string, size?: Size) =>
  whyNot(send("POST", `${pathOf(id)}/copy`, { from, title, size }));

/** A new one of this size: empty, or a copy of `from` with everything it has. */
export const make = (id: string, title: string, size: Size, from?: string) =>
  from
    ? copy(id, from, title, size)
    : whyNot(
        ask(pathOf(id), {
          method: "PUT",
          headers: { "content-type": "application/json", "If-None-Match": "*" },
          body: JSON.stringify(empty(title, size)),
        }),
      );

/** The version it has now, and none when it isn't there. `why`: that can't be told. */
export async function versionOf(id: string): Promise<{ version?: string; why?: string }> {
  try {
    const answer = await ask(pathOf(id));
    if (answer.ok) return { version: answer.headers.get("etag") ?? "" };
    return answer.status === 404 ? {} : { why: ((await answer.json()) as WireError).error.say };
  } catch {
    return { why: NOT_THERE };
  }
}

/** The same, asked until the server can tell. */
export async function versionWhenBack(id: string): Promise<string | undefined> {
  for (;;) {
    const answer = await ask(pathOf(id)).catch(() => undefined);
    if (!isAway(answer)) return answer.status === 404 ? undefined : (answer.headers.get("etag") ?? "");
    await new Promise((done) => setTimeout(done, AGAIN));
  }
}

export const throwAway = (id: string, version: string) =>
  whyNot(ask(pathOf(id), { method: "DELETE", headers: { "If-Match": version } }));
/** The one that was thrown away in this version is there again, with this name. */
export const putBack = (id: string, version: string) =>
  whyNot(ask(`${pathOf(id)}/back`, { method: "POST", headers: { "If-Match": version } }));
export const sendAway = (path: string) => done(ask(path, { method: "DELETE" }));
/** Whatever somebody had it show for now, it shows its own screen again. */
export const showOwn = (display: string) => done(send("POST", "/api/control", { display, own: true }));
