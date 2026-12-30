// What of the user's own was deleted in this window, to take back as long as it is open, wherever the user goes meanwhile.
import { useMemo, useSyncExternalStore } from "react";
import type { Pieces } from "../../engine/piece.ts";
import type { Display, Piece } from "../../formats/types.ts";
import { type Around, docsOf } from "../draw/around.ts";
import { onAgain, theLive } from "../live.ts";
import { type Copies, giveCopies } from "./copies.ts";
import { idOf, saved } from "./own.ts";
import { files } from "./use.ts";
import { GONE, type Kind, type Now, putBack, throwAway, versionOf, versionWhenBack } from "./whole.ts";

/** What a display showed of a screen that goes. */
export type Shown = Pick<Display, "id" | "screen" | "page">;

export interface Deleted {
  kind: Kind;
  id: string;
  title: string;
  version: string;
  /** What it goes by on the server now. */
  entry?: string;
  /** The backup that was put back last before it went. */
  restored?: string;
  /** Of a screen: what showed it, and whether displays without one of their own did. */
  shown?: Shown[];
  wasUsual?: boolean;
  isTemplate?: boolean;
  /** What the widgets that had it have instead. */
  others?: Copies;
  /** Of a widget: the shared parts in it, as they were last. One can be deleted before the widget comes back. */
  pieces?: Pieces;
  /** Those of them that were deleted here since. Another one can have the name of one by now. */
  gone?: readonly string[];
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
/** A shared part went that was this. */
export const keepFor = (id: string, piece: Piece) =>
  put(
    all.map((one) =>
      one.pieces?.[id] && !one.gone?.includes(id)
        ? { ...one, pieces: { ...one.pieces, [id]: piece }, gone: [...(one.gone ?? []), id] }
        : one,
    ),
  );
/** It is there again, and is the same. */
const isBack = (id: string) =>
  put(all.map((one) => (one.gone?.includes(id) ? { ...one, gone: one.gone.filter((own) => own !== id) } : one)));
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

/**
 * What the user is asked about, with what this window has to save. Without a version `remove` finds out by itself: it isn't there, or it
 * was seen with a mistake.
 */
export async function askedAbout(kind: "widgets" | "themes", name: string, around: Around): Promise<Now> {
  const seen = around[kind].get(name);
  if (seen && !seen.doc) return {};
  await saved(name, kind === "themes" ? "changes" : kind);
  return versionOf(kind, idOf(name));
}

/** It is another one than the user was asked about. */
export const OTHER = Symbol("another one");

/**
 * Deletes a widget, a shared part or a theme. Why it isn't, or undefined when it is. `around`: as it was when the user said so, and
 * `agreed` the version they were asked about. With that it is `OTHER` when somebody saved it since.
 */
export async function remove(
  kind: "widgets" | "themes",
  name: string,
  title: string,
  around: Around,
  agreed: string | undefined,
): Promise<string | typeof OTHER | undefined>;
export async function remove(
  kind: "widgets" | "pieces" | "themes",
  name: string,
  title: string,
  around: Around,
  agreed?: undefined,
  others?: Deleted["others"],
): Promise<string | undefined>;
export async function remove(
  kind: "widgets" | "pieces" | "themes",
  name: string,
  title: string,
  around: Around,
  agreed?: string,
  others?: Deleted["others"],
): Promise<string | typeof OTHER | undefined> {
  const id = idOf(name);
  const waits = await saved(name, kind === "themes" ? "changes" : kind);
  if (waits) return `Couldn't delete ${title}. ${waits}`;
  const now = await versionOf(kind, id);
  if (now.version === undefined && now.why === undefined) return undefined;
  // One with a mistake goes only as the user knows it: it can have been put right by hand since.
  const known = around[kind].get(kind === "pieces" ? id : name);
  const isKnown = known?.version !== undefined && (now.version === undefined || !known.doc);
  const version = agreed ?? (isKnown ? `"${known.version}"` : now.version);
  if (version === undefined) return `Couldn't delete ${title}. ${now.why}`;
  const { not, entry } = await throwAway(kind, id, version);
  if (agreed && not?.code === "stale") return OTHER;
  if (not && !(not.code === GONE && (await versionWhenBack(kind, id)) === undefined))
    return `Couldn't delete ${title}. ${not.say}`;
  const isIn = ([piece]: [string, unknown]) => kind === "widgets" && around.usedIn[piece]?.includes(name);
  const pieces = Object.fromEntries(Object.entries(docsOf(around.pieces)).filter(isIn));
  remember({ kind, id, title, version, entry, restored: now.restored, others, pieces });
  return undefined;
}

export interface Back {
  id: string;
  /** Another one has its old name. */
  isBeside: boolean;
  /** Of a shared part: the widgets that keep their own copy. */
  keep: readonly string[];
  /** Of a widget: a shared part in it is gone, and it couldn't be given a copy. */
  lacks: boolean;
}

/** The widget is there. Those of its shared parts that went meanwhile are parts of its own from now on. Whether it has all. */
async function hasAll({ pieces = {}, gone = [] }: Deleted, id: string): Promise<boolean> {
  const each = Object.entries(pieces).map(async ([name, piece]) => {
    if (gone.includes(name)) return [[name, piece] as const];
    const now = await versionOf("pieces", name);
    return now.version === undefined && now.why === undefined ? [[name, piece] as const] : [];
  });
  return giveCopies(files, id, Object.fromEntries((await Promise.all(each)).flat()));
}

/** Why it isn't back, or the name it has: another one can have its old name by now, and what had it shows that one. */
export async function takeBack(one: Deleted): Promise<{ why: string } | Back> {
  // It isn't offered twice.
  leave(one);
  if (isThere(one, await versionOf(one.kind, one.id))) {
    one.others?.drop();
    return { id: one.id, isBeside: false, keep: [], lacks: !(await hasAll(one, one.id)) };
  }
  const back = await putBack(one.kind, one.id, one.version, one.entry);
  if (!("why" in back)) {
    const isBeside = back.id !== one.id;
    if (one.kind === "pieces" && !isBeside) isBack(one.id);
    const keep = isBeside ? [] : ((await one.others?.takeBack()) ?? []);
    one.others?.drop();
    return { id: back.id, isBeside, keep, lacks: !(await hasAll(one, back.id)) };
  }
  if (back.isGone) one.others?.drop();
  if (back.isGone) return { why: `Undo is no longer available for ${one.title}.` };
  remember(one);
  return { why: `Couldn't restore ${one.title}. ${back.why}` };
}
