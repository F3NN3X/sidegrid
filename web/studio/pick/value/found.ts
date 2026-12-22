// Every value there is as something to choose: what it is called, and where it is from. Pure.
import { own } from "../../../engine/own.ts";
import { calledIn, safe } from "../../../engine/values/names.ts";
import type { ValueSetting, WireSource, WireValue } from "../../../formats/types.ts";

type Type = WireValue["type"];
export type Only = ValueSetting["only"];

export interface Found {
  /** Such as `cpu.load`, or `drives.disk-c.temp` of one in a list. */
  id: string;
  /** Of one in a list its name comes first: Disk C, temperature. */
  label: string;
  type: Type;
  /** The title of its source. */
  from: string;
  /** Nobody gives the values of its source now. */
  isAway: boolean;
}

/** Sidegrid's own sources in the order they are looked for. The connections of plugins come after them, and at last what has no meaning. */
const ORDER =
  "pc batteries media audio wavelink game steam clock calendar timer weather obs twitch youtube chat deck ping agents alerts services app".split(
    " ",
  );
const LAST = "sensors";
const placeOf = (source: string) =>
  source === LAST ? ORDER.length + 1 : ORDER.includes(source) ? ORDER.indexOf(source) : ORDER.length;

/** Only offered where a setting asks for them: nothing else can show one. */
const RARE: readonly Type[] = ["list", "series", "meter", "id"];
export const isOffered = (type: Type, only: Only) =>
  only ? (only as readonly Type[]).includes(type) : !RARE.includes(type);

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

/** All that can be chosen, first of the sources that answer. Of each source those in its lists come last. */
export function allOf({ known, sources, rows, answers, only }: Asked): Found[] {
  const offered = known.filter((value) => isOffered(value.type, only));
  const lists = known.filter(hasNames);
  const by = (all: WireValue[], id: string) => all.filter(({ source }) => source === id);
  const all = sources.map(({ id, title, reader }) => ({ id, from: title, isAway: answers(reader) === false }));
  all.sort((a, b) => Number(a.isAway) - Number(b.isAway) || placeOf(a.id) - placeOf(b.id));
  return all.flatMap(({ id, from, isAway }) => [
    ...by(offered, id).map((one) => ({ id: one.id, label: one.label, type: one.type, from, isAway })),
    ...by(lists, id)
      .flatMap((list) => ofRows(list, rows.get(list.id) ?? []))
      .filter(({ type }) => isOffered(type, only))
      .map((one) => ({ ...one, from, isAway })),
  ]);
}

/** What was typed, as words. */
export const wordsIn = (asked: string) => asked.toLowerCase().split(/\s+/).filter(Boolean);

/** Those that have each word somewhere, and first those that begin with what is typed. */
export function find(all: readonly Found[], asked: string): readonly Found[] {
  const words = wordsIn(asked);
  if (words.length === 0) return all;
  const texts = new Map(all.map((one) => [one, `${one.label} ${one.id} ${one.from}`.toLowerCase()]));
  const has = all.filter((one) => words.every((word) => texts.get(one)?.includes(word)));
  const begins = (one: Found) => one.label.toLowerCase().startsWith(words[0]) || one.id.startsWith(words[0]);
  return [...has.filter(begins), ...has.filter((one) => !begins(one))];
}
