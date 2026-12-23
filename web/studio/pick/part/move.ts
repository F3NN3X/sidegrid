// Parts that come, go and move: rows and columns only. Each gives a new widget, in which every other part is the same object. Pure.
import type { Widget } from "../../../formats/types.ts";
import { nextId } from "../../files/names.ts";
import { kindOf, lineOf, nameOf, partAt, partsOf, type Spec } from "./parts.ts";

/** Beside a part along the way it lies in, or at one of its sides, or in it as the last. */
export type Side = "before" | "after" | "above" | "below" | "left" | "right" | "in";
export interface Goal {
  at: string;
  side: Side;
}
export interface Placed {
  widget: Widget;
  /** Where the part that it was about stands now. Undefined: it is gone. */
  at?: string;
}
export type Not = { why: string };
export const isNot = (one: object): one is Not => "why" in one;

/** What stands there goes. */
export const GOES = Symbol("it goes");

/** The same with something else at this place. All that isn't on the way there is the same object. */
export function changedAt(here: unknown, [step, ...rest]: readonly string[], to: (now: unknown) => unknown): unknown {
  if (step === undefined) return to(here);
  const next = changedAt((here as Record<string, unknown>)[step], rest, to);
  if (Array.isArray(here)) return next === GOES ? here.toSpliced(Number(step), 1) : here.with(Number(step), next);
  if (next !== GOES) return { ...(here as object), [step]: next };
  const { [step]: _, ...others } = here as Record<string, unknown>;
  return others;
}
const change = (widget: Widget, at: string, to: (now: unknown) => unknown) =>
  changedAt(widget, at.split("/"), to) as Widget;

export const isBox = (spec: object) => kindOf(spec) === "col" || kindOf(spec) === "row";
const insideOf = (spec: Spec) => spec[kindOf(spec) as string] as Spec[];
const placeOf = (widget: Widget, spec: Spec) => partsOf(widget).find((part) => part.spec === spec)?.at;

/** The row or column a part is in, and which one it is there. Undefined: it stands alone in its place. */
export function listAt(at: string): { box: string; way: "col" | "row"; number: number } | undefined {
  const [, box, way, number] = /^(.+)\/(col|row)\/(\d+)$/.exec(at) ?? [];
  return box === undefined ? undefined : { box, way: way as "col" | "row", number: Number(number) };
}

/** Each arrangement has parts and names of its own. */
export const rootOf = (at: string) => /^(layouts\/[^/]+|details\/view|view)/.exec(at)?.[0] ?? at;

/** The list whose items a part is drawn for, by where that stands. */
const eachOf = (widget: Widget, at: string) =>
  lineOf(widget, at)
    .slice(0, -1)
    .findLast(({ spec }) => ["repeat", "table", "timeline"].some((kind) => kind in spec))?.at;

const LISTS = ["repeat", "table", "timeline"];
const IN_LIST = ["as", "columns", "where", "sort", "state", "tap"];
const OF_ITEM = /^[-!]?item\.|^n$|\{[^{}]*\b(item\b|n[:}])|\{n\}/;
const OF_OUTER = /^[-!]?up\.|\{[^{}]*\bup\./;

/** Whether it says something of the item it is drawn for. What a list in it says of its own items doesn't count. */
export function saysOfItem(node: unknown, inside = 0): boolean {
  if (typeof node === "string") return (inside === 0 && OF_ITEM.test(node)) || (inside < 2 && OF_OUTER.test(node));
  if (typeof node !== "object" || node === null) return false;
  const isList = LISTS.some((kind) => kind in node);
  return Object.entries(node).some(([key, one]) =>
    saysOfItem(one, isList && IN_LIST.includes(key) ? inside + 1 : inside),
  );
}

/** Puts it there. Where nothing lies that way yet, it makes a row or a column of the two, with the share of room the one there had. */
function put(widget: Widget, { at, side }: Goal, made: Spec): Widget {
  const there = partAt(widget, at)?.spec as Spec;
  const list = listAt(at);
  const isFirst = side === "before" || side === "above" || side === "left";
  const inIt = (box: string, spec: Spec, number: number) =>
    change(widget, `${box}/${kindOf(spec)}`, (all) => (all as Spec[]).toSpliced(number, 0, made));
  if (side === "in") {
    if (isBox(there)) return inIt(at, there, insideOf(there).length);
    if (kindOf(there) === "rings" && !there.middle)
      return change(widget, at, (now) => ({ ...(now as Spec), middle: made }));
  }
  const way =
    side === "above" || side === "below" ? "col" : side === "left" || side === "right" ? "row" : (list?.way ?? "col");
  if (list?.way === way) {
    const box = partAt(widget, list.box)?.spec as Spec;
    return inIt(list.box, box, list.number + (isFirst ? 0 : 1));
  }
  // All of an arrangement, that lies this way already.
  if (!list && kindOf(there) === way) return inIt(at, there, isFirst ? 0 : insideOf(there).length);
  const both = isFirst ? [made, there] : [there, made];
  const own: Record<string, unknown> = { gap: 8, ...(there.grow !== undefined && { grow: there.grow }) };
  // In the order they have there: undo knows a field by its name, and leaves those that are in both where they stand.
  const order = [...new Set([...Object.keys(there).filter((key) => key in own), ...Object.keys(own)])];
  return change(widget, at, () => ({ [way]: both, ...Object.fromEntries(order.map((key) => [key, own[key]])) }));
}

/** Takes it out, with what would be left empty round it. */
function without(widget: Widget, at: string): Widget | Not {
  let goes = at;
  for (;;) {
    const outer = lineOf(widget, goes).at(-2);
    if (!outer) return { why: "It is all that is here. Put something else in first" };
    const [key = "", number] = goes.slice(outer.at.length + 1).split("/");
    const all = outer.spec[key];
    if (Array.isArray(all) && all.length > 1) return change(widget, `${outer.at}/${key}/${number}`, () => GOES);
    if (key === "middle" || (key === "as" && kindOf(outer.spec) === "timeline"))
      return change(widget, `${outer.at}/${key}`, () => GOES);
    goes = outer.at;
  }
}

export function add(widget: Widget, goal: Goal, made: Spec): Placed {
  // One of its own, so it is found again.
  const own = { ...made };
  const next = put(widget, goal, own);
  return { widget: next, at: placeOf(next, own) };
}

/** It goes, with all that is in it. */
export function remove(widget: Widget, at: string): Placed | Not {
  const next = without(widget, at);
  return isNot(next) ? next : { widget: next };
}

/** Why it can't go there. Undefined: it can. */
export function whyNot(widget: Widget, at: string, goal: Goal): string | undefined {
  if (goal.at === at || goal.at.startsWith(`${at}/`)) return "It can't go into itself";
  if (rootOf(at) !== rootOf(goal.at)) return "It stays in its own arrangement";
  const spec = partAt(widget, at)?.spec;
  const isOther = eachOf(widget, at) !== eachOf(widget, goal.at);
  return isOther && saysOfItem(spec) ? "It says something of each one in its list, so it stays in it" : undefined;
}

/** Puts a part somewhere else, with all it has. */
export function move(widget: Widget, at: string, goal: Goal): Placed | Not {
  const part = partAt(widget, at);
  const why = whyNot(widget, at, goal);
  if (!part || why) return { why: why ?? "It isn't there any more" };
  // Something holds its place until it is where it goes, so that every other place is still what it was.
  const holder = { text: "" } as Spec;
  const both = put(
    change(widget, at, () => holder),
    goal,
    part.spec,
  );
  const next = without(both, placeOf(both, holder) as string);
  return isNot(next) ? next : { widget: next, at: placeOf(next, part.spec) };
}

type Named = { id?: string; optional?: string };
/** Where a part has others in it. */
const HOLDS = ["col", "row", "as", "middle", "columns", "cell"];
/** A copy of it with names of its own: no two parts of an arrangement can have the same. */
export function copy(widget: Widget, at: string): Placed | Not {
  const [part, root] = [partAt(widget, at), partAt(widget, rootOf(at))];
  if (!part || !root) return { why: "It isn't there any more" };
  const [ids, names] = [new Set<string>(), new Set<string>()];
  /** Each part and column in it, and nothing of what they do or are asked. */
  const each = (node: unknown, to: (one: Named) => object): unknown => {
    if (Array.isArray(node)) return node.map((one) => each(one, to));
    if (typeof node !== "object" || node === null) return node;
    const all = Object.entries(kindOf(node) || "cell" in node ? to(node) : node);
    return Object.fromEntries(all.map(([key, one]) => [key, HOLDS.includes(key) ? each(one, to) : one]));
  };
  each(root.spec, (one) => {
    if (one.id) ids.add(one.id);
    if (one.optional) names.add(one.optional);
    return one;
  });
  const freeId = (id: string) => {
    const next = nextId(id, ids);
    ids.add(next);
    return next;
  };
  const freeName = (name: string) => {
    let n = 2;
    while (names.has(`${name.slice(0, 36)} ${n}`)) n++;
    names.add(`${name.slice(0, 36)} ${n}`);
    return `${name.slice(0, 36)} ${n}`;
  };
  const made = each(part.spec, (one) => ({
    ...one,
    ...(one.id && { id: freeId(one.id) }),
    ...(one.optional && { optional: freeName(one.optional) }),
  }));
  return add(widget, { at, side: "after" }, made as Spec);
}

export type Step = "earlier" | "later" | "out" | "into";
/** Where a part goes with one press of a key. */
export function goalOf(widget: Widget, at: string, step: Step): Goal | Not {
  const outer = lineOf(widget, at).at(-2);
  const list = listAt(at);
  if (!outer) return { why: "It is all that is here" };
  const sibling = (by: number) => {
    const next = list && `${list.box}/${list.way}/${list.number + by}`;
    return next !== undefined && partAt(widget, next) ? next : undefined;
  };
  if (step === "into") {
    const to = sibling(-1) ?? sibling(1);
    if (to === undefined) return { why: "There is nothing beside it to put it with" };
    if (isBox(partAt(widget, to)?.spec as Spec)) return { at: to, side: "in" };
    // Of two that lie one way, both lie the other way then.
    return { at: to, side: list?.way === "col" ? "right" : "below" };
  }
  const [side, by] = step === "earlier" ? (["before", -1] as const) : (["after", 1] as const);
  if (!list && !isBox(outer.spec)) return { why: `It is all that stands there in ${nameOf(outer.spec)}` };
  const beside = step === "out" ? undefined : sibling(by);
  if (beside !== undefined) return { at: beside, side };
  const alone = isBox(outer.spec) && insideOf(outer.spec).length === 1 && !listAt(outer.at);
  const lies = kindOf(outer.spec) === "col" && !listAt(outer.at);
  if (alone || (lies && step !== "out")) return { why: `It is the ${step === "earlier" ? "first" : "last"} already` };
  if (lies) return { why: "It lies in nothing else that it could be taken out of" };
  return { at: outer.at, side };
}

/** Where that is, in words. */
export function inWords(widget: Widget, { at, side }: Goal): string {
  const name = nameOf(partAt(widget, at)?.spec ?? {});
  const [list, words] = [listAt(at), { above: "Above", below: "Below", left: "Left of", right: "Right of" }];
  if (side === "in") return `Into ${name}`;
  if (side !== "before" && side !== "after") return `${words[side]} ${name}`;
  const isRow = list?.way === "row";
  return `${side === "before" ? (isRow ? words.left : words.above) : isRow ? words.right : words.below} ${name}`;
}
