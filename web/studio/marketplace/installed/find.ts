// Which of the installed packages are shown, in which order, and what is said of each in a word. Pure.
import type { WireMarketPackage, WireMarketUpdate, WirePackage } from "../../../formats/types.ts";
import { wordsIn } from "../../pick/value/found.ts";
import { KINDS } from "../words.ts";

export const SORTS = [
  { value: "name", title: "Name" },
  { value: "kind", title: "Kind" },
] as const;
export type Sort = (typeof SORTS)[number]["value"];

/** An installed one, with what Themely has of it and how it stands to that, as far as it is known. */
export interface Item {
  own: WirePackage;
  listed?: WireMarketPackage;
  update?: WireMarketUpdate;
  /** Themely has a newer version. */
  isBehind?: boolean;
}

export interface Word {
  word: string;
  /** It isn't used, or something of it isn't. */
  isBad?: boolean;
  /** Only the user can do something about it. */
  waits?: boolean;
}

const OFF: Record<Exclude<WirePackage["state"], "ok">, string> = {
  pulled: "Off, taken back",
  unvouched: "Off, not vouched for",
  changed: "Off, files changed",
  missing: "Off, files missing",
  unknown: "Off, never installed",
};
const UPDATE: Partial<Record<WireMarketUpdate["state"], Word>> = {
  asks: { word: "Update asks first", waits: true },
  account: { word: "Sign in to update", waits: true },
  failed: { word: "Update failed", isBad: true, waits: true },
  newer: { word: "Newer version" },
  later: { word: "Needs a newer Sidegrid" },
};

/** Undefined: there is nothing to say, it is just here. */
export function wordOf({ own, update, isBehind }: Item): Word | undefined {
  if (own.state !== "ok") return { word: OFF[own.state], isBad: true, waits: true };
  if (own.needs.some(({ state }) => state !== "ok")) return { word: "Lacks a package", isBad: true, waits: true };
  if (update) return UPDATE[update.state];
  return isBehind ? UPDATE.newer : undefined;
}

/** Those of KINDS that are in it. When its files can't be read it is what Themely says. */
export function kindsOf({ own: { inside }, listed }: Item): readonly string[] {
  if (!inside) return listed?.kinds ?? [];
  const has: Record<string, boolean> = {
    plugin: inside.plugin,
    widgets: inside.widgets.length > 0,
    themes: inside.themes.length > 0,
    screens: inside.screens.length > 0,
  };
  return KINDS.filter(({ id }) => has[id]).map(({ id }) => id);
}

/** Such as "Data source, 2 widgets, 1 theme". */
export function insideOf({ inside }: WirePackage): string {
  if (!inside) return "";
  const count = (all: readonly unknown[], one: string) =>
    all.length > 0 && `${all.length} ${one}${all.length === 1 ? "" : "s"}`;
  return [
    inside.plugin && "Data source",
    count(inside.widgets, "widget"),
    count(inside.themes, "theme"),
    count(inside.screens, "screen"),
  ]
    .filter(Boolean)
    .join(", ");
}

/** Such as "1.2.0 by acme". */
export const madeBy = ({ version, author }: WirePackage) =>
  [version, author && `by ${author}`].filter(Boolean).join(" ");

const placeOf = (item: Item) => {
  const [first] = kindsOf(item);
  const at = KINDS.findIndex(({ id }) => id === first);
  return at < 0 ? KINDS.length : at;
};
const byName = ({ own: a }: Item, { own: b }: Item) =>
  a.title.localeCompare(b.title, undefined, { numeric: true }) || a.id.localeCompare(b.id);

/** Those of a kind that have each word somewhere. `kind` left out: of all kinds. */
export function found(all: readonly Item[], asked: string, kind: string | undefined, sort: Sort): Item[] {
  const words = wordsIn(asked);
  const fits = ({ own: { id, title, author, inside } }: Item) => {
    const names = [...(inside?.widgets ?? []), ...(inside?.themes ?? []), ...(inside?.screens ?? [])];
    const text = [title, id, author, ...names.map((one) => one.title)].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  };
  return all
    .filter((item) => (kind === undefined || kindsOf(item).includes(kind)) && fits(item))
    .sort((a, b) => (sort === "kind" ? placeOf(a) - placeOf(b) : 0) || byName(a, b));
}

export interface Group {
  title: string;
  about?: string;
  items: Item[];
}

/** First those that wait for the user, then those from a publisher, and what somebody exported or was a file by itself. */
export function grouped(items: readonly Item[]): Group[] {
  const waits = (item: Item) => wordOf(item)?.waits === true;
  const rest = items.filter((item) => !waits(item));
  return [
    { title: "Look at these first", items: items.filter(waits) },
    { title: "Installed packages", items: rest.filter(({ own }) => !own.shared) },
    {
      title: "Shared files",
      about: "Somebody exported these, or they were a file by themselves. No publisher stands behind them.",
      items: rest.filter(({ own }) => own.shared),
    },
  ].filter((group) => group.items.length > 0);
}
