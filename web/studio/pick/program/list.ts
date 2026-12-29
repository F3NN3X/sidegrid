// The programs a key may start, as the user's list in the settings has them. A key has the id of one and nothing else, so what it starts
// is always what the list says. Pure.
import type { OwnGame, Program, Settings } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { put } from "../../files/fields.ts";
import { isItem } from "../../form/settings.ts";

/** The command, and what it is given (programs/mod.rs). */
export const START = "programs.start";
export const PROGRAM = "program";

/** What a program is started with. */
export type Entry = Pick<Program, "title" | "run"> & { with: readonly string[] };

const RANDOM = 6;
/**
 * A new id: the name, for whoever reads the file, and something nobody can guess. A screen from elsewhere that names one has it from this
 * PC, and never by luck.
 */
export function newId(title: string): string {
  const name = title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, 30)
    .replace(/^-+|-+$/g, "");
  const random = [...crypto.getRandomValues(new Uint8Array(RANDOM))].map((n) => n.toString(16).padStart(2, "0"));
  return `${name || "program"}-${random.join("")}`;
}

/** What one is called that isn't on the list, as far as its id says it. */
export const calledBy = (id: string) => id.replace(/-[0-9a-f]{12}$/, "").replaceAll("-", " ");

const withApproved = (doc: Settings, all: Program[]): Settings => {
  const { approved: _, ...safety } = doc.safety ?? {};
  const next = all.length > 0 ? { ...safety, approved: all } : safety;
  return put(doc, "safety", Object.keys(next).length > 0 ? next : undefined);
};

/** The settings with this one allowed, in the place of the one with this id or behind the others. */
export const allowing =
  (id: string, { title, run, with: given }: Entry) =>
  (doc: Settings): Settings => {
    const all = doc.safety?.approved ?? [];
    const next: Program = { id, title, run, ...(given.length > 0 && { with: [...given] }) };
    const isThere = all.some((one) => one.id === id);
    return withApproved(doc, isThere ? all.map((one) => (one.id === id ? next : one)) : [...all, next]);
  };

export const without =
  (id: string) =>
  (doc: Settings): Settings =>
    withApproved(
      doc,
      (doc.safety?.approved ?? []).filter((one) => one.id !== id),
    );

/** The settings with the starting of programs switched on. */
export const switchedOn = (doc: Settings): Settings => put(doc, "safety", { ...doc.safety, commands: true });

/** A command, and which of its words says what it is for. */
export interface Of {
  command: string;
  key: string;
  /** The setting of a widget in which several of them are picked. */
  list?: string;
}

/** How often something in this starts it. */
export function count(node: unknown, id: string, of: Of): number {
  if (Array.isArray(node)) return node.reduce((sum: number, one) => sum + count(one, id, of), 0);
  if (!isItem(node)) return 0;
  const { do: does, with: given } = node as { do?: unknown; with?: unknown };
  const own = does === of.command && isItem(given) && (given as Record<string, unknown>)[of.key] === id ? 1 : 0;
  const listed = of.list && (node as Record<string, unknown>)[of.list];
  const isPicked = Array.isArray(listed) && listed.includes(id);
  return Object.values(node).reduce((sum: number, one) => sum + count(one, id, of), isPicked ? own + 1 : own);
}

/**
 * Where it is started from: the pages with a key for it, the widgets and shared parts of the user's own, and the games they added. `of`: it is something else
 * than a program.
 */
export function usesOf(
  id: string,
  { screens, widgets, pieces }: Pick<Around, "screens" | "widgets"> & Partial<Pick<Around, "pieces">>,
  games: readonly OwnGame[] = [],
  of: Of = { command: START, key: PROGRAM },
): string[] {
  const onScreens = [...screens.values()].flatMap(({ doc }) => {
    if (!doc) return [];
    const { pages, ...rest } = doc;
    const own = pages.filter((page) => count(page, id, of) > 0).map((page) => `${doc.title}, page ${page.title}`);
    return count(rest, id, of) > 0 ? [doc.title, ...own] : own;
  });
  const inWidgets = [...widgets.values()].flatMap(({ doc }) =>
    doc && count(doc, id, of) > 0 ? [`the widget ${doc.title}`] : [],
  );
  const inShared = [...(pieces?.values() ?? [])].flatMap(({ doc }) =>
    doc && count(doc, id, of) > 0 ? [`the shared part ${doc.title}`] : [],
  );
  const inGames = games.filter((game) => game.program === id).map((game) => `your game ${game.title}`);
  return [...onScreens, ...inWidgets, ...inShared, ...inGames];
}
