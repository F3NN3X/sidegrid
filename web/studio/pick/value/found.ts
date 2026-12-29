// Every value there is as something to choose: what it is called, and where it is from. Pure.
import { own } from "../../../engine/own.ts";
import { calledIn, safe } from "../../../engine/values/names.ts";
import { isBound } from "../../../engine/values/personal.ts";
import type { ValueSetting, WireSource, WireValue } from "../../../formats/types.ts";
import { isOwn, OTHER_PCS } from "../sensors/own.ts";

type Type = WireValue["type"];
export type Only = ValueSetting["only"];

export interface Found {
  /** Such as `cpu.load`, or `drives.disk-c.temp` of one in a list. */
  id: string;
  /** Of one in a list its name comes first: Disk C, temperature. */
  label: string;
  type: Type;
  /** The name it came with, when the user calls it something else. */
  given?: string;
  /** The title of its source. */
  from: string;
  /** Nobody gives the values of its source now. */
  isAway: boolean;
  /** What it is now, when the server has no value by this name. */
  now?: string;
}

/** Sidegrid's own sources in the order they are looked for. The connections of plugins come after them, and at last what has no meaning. */
const ORDER =
  "pc batteries heart media audio wavelink spotify game steam clock calendar timer weather onair obs meld twitch youtube streamerbot chat discord deck energy internet news ping openrgb agents alerts services app".split(
    " ",
  );
const LAST = "sensors";
const placeOf = (source: string) => {
  // A place of the weather comes right after the weather.
  const [first] = source.split(".");
  // The program that isn't the main one comes after that one.
  if (isOwn(first)) return ORDER.length + 2;
  if (first === OTHER_PCS) return ORDER.length + 3;
  return first === LAST ? ORDER.length + 1 : ORDER.includes(first) ? ORDER.indexOf(first) : ORDER.length;
};
/** The sources as they stand in every list: first those that answer. */
export const inOrder = <T extends { id: string; isAway?: boolean }>(sources: readonly T[]): T[] =>
  sources.toSorted((a, b) => Number(a.isAway ?? 0) - Number(b.isAway ?? 0) || placeOf(a.id) - placeOf(b.id));

/** Only offered where a setting asks for them: nothing else can show one. */
const RARE: readonly Type[] = ["list", "series", "meter", "id"];
export const isOffered = (type: Type, only: Only) =>
  only ? (only as readonly Type[]).includes(type) : !RARE.includes(type);

/** The same values as `obs.*` and `meld.*`, for a card with one of the two chosen. */
const TWICE = /^onair\.(obs|meld)\./;

/** What one in a list can have that is a value by itself. */
const PARTS: readonly Type[] = ["number", "bool", "word", "time"];
/** Whether those in a list have names, so that one of them can be chosen by it. */
export const hasNames = ({ type, fields }: WireValue) => type === "list" && own(fields, "name") !== undefined;

/** The values of those in a list, as far as each has them now. */
function ofRows(list: WireValue, rows: readonly unknown[]): Pick<Found, "id" | "label" | "type">[] {
  const { id, key = "id", fields = {} } = list;
  const seen = new Set<string>();
  return rows.flatMap((one) => {
    const row = (one ?? {}) as Record<string, unknown>;
    const [word, name] = [safe(row[key]), row.name];
    // Two with the same name can't be told apart: a value is of the first one.
    if (!word || seen.has(word) || typeof name !== "string") return [];
    seen.add(word);
    return Object.entries(fields).flatMap(([field, { type = "number", label }]) =>
      field === key || row[field] === undefined || row[field] === null || !PARTS.includes(type as Type)
        ? []
        : [{ id: `${id}.${word}.${field}`, label: calledIn(name, field, label), type: type as Type }],
    );
  });
}

interface Asked {
  known: readonly WireValue[];
  sources: readonly WireSource[];
  /** What is in each list now, by its name. */
  rows: ReadonlyMap<string, readonly unknown[]>;
  /** Whether a source answers now, by who reads it. Undefined: nobody has said. */
  answers: (reader: string | undefined) => boolean | undefined;
  only: Only;
}

/** The sources that the user has hidden. */
export const hiddenOf = (sources: readonly WireSource[]) => sources.filter(({ hidden }) => hidden);

/** All that can be chosen but of sources that are hidden, first of the sources that answer. Of each source those in its lists come last. */
export function allOf({ known: every, sources, rows, answers, only }: Asked): Found[] {
  const known = every.filter(({ id }) => !TWICE.test(id) && !isBound(id));
  const offered = known.filter((value) => isOffered(value.type, only));
  const lists = known.filter(hasNames);
  const by = (all: WireValue[], id: string) => all.filter(({ source }) => source === id);
  const all = sources
    .filter(({ hidden }) => !hidden)
    .map(({ id, title, reader }) => ({ id, from: title, isAway: answers(reader) === false }));
  return inOrder(all).flatMap(({ id, from, isAway }) => [
    ...by(offered, id).map(({ id, label, given, type }) => ({ id, label, given, type, from, isAway })),
    ...by(lists, id)
      .flatMap((list) => ofRows(list, rows.get(list.id) ?? []))
      .filter(({ type }) => isOffered(type, only))
      .map((one) => ({ ...one, from, isAway })),
  ]);
}

/** What was typed, as words. */
export const wordsIn = (asked: string) => asked.toLowerCase().split(/\s+/).filter(Boolean);

/** Those that have each word somewhere, and first those that begin with what is typed. */
export function find<T extends Pick<Found, "id" | "label" | "given" | "from">>(
  all: readonly T[],
  asked: string,
): readonly T[] {
  const words = wordsIn(asked);
  if (words.length === 0) return all;
  const texts = new Map(all.map((one) => [one, `${one.label} ${one.given ?? ""} ${one.id} ${one.from}`.toLowerCase()]));
  const has = all.filter((one) => words.every((word) => texts.get(one)?.includes(word)));
  const begins = (one: T) => one.label.toLowerCase().startsWith(words[0]) || one.id.startsWith(words[0]);
  return [...has.filter(begins), ...has.filter((one) => !begins(one))];
}
