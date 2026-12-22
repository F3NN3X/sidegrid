// Widgets of the user's own that were deleted in this window, to take back as long as it is open.
import { useSyncExternalStore } from "react";
import type { Around } from "../draw/around.ts";
import { idOf, saved } from "../files/own.ts";
import { GONE, putBack, throwAway, versionOf, versionWhenBack } from "../files/whole.ts";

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
