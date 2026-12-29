// What a screen is drawn with, beside its own file: every widget and theme there is, what each value is, the user's connections, and how
// numbers are written. There is one of it for the whole window. It is asked for when somebody first needs it, and then only what changed.

import { useSyncExternalStore } from "react";
import { filledIn, givenIn, type Pieces, sharedIn } from "../../engine/piece.ts";
import { isBound } from "../../engine/values/personal.ts";
import type {
  Piece,
  Screen,
  Theme,
  Widget,
  WireChanged,
  WireCommand,
  WireConnections,
  WireError,
  WireLack,
  WirePackages,
  WirePartCommand,
  WireParts,
  WirePartsPart,
  WireShownConnection,
  WireSource,
  WireUnits,
  WireValue,
  WireValueList,
} from "../../formats/types.ts";
import { seldom } from "../../screen/seldom.ts";
import { isEditor } from "../editor.ts";
import { onAgain, theLive } from "../live.ts";
import { isOtherPc, isOwn } from "../pick/sensors/own.ts";
import { ask, onServer } from "../server.ts";

/** A widget, a theme or a screen by its name, such as `sidegrid/cpu` or `mine/desk`. Without `doc` it can't be used now. */
export interface Part<T> extends Omit<WirePartsPart, "doc"> {
  doc?: T;
  /** The address its files are below, when it is only tried and not among what there is. */
  at?: string;
}
export type Named<T> = ReadonlyMap<string, Part<T>>;

/** `kind`: which of the kinds of connection its plugin has. */
export interface OfPlugin extends WireShownConnection {
  kind: string;
}

/** Each part of it is the same object as before unless it says something else. */
export interface Around {
  /** With what their shared parts have in them, as they are drawn. */
  widgets: Named<Widget>;
  /** The user's shared parts, by their ids. */
  pieces: Named<Piece>;
  /** The names of the widgets that use each of them. */
  usedIn: Readonly<Record<string, readonly string[]>>;
  /** The same for each thing that may differ in it: the widgets that say their own. Also what it had before. */
  givenIn: Readonly<Record<string, Readonly<Record<string, readonly string[]>>>>;
  themes: Named<Theme>;
  screens: Named<Screen>;
  /** What can be done, by the names an action has for it. */
  commands: Readonly<Record<string, WireCommand>>;
  /** The same with all that is said of each, for who chooses one. */
  can: readonly WirePartCommand[];
  units: WireUnits;
  /** The scripts of widgets and effects may run. */
  scripts: boolean;
  /** What each value is. */
  known: WireValue[];
  /** What brings them. */
  sources: WireSource[];
  /** Those of plugins, in the user's order. */
  connections: OfPlugin[];
  /** Those of Sidegrid's own sources, such as the places of the weather. */
  places: WireShownConnection[];
  /** The packages that can't be used, and why. */
  lacks: Readonly<Record<string, WireLack>>;
  /** What each package is called, by its id. */
  packages: Readonly<Record<string, string>>;
}

const same = <T>(before: T, now: T): T => (JSON.stringify(before) === JSON.stringify(now) ? before : now);

/** `raw`: the widgets as their files have them. */
type Read = Around & { raw: Named<Widget> };
let now: Partial<Read> = {};
let whole: Around | undefined;
const listeners = new Set<() => void>();

/** What each was made of the last time, so one that says the same is the same object. */
let filled = new Map<string, { of: Part<Widget>; with: readonly unknown[]; part: Part<Widget> }>();

/** The widgets as they are drawn. Only those of the user's own can have a shared part. */
function drawnAs(raw: Named<Widget>, pieces: Named<Piece>): Pick<Around, "widgets" | "usedIn" | "givenIn"> {
  const docs: Pieces = docsOf(pieces);
  const usedIn: Record<string, string[]> = {};
  const given: Record<string, Record<string, string[]>> = {};
  const next: typeof filled = new Map();
  for (const [name, part] of raw) {
    const its = name.startsWith("mine/") && part.doc ? sharedIn(part.doc) : [];
    if (its.length === 0) continue;
    for (const id of its) usedIn[id] = [...(usedIn[id] ?? []), name];
    for (const { piece, take } of givenIn(part.doc as Widget)) {
      given[piece] ??= {};
      const of = given[piece];
      of[take] = [...new Set([...(of[take] ?? []), name])];
    }
    const has = its.map((id) => pieces.get(id));
    const had = filled.get(name);
    const isSame = had?.of === part && had.with.length === has.length && had.with.every((one, i) => one === has[i]);
    next.set(name, isSame ? had : { of: part, with: has, part: { ...part, doc: filledIn(part.doc as Widget, docs) } });
  }
  const isSame = next.size === filled.size && [...next].every(([name, one]) => filled.get(name) === one);
  if (isSame && raw === now.raw && now.widgets && now.usedIn && now.givenIn)
    return { widgets: now.widgets, usedIn: now.usedIn, givenIn: now.givenIn };
  filled = next;
  const widgets = next.size === 0 ? raw : new Map([...raw].map(([name, part]) => [name, next.get(name)?.part ?? part]));
  return {
    widgets,
    usedIn: same(now.usedIn, usedIn) as Around["usedIn"],
    givenIn: same(now.givenIn, given) as Around["givenIn"],
  };
}

/** What can be used of them, by their ids. */
export const docsOf = (pieces: Named<Piece>): Pieces =>
  Object.fromEntries([...pieces].flatMap(([id, { doc }]) => (doc ? [[id, doc]] : [])));

function put(more: Partial<Read>) {
  const next = { ...now, ...more };
  if (next.raw && next.pieces && (more.raw || more.pieces)) Object.assign(next, drawnAs(next.raw, next.pieces));
  const names = Object.keys(next) as (keyof Read)[];
  if (names.every((name) => next[name] === now[name])) return;
  now = next;
  if (now.widgets && now.known && now.connections && now.places && now.lacks) whole = now as Read;
  for (const call of listeners) call();
}

/** Milliseconds until it is asked again when the server couldn't say something. */
export const AGAIN = 2000;

/** Whether that is no answer: the server is gone, or is another one now and this page has no token for it yet, or it can't do it now. */
export const isAway = (answer: Response | undefined): answer is undefined =>
  !answer || answer.status === 401 || answer.status >= 500;

/** What the server answers, or undefined when it can't say now: then it stays as it is, and is asked again. */
async function read<T>(path: string): Promise<T | undefined> {
  const answer = await ask(path).catch(() => undefined);
  return answer?.ok ? answer.json().catch(() => undefined) : undefined;
}

const asksAgain = new Set<string>();
/** Asks again in a while, once for each. */
function later(what: string, run: () => unknown) {
  if (asksAgain.has(what)) return;
  asksAgain.add(what);
  setTimeout(() => {
    asksAgain.delete(what);
    void run();
  }, AGAIN);
}

/** By name. One that is the same version with the same files is the one there was. */
function named<T>(list: WirePartsPart[], before: Named<T> = new Map()): Named<T> {
  const all = list.map((part): [string, Part<T>] => {
    const { doc, ...about } = part as Part<T>;
    const { doc: _, ...had } = before.get(part.name) ?? {};
    const isSame = part.version !== undefined && JSON.stringify(about) === JSON.stringify(had);
    return [part.name, isSame ? (before.get(part.name) as Part<T>) : (part as Part<T>)];
  });
  return all.length === before.size && all.every(([name, part]) => before.get(name) === part) ? before : new Map(all);
}

/** Shared parts are named by their ids alone: there are none but the user's. */
function byId(all: Named<Piece>, before: Named<Piece> | undefined): Named<Piece> {
  const next = new Map([...all].map(([name, part]) => [name.slice("mine/".length), part]));
  const isSame = before?.size === next.size && [...next].every(([id, part]) => before.get(id) === part);
  return isSame ? before : next;
}
const byName = (all: Named<Piece>): Named<Piece> => new Map([...all.values()].map((part) => [part.name, part]));

/** What the engine has to know of each. */
const commandsOf = ({ commands }: WireParts): Around["commands"] =>
  Object.fromEntries(
    commands.map(({ name, command: { title, confirm, ask, with: all = {} } }) => {
      const types = Object.entries(all).map(([key, one]) => [key, typeof one === "string" ? one : one.type]);
      return [name, { title, confirm, ask, with: Object.fromEntries(types) } as WireCommand];
    }),
  );

/** Which question is the last one: what comes for one before it is old. */
const last = { parts: 0, known: 0, connections: 0 };

async function readParts() {
  const mine = ++last.parts;
  const [parts, packages] = await Promise.all([read<WireParts>("/api/parts"), read<WirePackages>("/api/packages")]);
  if (mine !== last.parts) return;
  if (!parts || !packages) later("parts", readParts);
  if (!parts) return;
  const unused = packages?.packages.filter(({ state }) => state !== "ok") ?? [];
  const lacks = unused.map(({ id, state }) => [id, state === "ok" || state === "unknown" ? "missing" : state]);
  put({
    raw: named(parts.widgets, now.raw),
    pieces: byId(named(parts.pieces, now.pieces && byName(now.pieces)), now.pieces),
    themes: named(parts.themes, now.themes),
    screens: named(parts.screens, now.screens),
    commands: same(now.commands, commandsOf(parts)) as Around["commands"],
    can: same(
      now.can,
      parts.commands.filter(({ name }) => !isBound(name)),
    ),
    units: same(now.units, parts.units),
    scripts: parts.scripts,
    lacks: packages || !now.lacks ? same(now.lacks, Object.fromEntries(lacks)) : now.lacks,
    packages: packages
      ? same(now.packages, Object.fromEntries(packages.packages.map(({ id, title }) => [id, title])))
      : (now.packages ?? {}),
  });
}

async function readKnown(): Promise<string[]> {
  const mine = ++last.known;
  const list = await read<WireValueList>("/api/values");
  if (mine === last.known) {
    if (list) put({ known: same(now.known, list.values), sources: same(now.sources, list.sources) });
    else later("known", readKnown);
  }
  return list?.values.map(({ id }) => id) ?? [];
}

async function readConnections() {
  const mine = ++last.connections;
  const list = await read<WireConnections>("/api/connections");
  if (mine !== last.connections) return;
  if (!list) return later("connections", readConnections);
  // One of a plugin says the package it belongs to, and its kind.
  const isOfPlugin = (one: { for: string }) => one.for.includes("/");
  const shown = (isPlugin: boolean) =>
    list.connections
      .filter((one) => isOfPlugin(one) === isPlugin)
      .map(({ id, title, for: of }) => {
        const [first, kind = ""] = of.split("/");
        return { id, name: title, of: isPlugin ? `pkg.${first}` : of, kind };
      });
  put({ connections: same(now.connections, shown(true)), places: same(now.places, shown(false)) });
}

/** One of the user's own was changed, by whoever: only that is read. */
async function readOne(kind: "widgets" | "pieces" | "themes" | "screens", id: string, isGone: boolean): Promise<void> {
  const name = `mine/${id}`;
  let doc: unknown;
  let version: string | undefined;
  let isThere = false;
  if (!isGone) {
    const answer = await ask(`/api/files/${kind}/${encodeURIComponent(id)}`).catch(() => undefined);
    const again = () => later(`${kind}/${id}`, () => readOne(kind, id, false));
    if (isAway(answer)) return again();
    // One with a mistake in its file is listed too, so whoever uses it can say so.
    isThere = answer.status !== 404;
    try {
      const said = await answer.json();
      doc = answer.ok ? said : undefined;
      // What was read, and not what was told: it can have been changed again since. One with a mistake has a version too.
      version = answer.ok ? answer.headers.get("etag")?.replaceAll('"', "") : (said as WireError).error.version;
    } catch {
      return again();
    }
  }
  const into = kind === "widgets" ? "raw" : kind;
  const key = kind === "pieces" ? id : name;
  const before = now[into] as Named<never> | undefined;
  const had = before?.get(key);
  if (!before || (had?.version === version && (had !== undefined) === isThere)) return;
  const next = new Map(before);
  if (!isThere) next.delete(key);
  else next.set(key, { files: had?.files ?? [], name, version, doc: doc as never });
  put({ [into]: next });
}

/** Milliseconds in which more changes are waited for: a slider saves many times a second. */
const SOON = 300;
const waiting = new Map<string, () => unknown>();

/** Once for all that comes meanwhile. */
function soon(what: string, run: () => unknown) {
  if (waiting.size === 0)
    setTimeout(() => {
      const all = [...waiting.values()];
      waiting.clear();
      for (const one of all) void one();
    }, SOON);
  waiting.set(what, run);
}

function told({ kind, id, file, version }: WireChanged) {
  // The user's own names for them are in the settings.
  // A new connection brings values of its own.
  if (kind === "packages" || kind === "settings" || kind === "connections") soon("known", readKnown);
  if (kind === "packages" || kind === "connections") soon("connections", readConnections);
  if (kind === "packages" || kind === "settings") return soon("parts", readParts);
  if (kind !== "widgets" && kind !== "pieces" && kind !== "themes" && kind !== "screens") return;
  if (id === undefined) return;
  // What lies beside it is only in the list of all.
  if (file !== undefined) soon("parts", readParts);
  else soon(`${kind}/${id}`, () => readOne(kind, id, version === undefined));
}

const readAll = () => Promise.all([readParts(), readKnown(), readConnections()]);

let hasBegun = false;
function begin() {
  if (hasBegun) return;
  hasBegun = true;
  // Before anything is read: what changes after that is told.
  const live = theLive();
  live.on("files", ({ files }) => files.forEach(told));
  // One that answers now can have brought others, or be read from another program.
  live.onStates(() => soon("known", readKnown));
  onServer(() => void readAll());
  onAgain(() => void readAll());
}

/** What each value is, asked for anew: a sensor program that is only read while somebody asks for it can have gone from it. */
export async function again() {
  // Another PC isn't told how the sources are.
  if (isEditor || now.known?.some(({ source }) => isOwn(source) || isOtherPc(source))) await readKnown();
}

const wondering = seldom(readKnown);
/** There is a value by this name, and nobody has said what it is. */
export const wonder = wondering.wonder;

/** Whether another PC isn't told what this value of a plugin is, nor that there is one. */
export function isUntold(name: string): boolean {
  if (!isEditor || !name.startsWith("pkg.") || !now.known) return false;
  // One of a row has its list's name before its own.
  return !now.known.some(({ id }) => name === id || name.startsWith(`${id}.`));
}

const listen = (call: () => void) => {
  listeners.add(call);
  begin();
  return () => listeners.delete(call);
};

/**
 * The same with the screens as the server has them now: what was told of one just before can be on its way. Undefined when it
 * can't say.
 */
export async function withScreensNow(around: Around): Promise<Around | undefined> {
  const parts = await read<WireParts>("/api/parts");
  return parts && { ...around, screens: named(parts.screens, around.screens) };
}

/** What each value is, also while the rest of it can't be read. Undefined until that is there. */
export const useKnown = () => useSyncExternalStore(listen, () => now.known);

/** Undefined until all of it is there. */
export const useAround = () => useSyncExternalStore(listen, () => whole);
