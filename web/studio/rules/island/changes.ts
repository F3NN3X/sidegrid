// What can be done with the island of a screen. Only what differs from how it comes is in the file, and what the server would refuse is
// never made: values that nobody asked for, or a rule for what has just changed that doesn't say for how long. Pure.
import type { Condition, Island, IslandRule, IslandValue, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { idFor } from "../../files/names.ts";
import { same } from "../../files/parts.ts";
import { GONE, type ListChange } from "../../form/settings.ts";
import { isMoment } from "../alerts/asks.ts";
import { RANKS, READY, type Ready } from "./ready.ts";

/** How many of each the file can have. */
export const [MOST_RULES, MOST_VALUES] = [40, 3];
/** Seconds something that has just changed is shown, until somebody says otherwise. */
export const MOMENT = 5;

/** What the engine takes where nobody says anything. What isn't here is as the theme or the settings have it. */
export const FIRST = {
  idle: ["time"],
  every: 0,
  edge: "top",
  shape: "pill",
  inset: 8,
  size: "M",
  scale: 1,
  reserve: false,
  colors: "theme",
  opacity: 100,
  shadow: true,
  motion: "lively",
  group: false,
  close: 0,
} as const satisfies Partial<Island>;

/** Undefined from it: there is nothing left to change. */
export type OnIsland = (island: Island) => Island | undefined;
export type OnRule = (rule: IslandRule) => IslandRule | undefined;

/** A screen that never had one doesn't get it on because somebody looked at what it could be. */
export const onIsland =
  (change: OnIsland): Change<Screen> =>
  (doc) => {
    const next = change(doc.island ?? { off: true });
    return next && { ...doc, island: next };
  };

const usual = (key: keyof Island): unknown => (FIRST as Partial<Island>)[key];
/** Whether it is as it comes, whatever the file says of it. */
export const isUsual = (island: Island, key: keyof Island) =>
  island[key] === undefined || same(island[key], usual(key));

/** What is chosen once more changes nothing, also where the file says it although it needn't. */
export const setOne =
  <K extends keyof Island>(key: K, value: Island[K] | undefined): OnIsland =>
  (island) => {
    if (same(island[key] ?? usual(key), value ?? usual(key))) return island;
    return put(island, key, same(value, usual(key)) ? undefined : value);
  };

export const setOn =
  (isOn: boolean): OnIsland =>
  (island) =>
    (island.off !== true) === isOn ? island : put(island, "off", isOn ? undefined : true);

type Words = Extract<NonNullable<Island["idle"]>, readonly unknown[]>;
export type Word = Words[number];
const WORDS: readonly Word[] = ["time", "date", "values", "next"];

/** What it shows while nothing happens. Undefined: a line, or nothing at all. */
export const wordsOf = ({ idle = [...FIRST.idle] as unknown as Words }: Island): readonly Word[] | undefined =>
  typeof idle === "string" ? undefined : idle;

/** The values are only there with their word, and the word only with values. */
function withWords(island: Island, words: readonly Word[], values: readonly IslandValue[] | undefined): Island {
  const own = values?.length ? values : undefined;
  const all = words.filter((word) => word !== "values" || own);
  const next = put(island, "values", own as Island["values"]);
  return setOne("idle", (all.length > 0 ? all : FIRST.idle) as unknown as Words)(next) ?? next;
}

/** One more or one less. A new one stands where it usually does, and the others keep their order. The last one stays. */
export const setWord =
  (word: Exclude<Word, "values">, isOn: boolean): OnIsland =>
  (island) => {
    const words = wordsOf(island) ?? [];
    if (words.includes(word) === isOn) return island;
    if (!isOn) return words.length === 1 ? island : withWords(island, without(words, word), island.values);
    return withWords(island, withWord(words, word), island.values);
  };

const without = (words: readonly Word[], word: Word) => words.filter((one) => one !== word);
function withWord(words: readonly Word[], word: Word): Word[] {
  if (words.includes(word)) return [...words];
  const at = words.findIndex((one) => WORDS.indexOf(one) > WORDS.indexOf(word));
  return words.toSpliced(at < 0 ? words.length : at, 0, word);
}

/** A line or nothing, or else a list again: the one there was, if somebody still knows it. */
export const setIdle =
  (to: "line" | "hidden" | "list", before?: Pick<Island, "idle" | "values">): OnIsland =>
  (island) => {
    if (to !== "list") return island.idle === to ? island : { ...put(island, "values", undefined), idle: to };
    if (wordsOf(island)) return island;
    const { idle: _, ...rest } = island;
    return withWords(rest, (before && wordsOf(before)) ?? FIRST.idle, before?.values);
  };

/** Undefined: it is there already, or there are as many as there can be. */
export const addValue =
  (value: string): OnIsland =>
  (island) => {
    const { values = [] } = island;
    if (values.length >= MOST_VALUES || values.some((one) => one.value === value)) return undefined;
    return withWords(island, withWord(wordsOf(island) ?? FIRST.idle, "values"), [...values, { value }]);
  };

export const onValues =
  (change: ListChange): OnIsland =>
  (island) => {
    const next = change(island.values ?? []);
    if (next === GONE) return undefined;
    return withWords(island, wordsOf(island) ?? FIRST.idle, next as IslandValue[]);
  };

const withRules = (island: Island, rules: readonly IslandRule[]): Island =>
  put(island, "rules", rules.length > 0 ? (rules as Island["rules"]) : undefined);

/** What has just changed is over at once, so it says how long it is shown. */
export const settled = (rule: IslandRule): IslandRule =>
  rule.seconds === undefined && isMoment(rule) ? { ...rule, seconds: MOMENT } : rule;

/** One that is ready comes before those that would hide it, and turns the island on. */
export const addReady =
  (rule: IslandRule): OnIsland =>
  (island) => {
    const { rules = [] } = island;
    if (rules.length >= MOST_RULES || rules.some(({ id }) => id === rule.id)) return undefined;
    const rank = RANKS.indexOf(rule.id);
    const at = rules.findIndex(({ id }) => RANKS.indexOf(id) > rank);
    return withRules(setOn(true)(island) ?? island, rules.toSpliced(at < 0 ? rules.length : at, 0, rule));
  };

/** The same, with the one that belongs to it, as long as there is room for that. */
export const addWithOther =
  ({ rule, also }: Ready): OnIsland =>
  (island) => {
    const next = addReady(rule)(island);
    const other = READY.find((one) => one.rule.id === also);
    return next && other ? (addReady(other.rule)(next) ?? next) : next;
  };

/** At the end, with an id of its own. */
export const addRule =
  (rule: Omit<IslandRule, "id">): OnIsland =>
  (island) => {
    const { rules = [] } = island;
    if (rules.length >= MOST_RULES) return undefined;
    // One that is ready is known by its id, so none of the user's own can have that.
    const taken = new Set([...rules.map(({ id }) => id as string), ...RANKS]);
    return withRules(island, [...rules, settled({ ...rule, id: idFor(rule.title, taken, "rule") } as IslandRule)]);
  };

export const onRule =
  (id: string, change: OnRule): OnIsland =>
  (island) => {
    const { rules = [] } = island;
    const at = rules.findIndex((rule) => rule.id === id);
    const next = rules[at] && change(rules[at]);
    return next && withRules(island, rules.with(at, next));
  };

/** It keeps what it waited for when there is nothing else to wait for. */
export const setWhen =
  (when: Condition): OnRule =>
  (rule) =>
    settled({ ...rule, when });

export const setSeconds =
  (seconds: number | undefined): OnRule =>
  (rule) =>
    settled(put(rule, "seconds", seconds || undefined));

export const removeRule =
  (id: string): OnIsland =>
  (island) => {
    const { rules = [] } = island;
    return rules.some((rule) => rule.id === id)
      ? withRules(
          island,
          rules.filter((rule) => rule.id !== id),
        )
      : undefined;
  };

/** One place up or down. At an end it stays. */
export const stepRule =
  (id: string, by: 1 | -1): OnIsland =>
  (island) => {
    const { rules = [] } = island;
    const at = rules.findIndex((rule) => rule.id === id);
    if (at < 0) return undefined;
    if (!rules[at + by]) return island;
    return withRules(island, rules.toSpliced(at, 1).toSpliced(at + by, 0, rules[at] as IslandRule));
  };
