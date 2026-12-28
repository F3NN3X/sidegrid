// A condition as a sentence: what a value can be asked, how that is written in the file, and whether it is true now. Pure. What isn't
// known here is told in words, and stays as it is until all of it is taken away.
import { type Get, holds } from "../../../engine/logic/condition.ts";
import type { Bound, Comparison, Condition, ConditionScalar } from "../../../formats/types.ts";
import { isItem } from "../../form/settings.ts";

export type Ask = "on" | "off" | "above" | "below" | "between" | "is" | "not" | "has" | "missing" | "changes";
/** What a value is, as far as it says what can be asked. `any`: nobody knows. */
export type Sort = "switch" | "number" | "text" | "list" | "thing" | "any";

const ASKS: Record<Sort, readonly Ask[]> = {
  switch: ["on", "off", "missing"],
  number: ["above", "below", "between", "is", "not", "missing"],
  text: ["is", "not", "has", "on", "off", "missing"],
  list: ["on", "off", "has", "missing"],
  thing: ["on", "off", "missing"],
  any: ["on", "off", "is", "not", "above", "below", "between", "has", "missing"],
};
/** `isMoment`: it is for what happens once, such as an alert, so a change can be asked for. */
export const asksOf = (sort: Sort, isMoment = false): readonly Ask[] =>
  isMoment ? [...ASKS[sort], "changes"] : ASKS[sort];

export function sortOf(type: string | undefined, now: unknown): Sort {
  if (type === "bool" || (!type && typeof now === "boolean")) return "switch";
  if (type === "number" || (!type && typeof now === "number")) return "number";
  if (type === "text" || type === "word" || type === "id" || (!type && typeof now === "string")) return "text";
  if (type === "list" || (!type && Array.isArray(now))) return "list";
  return type ? "thing" : "any";
}

const WORDS: Record<Ask, string> = {
  on: "is on",
  off: "isn't on",
  above: "is over",
  below: "is under",
  between: "is between",
  is: "is",
  not: "isn't",
  has: "contains",
  missing: "is unknown",
  changes: "changes",
};
const OTHERS: Partial<Record<Sort, Partial<Record<Ask, string>>>> = {
  // Many of them are called what is so then: "A game is running".
  switch: { on: "yes", off: "no" },
  number: { on: "isn't 0", off: "is 0 or not known" },
  text: { on: "has text", off: "has no text" },
  list: { on: "has items", off: "is empty" },
  thing: { on: "is there", off: "isn't there" },
  any: { on: "is on or there", off: "is off or not there" },
};
export const wordsOf = (ask: Ask, sort: Sort) => OTHERS[sort]?.[ask] ?? WORDS[ask];

const isScalar = (one: unknown): one is ConditionScalar => ["string", "number", "boolean"].includes(typeof one);
/** Whether it is an end to compare with: auto is for a scale, and here nothing is over it. */
const isBound = (one: unknown): one is Bound => typeof one === "number" || (typeof one === "string" && one !== "auto");
/** What is asked, by the fields that say so. Anything else in the file is more than one sentence has. */
const FIELDS: Record<string, { ask: Ask; fits: (value: unknown) => boolean }> = {
  is: { ask: "is", fits: (one) => (Array.isArray(one) ? one.length > 0 && one.every(isScalar) : isScalar(one)) },
  not: { ask: "not", fits: (one) => (Array.isArray(one) ? one.length > 0 && one.every(isScalar) : isScalar(one)) },
  above: { ask: "above", fits: isBound },
  below: { ask: "below", fits: isBound },
  has: { ask: "has", fits: (one) => typeof one === "string" || typeof one === "number" },
  missing: { ask: "missing", fits: (one) => one === true },
  changes: { ask: "changes", fits: (one) => one === true },
};

/** One sentence about one value. Undefined: it is several, or of another version. */
export function asked(condition: unknown): { value: string; ask: Ask } | undefined {
  if (typeof condition === "string")
    return condition.startsWith("!") ? { value: condition.slice(1), ask: "off" } : { value: condition, ask: "on" };
  if (!isItem(condition) || typeof condition.value !== "string") return undefined;
  const { value, ...rest } = condition;
  const fields = Object.keys(rest);
  if (!fields.every((name) => Object.hasOwn(FIELDS, name) && FIELDS[name].fits(rest[name]))) return undefined;
  if (fields.length === 2 && fields.includes("above") && fields.includes("below")) return { value, ask: "between" };
  return fields.length === 1 ? { value, ask: FIELDS[fields[0]].ask } : undefined;
}

export type Way = "all" | "any";
/** Several of them, and whether all or one has to be true. Undefined: it isn't that, or there is more in it. */
export function groupOf(condition: unknown): { way: Way; parts: readonly Condition[] } | undefined {
  if (!isItem(condition)) return undefined;
  const [way, ...more] = Object.keys(condition);
  if ((way !== "all" && way !== "any") || more.length > 0) return undefined;
  const parts = condition[way];
  return Array.isArray(parts) && parts.length > 0 ? { way, parts } : undefined;
}
export const grouped = (way: Way, parts: readonly unknown[]) => ({ [way]: parts }) as unknown as Condition;

/** Most of what is a percentage is a load, and that is much from here on. */
const MUCH = 80;
/**
 * A round number to begin with that the value isn't over now, so nothing is true only because it was just made. `unread`: the one for a
 * value that nobody has said.
 */
export function overNow(unit: string | undefined, now: unknown, unread = 0): number {
  if (unit === "%") return MUCH;
  if (typeof now !== "number" || !Number.isFinite(now)) return unread;
  if (now <= 0) return 0;
  const step = 10 ** Math.floor(Math.log10(now)) / 2;
  return Number((Math.ceil((now * 1.1) / step) * step).toPrecision(3));
}

/**
 * The same value asked something else, with what it was held against as far as that fits. `over`: the number to begin with, when there is
 * none yet.
 */
export function ask(value: string, next: Ask, sort: Sort, before?: Condition, over = 0): Condition {
  const { is, not, above, below, has } = (isItem(before) ? before : {}) as Partial<Comparison>;
  const one = is ?? not ?? (has === undefined ? undefined : has);
  const start = sort === "number" ? 0 : sort === "switch" ? true : "";
  const [low, high] = [above ?? below ?? over, below ?? above ?? over];
  switch (next) {
    case "on":
      return value;
    case "off":
      return `!${value}`;
    case "above":
      return { value, above: low };
    case "below":
      return { value, below: high };
    case "between":
      return { value, above: low, below: high };
    case "is":
      return { value, is: one ?? start };
    case "not":
      return { value, not: one ?? start };
    case "has": {
      const text = Array.isArray(one) ? one[0] : one;
      return { value, has: typeof text === "string" || typeof text === "number" ? text : "" };
    }
    case "missing":
      return { value, missing: true };
    case "changes":
      return { value, changes: true };
  }
}

/** In the place of a number that is still to be chosen. It is only in a form: a file can't have it. */
export const UNCHOSEN = Number.NaN;
/** Whether a number in it, however deep, is still to be chosen. */
export function isUnchosen(condition: unknown): boolean {
  const group = groupOf(condition);
  if (group) return group.parts.some(isUnchosen);
  return isItem(condition) && Object.values(condition).some(Number.isNaN);
}

/** The first thing to ask of a value that was just chosen. */
export const first = (value: string, sort: Sort, over?: number): Condition =>
  ask(value, ASKS[sort][0], sort, undefined, over);

/** About another value. What was asked stays when the new one is a number too, or when it can be asked of any. */
export function about(condition: Condition, value: string, before: Sort, sort: Sort, over?: number): Condition {
  const was = asked(condition)?.ask;
  const stays =
    was === "missing" || was === "changes" || (before === sort && (sort === "number" || was === "on" || was === "off"));
  if (!was || !stays) return first(value, sort, over);
  return typeof condition === "string" ? ask(value, was, sort) : ({ ...condition, value } as Condition);
}

export type Now = "yes" | "no" | "unknown";
const isKnown = (value: unknown) => value !== undefined && value !== null;

/**
 * Whether it is true now. "yes" is said exactly when it holds. Otherwise it is "unknown" as long as what it asks for isn't known: with
 * that it could be true.
 */
export function nowOf(condition: unknown, get: Get): Now {
  const group = groupOf(condition);
  if (group) {
    const all = group.parts.map((part) => nowOf(part, get));
    const [ends, other]: [Now, Now] = group.way === "all" ? ["no", "yes"] : ["yes", "no"];
    return all.includes(ends) ? ends : all.includes("unknown") ? "unknown" : other;
  }
  if (typeof condition !== "string" && !isReadable(condition)) return "unknown";
  const own = condition as string | Comparison;
  if (holds(own, get)) return "yes";
  if (typeof own === "string") return isKnown(get(own.replace(/^!/, ""))) ? "no" : "unknown";
  if (own.missing) return "no";
  const names = [own.value, own.above, own.below].filter((one) => typeof one === "string" && one !== "auto");
  return names.every((name) => isKnown(get(name as string))) ? "no" : "unknown";
}

/** Whether the engine knows all that a comparison has in it. */
const isReadable = (one: unknown): boolean =>
  isItem(one) &&
  typeof one.value === "string" &&
  Object.keys(one).every((name) => name === "value" || Object.hasOwn(FIELDS, name));

export interface Tell {
  /** What people call a value. */
  name: (value: string) => string;
  sort: (value: string) => Sort;
  /** A number that it isn't over now. */
  over: (value: string) => number;
  /** What people read for a word or a number of it, with its unit. */
  word: (value: string, word: ConditionScalar) => string;
}

/** A name that says it already, such as "A game is running". */
const VERB = / (is|are) /;
const NOT: Record<string, string> = { is: "isn't", are: "aren't" };
/** The name of a switch when it is off, when it says it is on. Undefined: it says neither. */
export const denied = (name: string) =>
  VERB.test(name) ? name.replace(VERB, (_, verb: string) => ` ${NOT[verb]} `) : undefined;
/** What a name asks: "Whether the host answers". */
const ASKED = /^Whether (.)/;

const JOINS = { all: " and ", any: " or " };

/** All of it in words, however deep it is. */
export function inWords(condition: unknown, tell: Tell, isInside = false): string {
  const group = groupOf(condition);
  if (group) {
    const all = group.parts.map((part) => inWords(part, tell, true)).join(JOINS[group.way]);
    return isInside && group.parts.length > 1 ? `(${all})` : all;
  }
  if (typeof condition === "string") {
    const { value, ask: what } = asked(condition) as { value: string; ask: Ask };
    const sort = tell.sort(value);
    const name = tell.name(value);
    const off = sort === "switch" ? denied(name) : undefined;
    if (off !== undefined) return what === "on" ? name : off;
    return `${name}${sort === "switch" ? ":" : ""} ${wordsOf(what, sort)}`;
  }
  if (!isReadable(condition)) return `Unsupported condition. Check for updates. Details: ${JSON.stringify(condition)}`;
  const { value, ...rest } = condition as Comparison;
  const word = (one: unknown) => (isScalar(one) ? tell.word(value, one) : JSON.stringify(one));
  const bound = (one: unknown) => (typeof one === "string" ? tell.name(one) : word(one));
  const both = asked(condition)?.ask === "between";
  if (both) return `${tell.name(value)} is between ${bound(rest.above)} and ${bound(rest.below)}`;
  const parts = Object.entries(rest).map(([name, against]) => {
    const words = wordsOf(FIELDS[name].ask, tell.sort(value));
    if (name === "missing" || name === "changes") return words;
    if (name === "above" || name === "below") return `${words} ${bound(against)}`;
    return `${words} ${[against]
      .flat()
      .map(word)
      .join(name === "not" ? " nor " : " or ")}`;
  });
  const name = tell.name(value);
  // "The host answers: Doesn't answer or This PC has no network"
  if (rest.is !== undefined && parts.length === 1 && ASKED.test(name))
    return `${name.replace(ASKED, (_, letter: string) => letter.toUpperCase())}: ${[rest.is].flat().map(word).join(" or ")}`;
  return `${name} ${parts.join(" and ")}`;
}
