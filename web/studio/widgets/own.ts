// Widgets of the user's own: a copy of another one, and what was deleted in this window, to take back as long as it is open.
import { useSyncExternalStore } from "react";
import type { Around } from "../draw/around.ts";
import { files } from "../files/use.ts";
import { copy, GONE, idFor, MINE, putBack, throwAway, versionOf, versionWhenBack } from "../files/whole.ts";

export const idOf = (name: string) => name.slice(MINE.length);

/** Changes that are typed and not saved yet go with it. Why they can't, or undefined. One with mistakes stays as it was saved last. */
async function saved(name: string): Promise<string | undefined> {
  if (!name.startsWith(MINE)) return undefined;
  const waits = await files.save("widgets", idOf(name));
  return waits && waits.is !== "refused" ? "Its last changes can't be saved now." : undefined;
}

/** The server says in the copy of a plugin's widget whose values it reads. */
export async function makeOwn(
  from: string,
  title: string,
  around: Around,
): Promise<{ name: string } | { why: string }> {
  const waits = await saved(from);
  if (waits) return { why: waits };
  const taken = new Set([...around.widgets.keys()].filter((name) => name.startsWith(MINE)).map(idOf));
  for (;;) {
    const id = idFor(title, taken, "widget");
    const not = await copy("widgets", id, { from, title });
    if (!not) return { name: MINE + id };
    // Another window was first with this name.
    if (not.code !== "stale" || taken.has(id)) return { why: not.say };
    taken.add(id);
  }
}

export interface Deleted {
  id: string;
  title: string;
  version: string;
}

/** The newest first. */
let all: readonly Deleted[] = [];
const listeners = new Set<() => void>();
const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};
function put(now: readonly Deleted[]) {
  all = now;
  for (const call of listeners) call();
}

export const useDeleted = () => useSyncExternalStore(listen, () => all);
export const forget = (one: Deleted) => put(all.filter((other) => other !== one));

/** Why it isn't deleted, or undefined when it is. `widgets`: as they were when the user said so. */
export async function remove(name: string, title: string, { widgets }: Around): Promise<string | undefined> {
  const id = idOf(name);
  const waits = await saved(name);
  if (waits) return `${title} isn't deleted. ${waits}`;
  const now = await versionOf("widgets", id);
  if (now.version === undefined && now.why === undefined) return undefined;
  // One with a mistake goes only as the user knows it: it can have been put right by hand since.
  const known = widgets.get(name);
  const isKnown = known?.version !== undefined && (now.version === undefined || !known.doc);
  const version = isKnown ? `"${known.version}"` : now.version;
  if (version === undefined) return `${title} isn't deleted. ${now.why}`;
  const not = await throwAway("widgets", id, version);
  if (not && !(not.code === GONE && (await versionWhenBack("widgets", id)) === undefined))
    return `${title} isn't deleted. ${not.say}`;
  put([{ id, title, version }, ...all]);
  return undefined;
}

/** Why it isn't back. `isBeside`: another one has its name by now, and what had it shows that one. */
export async function takeBack(one: Deleted): Promise<{ why: string } | { isBeside: boolean }> {
  // It isn't offered twice.
  forget(one);
  const back = await putBack("widgets", one.id, one.version);
  if (!("why" in back)) return { isBeside: back.id !== one.id };
  if (back.isGone) return { why: `${one.title} can't be taken back any more.` };
  put([one, ...all]);
  return { why: `${one.title} isn't back. ${back.why}` };
}
