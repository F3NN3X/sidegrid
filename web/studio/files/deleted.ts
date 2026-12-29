// What of the user's own was deleted in this window, to take back as long as it is open, wherever the user goes meanwhile.
import { useMemo, useSyncExternalStore } from "react";
import type { Display } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { onAgain, theLive } from "../live.ts";
import { idOf, saved } from "./own.ts";
import { GONE, type Kind, type Now, putBack, throwAway, versionOf, versionWhenBack } from "./whole.ts";

/** What a display showed of a screen that goes. */
export type Shown = Pick<Display, "id" | "screen" | "page">;

export interface Deleted {
  kind: Kind;
  id: string;
  title: string;
  version: string;
  /** The backup that was put back last before it went. */
  restored?: string;
  /** Of a screen: what showed it, and whether displays without one of their own did. */
  shown?: Shown[];
  wasUsual?: boolean;
  isTemplate?: boolean;
  /** What was changed for it, to be as it was before. */
  others?: { takeBack: () => Promise<unknown>; drop: () => void };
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
const leave = (one: Deleted) => put(all.filter((other) => other !== one));
export function forget(one: Deleted) {
  leave(one);
  one.others?.drop();
}
export const remember = (one: Deleted) => put([one, ...all]);

/**
 * Whether it is there again without being taken back here: in the version it had, or as a backup has it that was put back since. Another one
 * that only has its name by now isn't it.
 */
const isThere = (one: Deleted, now: Now) =>
  now.version !== undefined && (now.version === one.version || now.restored !== one.restored);

/** A backup was put back, or can have been while nobody told: what is there again isn't offered any more. */
async function lookAgain() {
  for (const one of all) {
    const now = await versionOf(one.kind, one.id);
    if (isThere(one, now)) forget(one);
    // What has its name from now on isn't from that backup.
    else if (now.why === undefined)
      put(all.map((other) => (other === one ? { ...one, restored: now.restored } : other)));
  }
}
theLive().on("restored", () => void lookAgain());
onAgain(() => void lookAgain());

/** Deletes a widget, a shared part or a theme. Why it isn't, or undefined when it is. `around`: as it was when the user said so. */
export async function remove(
  kind: "widgets" | "pieces" | "themes",
  name: string,
  title: string,
  around: Around,
  others?: Deleted["others"],
): Promise<string | undefined> {
  const id = idOf(name);
  const waits = await saved(name, kind === "themes" ? "changes" : kind);
  if (waits) return `Couldn't delete ${title}. ${waits}`;
  const now = await versionOf(kind, id);
  if (now.version === undefined && now.why === undefined) return undefined;
  // One with a mistake goes only as the user knows it: it can have been put right by hand since.
  const known = around[kind].get(kind === "pieces" ? id : name);
  const isKnown = known?.version !== undefined && (now.version === undefined || !known.doc);
  const version = isKnown ? `"${known.version}"` : now.version;
  if (version === undefined) return `Couldn't delete ${title}. ${now.why}`;
  const not = await throwAway(kind, id, version);
  if (not && !(not.code === GONE && (await versionWhenBack(kind, id)) === undefined))
    return `Couldn't delete ${title}. ${not.say}`;
  remember({ kind, id, title, version, restored: now.restored, others });
  return undefined;
}

/** Why it isn't back, or the name it has: another one can have its old name by now, and what had it shows that one. */
export async function takeBack(one: Deleted): Promise<{ why: string } | { id: string; isBeside: boolean }> {
  // It isn't offered twice.
  leave(one);
  if (isThere(one, await versionOf(one.kind, one.id))) {
    one.others?.drop();
    return { id: one.id, isBeside: false };
  }
  const back = await putBack(one.kind, one.id, one.version);
  if (!("why" in back)) {
    const isBeside = back.id !== one.id;
    if (!isBeside) await one.others?.takeBack();
    one.others?.drop();
    return { id: back.id, isBeside };
  }
  if (back.isGone) one.others?.drop();
  if (back.isGone) return { why: `Undo is no longer available for ${one.title}.` };
  remember(one);
  return { why: `Couldn't restore ${one.title}. ${back.why}` };
}
