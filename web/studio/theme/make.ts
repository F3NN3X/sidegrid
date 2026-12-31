// Themes of the user's own: a copy of one with what was changed in it, and the start of a new one for an agent.
import type { Theme, ThemeChanges, WireError, WireFiles, WireGuide } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { MINE } from "../files/names.ts";
import { ask, send } from "../server.ts";
import { countOf } from "./changes.ts";
import { idFor } from "./choice.ts";

const GONE = "Sidegrid isn't responding. Try again in a moment.";

/** What was made, by the name a screen has for it. Or why it wasn't. `lacks`: it is there, but not all of it. */
export type Made = { name: string; lacks?: string } | { why: string };

/** Why it wasn't done. Undefined: it was, also when the displays get it a little later. */
async function wrongWith(answer: Response | undefined): Promise<string | undefined> {
  if (answer?.ok) return undefined;
  const { error } = ((await answer?.json().catch(() => undefined)) ?? {}) as Partial<WireError>;
  return error?.code === "late" ? undefined : (error?.say ?? GONE);
}

/** One that no theme has, and no changes to a theme that was deleted: a new one with that name would get those. */
async function newId(title: string, { themes }: Around): Promise<string | undefined> {
  const answer = await ask("/api/files/changes").catch(() => undefined);
  const files = answer?.ok ? ((await answer.json()) as WireFiles).files : undefined;
  if (!files) return undefined;
  const names = [...themes.keys(), ...files.map(({ id }) => id)];
  return idFor(title, new Set(names.flatMap((name) => (name.startsWith(MINE) ? [name.slice(MINE.length)] : []))));
}

/** The changes stay a file of their own beside the copy: so it looks the same, and can still be taken back to how the theme was. */
export async function saveAs(
  from: string,
  title: string,
  changes: ThemeChanges | undefined,
  around: Around,
): Promise<Made> {
  const id = await newId(title, around);
  if (id === undefined) return { why: GONE };
  const why = await wrongWith(
    await send("POST", `/api/files/themes/${id}/copy`, { from, title }).catch(() => undefined),
  );
  if (why) return { why };
  const name = `${MINE}${id}`;
  if (!changes || countOf(changes) === 0) return { name };
  const { version: _, ...rest } = changes;
  const lacks = await wrongWith(
    await ask(`/api/files/changes/${encodeURIComponent(name)}`, {
      method: "PUT",
      headers: { "content-type": "application/json", "If-None-Match": "*" },
      body: JSON.stringify({ ...rest, theme: name }),
    }).catch(() => undefined),
  );
  return { name, lacks };
}

/** The four colours a theme has to have. All else is Classic's until somebody writes it. */
const start = (title: string): Theme => ({
  format: 1,
  title,
  colors: { screen: "#101418", card: "#1a2027", text: "#f1f4f7", accent: "#4fb3a5" },
});

export async function startNew(title: string, around: Around): Promise<Made> {
  const id = await newId(title, around);
  if (id === undefined) return { why: GONE };
  const answer = await ask(`/api/files/themes/${id}`, {
    method: "PUT",
    headers: { "content-type": "application/json", "If-None-Match": "*" },
    body: JSON.stringify(start(title)),
  }).catch(() => undefined);
  const why = await wrongWith(answer);
  return why ? { why } : { name: `${MINE}${id}` };
}

/** Puts what an agent has to know into the folder of this theme, and says where that is. */
export async function readyFor(name: string): Promise<WireGuide | { why: string }> {
  const answer = await ask(`/api/files/themes/${name.slice(MINE.length)}/guide`, { method: "POST" }).catch(
    () => undefined,
  );
  const why = await wrongWith(answer);
  if (why || !answer) return { why: why ?? GONE };
  return (await answer.json()) as WireGuide;
}

/** What to say to an agent. Its last line is for the user to write. */
export const textFor = (title: string, folder: string) =>
  `Work on the theme “${title}” for Sidegrid. It is in this folder:
${folder}

Read AGENTS.md there first: it has the whole format, and how to check your work. Change only files in this folder. Sidegrid is open and shows the theme each time you save, so save often, and ask me what I see.

This is what I want it to look like: `;
