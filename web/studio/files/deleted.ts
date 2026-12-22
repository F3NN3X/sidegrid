// What of the user's own was deleted in this window, to take back as long as it is open, wherever the user goes meanwhile.
import { useMemo, useSyncExternalStore } from "react";
import type { Display } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { idOf, saved } from "./own.ts";
import { GONE, type Kind, putBack, throwAway, versionOf, versionWhenBack } from "./whole.ts";

/** What a display showed of a screen that goes. */
export type Shown = Pick<Display, "id" | "screen" | "page">;

export interface Deleted {
  kind: Kind;
  id: string;
  title: string;
  version: string;
  /** Of a screen: what showed it, and whether displays without one of their own did. */
  shown?: Shown[];
  wasUsual?: boolean;
  isTemplate?: boolean;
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

export function useDeleted(kind: Kind): readonly Deleted[] {
  const now = useSyncExternalStore(listen, () => all);
  return useMemo(() => now.filter((one) => one.kind === kind), [now, kind]);
}
export const forget = (one: Deleted) => put(all.filter((other) => other !== one));
export const remember = (one: Deleted) => put([one, ...all]);

/** Deletes a widget or a theme. Why it isn't, or undefined when it is. `around`: as it was when the user said so. */
export async function remove(
  kind: "widgets" | "themes",
  name: string,
  title: string,
  around: Around,
): Promise<string | undefined> {
  const id = idOf(name);
  const waits = await saved(name, kind === "themes" ? "changes" : kind);
  if (waits) return `${title} isn't deleted. ${waits}`;
  const now = await versionOf(kind, id);
  if (now.version === undefined && now.why === undefined) return undefined;
  // One with a mistake goes only as the user knows it: it can have been put right by hand since.
  const known = around[kind].get(name);
  const isKnown = known?.version !== undefined && (now.version === undefined || !known.doc);
  const version = isKnown ? `"${known.version}"` : now.version;
  if (version === undefined) return `${title} isn't deleted. ${now.why}`;
  const not = await throwAway(kind, id, version);
  if (not && !(not.code === GONE && (await versionWhenBack(kind, id)) === undefined))
    return `${title} isn't deleted. ${not.say}`;
  remember({ kind, id, title, version });
  return undefined;
}

/** Why it isn't back, or the name it has: another one can have its old name by now, and what had it shows that one. */
export async function takeBack(one: Deleted): Promise<{ why: string } | { id: string; isBeside: boolean }> {
  // It isn't offered twice.
  forget(one);
  const back = await putBack(one.kind, one.id, one.version);
  if (!("why" in back)) return { id: back.id, isBeside: back.id !== one.id };
  if (back.isGone) return { why: `${one.title} can't be taken back any more.` };
  remember(one);
  return { why: `${one.title} isn't back. ${back.why}` };
}
