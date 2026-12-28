// What differs between two states of a document, part by part: a field, or one thing of a list. A thing is known by its id and never by
// its number, so a part still finds its place when somebody else changed the list around it. One without an id is known by its number as
// long as the list has the others where they were.

/** Something without an id in a list, by its number, and what else is in that list. */
type Place = { place: number; beside: unknown[] };
/** The way to a place in a document: the name of a field, the thing with this id in a list, or the one with this number. */
type Way = (string | { id: string } | Place)[];

/** One place that was changed. What is left out wasn't there. */
export interface Part {
  at: Way;
  before?: unknown;
  after?: unknown;
  /** For a thing that came or went: the ids of the list it was in, so it finds its place again. For a field: the names beside it. */
  among?: string[];
  /** It is the order of the list there, as ids, and not what is in it. */
  isOrder?: true;
}

type Thing = { id: string };
type Fields = Record<string, unknown>;

const isObject = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Whether each one in it has an id of its own. */
function isList(value: unknown): value is Thing[] {
  if (!Array.isArray(value)) return false;
  const ids = value.map((one) => (isObject(one) ? one.id : undefined));
  return ids.every((id) => typeof id === "string") && new Set(ids).size === ids.length;
}

const isPlace = (step: Way[number]): step is Place => typeof step === "object" && "place" in step;

/**
 * The only one that is another in two lists of the same length, when it is something with fields. With several it can be that they
 * changed places, and then half of that would be nonsense: the list is one value.
 */
function changedIn(before: unknown, after: unknown): number | undefined {
  if (!Array.isArray(before) || !Array.isArray(after) || before.length !== after.length) return undefined;
  const [at, ...more] = [...before.keys()].filter((i) => !same(before[i], after[i]));
  return at !== undefined && more.length === 0 && isObject(before[at]) && isObject(after[at]) ? at : undefined;
}

/** What is there now. Undefined: the list has more or fewer by now, or they changed places, so it can't be told which one it is. */
function placed(list: unknown, { place, beside }: Place): Fields | undefined {
  if (!Array.isArray(list) || list.length !== beside.length + 1) return undefined;
  const others = list.toSpliced(place, 1);
  const isMoved = beside.some((one, i) => !same(one, others[i]) && list.some((now) => same(now, one)));
  const found = list[place];
  return !isMoved && isObject(found) ? found : undefined;
}

const idsOf = (list: Thing[]) => list.map((one) => one.id);
const isEmpty = (value: unknown) =>
  Array.isArray(value) ? value.length === 0 : isObject(value) && Object.values(value).every((v) => v === undefined);

/** Whether both say the same. A field that is undefined isn't there. */
export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((one, i) => same(one, b[i]));
  if (!isObject(a) || !isObject(b)) return false;
  return Object.keys({ ...a, ...b }).every((name) => same(a[name], b[name]));
}

/** What makes `after` of `before`. */
export function diff(before: unknown, after: unknown, at: Way = []): Part[] {
  if (same(before, after)) return [];
  const areBoth = (is: (value: unknown) => boolean) => [before, after].every((v) => v === undefined || is(v));
  let parts: Part[];
  if (areBoth(isObject)) {
    const [old, now] = [(before ?? {}) as Fields, (after ?? {}) as Fields];
    parts = Object.keys({ ...old, ...now }).flatMap((name) => {
      const inside = diff(old[name], now[name], [...at, name]);
      if ((old[name] === undefined) === (now[name] === undefined)) return inside;
      const among = Object.keys(old[name] === undefined ? now : old);
      return inside.map((part) => (part.at.length === at.length + 1 ? { ...part, among } : part));
    });
  } else if (areBoth(isList)) {
    parts = things((before ?? []) as Thing[], (after ?? []) as Thing[], at);
  } else {
    const place = changedIn(before, after);
    if (place === undefined) return [{ at, before, after }];
    const [old, now] = [before, after] as [unknown[], unknown[]];
    return diff(old[place], now[place], [...at, { place, beside: old.toSpliced(place, 1) }]);
  }
  // One that comes or goes is a part of its own, apart from what is in it: somebody else can have made it too.
  const empty = Array.isArray(before ?? after) ? [] : {};
  if (before === undefined) return [{ at, after: empty }, ...parts];
  if (after === undefined) return [...parts, { at, before: empty }];
  return parts;
}

function things(old: Thing[], now: Thing[], at: Way): Part[] {
  const [before, after] = [idsOf(old), idsOf(now)];
  const parts: Part[] = [];
  for (const one of old) {
    const place = [...at, { id: one.id }];
    const other = now.find(({ id }) => id === one.id);
    if (other) parts.push(...diff(one, other, place));
    else parts.push({ at: place, before: one, among: before });
  }
  for (const one of now)
    if (!before.includes(one.id)) parts.push({ at: [...at, { id: one.id }], after: one, among: after });
  const isMoved = !same(shared(before, after), shared(after, before));
  return isMoved ? [...parts, { at, before, after, isOrder: true }] : parts;
}

/** Those of the first that are in the second too. */
const shared = (ids: string[], others: string[]) => ids.filter((id) => others.includes(id));

/** The parts that take these back. */
export const back = (parts: Part[]): Part[] =>
  parts.toReversed().map(({ before, after, ...part }) => ({ ...part, before: after, after: before }));

const GONE = Symbol("its container was removed");
const MOVED = Symbol("the original list item couldn't be identified");

/** What is at this place now. */
function look(doc: unknown, at: Way): unknown {
  let here = doc;
  for (const [i, step] of at.entries()) {
    if (typeof step === "string") {
      if (here !== undefined && !isObject(here)) return GONE;
      here = here?.[step];
    } else if (isPlace(step)) {
      if (!Array.isArray(here)) return GONE;
      here = placed(here, step);
      if (!here) return MOVED;
    } else {
      if (here !== undefined && !isList(here)) return GONE;
      here = here?.find(({ id }) => id === step.id);
      if (!here && i < at.length - 1) return GONE;
    }
  }
  return here;
}

/** How a part stands to a document: to be done, done already, changed by somebody else, or its place is gone or can't be told any more. */
function stand(doc: unknown, { at, before, after, isOrder }: Part): "do" | "done" | "other" | "gone" | "moved" {
  const now = look(doc, at);
  if (now === MOVED) return "moved";
  if (now === GONE) return after === undefined ? "done" : "gone";
  if (isOrder) {
    if (now === undefined) return "done";
    if (!isList(now)) return "gone";
    const isIn = (order: unknown) => same(shared(idsOf(now), order as string[]), shared(order as string[], idsOf(now)));
    return isIn(after) ? "done" : isIn(before) ? "do" : "other";
  }
  if (before === undefined && isEmpty(after) && typeof now === "object") return "done";
  if (after === undefined && isEmpty(before)) return isEmpty(now) ? "do" : "done";
  return same(now, after) ? "done" : same(now, before) ? "do" : "other";
}

/** Whether all of these are in the document. */
export const holds = (doc: unknown, parts: Part[]) => parts.every((part) => stand(doc, part) === "done");

const idsIn = (value: unknown): string[] => {
  if (isList(value)) return value.flatMap((one) => [one.id, ...idsIn(one)]);
  return isObject(value) ? Object.values(value).flatMap(idsIn) : [];
};

/** Whether a thing comes or goes with this part. */
const isThing = ({ at }: Part) => typeof at.at(-1) === "object";

/**
 * The things that come and go, those together that have something in common: a card that goes from one page to another, also when one
 * of the pages comes or goes itself.
 */
function moves(parts: Part[]): Part[][] {
  let all: { ids: string[]; parts: Part[] }[] = [];
  for (const part of parts.filter(isThing)) {
    const ids = [(part.at.at(-1) as Thing).id, ...idsIn(part.before), ...idsIn(part.after)];
    const its = all.filter((move) => move.ids.some((id) => ids.includes(id)));
    const move = { ids: [...its.flatMap((one) => one.ids), ...ids], parts: [...its.flatMap((one) => one.parts), part] };
    all = [...all.filter((one) => !its.includes(one)), move];
  }
  return all.map((move) => move.parts);
}

/** The cards of a page, and the thing itself where it is a card or is pinned: those have their ids in common over the whole screen. */
function cardsOf(list: unknown, thing: unknown): string[] {
  if (!isObject(thing)) return [];
  if (list === "pages") return isList(thing.cards) ? idsOf(thing.cards) : [];
  return list === "cards" || list === "pinned" ? [thing.id as string] : [];
}

/** Whether a card would come that the screen has already, somewhere else. */
function isTwice(move: Part[], doc: unknown): boolean {
  const cards = (which: "before" | "after") => move.flatMap((part) => cardsOf(part.at.at(-2), part[which]));
  const { pages, pinned } = (isObject(doc) ? doc : {}) as Fields;
  const there = [pages, pinned].flatMap((list, i) =>
    isList(list) ? list.flatMap((one) => cardsOf(i === 0 ? "pages" : "pinned", one)) : [],
  );
  const going = cards("before");
  return cards("after").some((id) => there.includes(id) && !going.includes(id));
}

export interface Put<T> {
  doc: T;
  /** Some parts were left, because somebody else changed them since. */
  hasOthers: boolean;
  /** Some parts were left, because their place is gone. */
  hasGone: boolean;
}

/**
 * The document with these parts in it. `careful` leaves what somebody else changed since, and otherwise a field is set all the same.
 * What comes, goes or moves does so whole and only where all is as it was: so a card is never lost, and never there twice. `isWhole`: that
 * goes for all of it, as something without an id went from one place to another.
 */
export function put<T>(parts: Part[], doc: T, careful: boolean, isWhole = false): Put<T> {
  const done = { doc, hasOthers: false, hasGone: false };
  if (isWhole) {
    const stands = parts.map((part) => stand(doc, part));
    if (stands.some((is) => is !== "do" && is !== "done"))
      return { doc, hasOthers: !stands.includes("gone"), hasGone: stands.includes("gone") };
  }
  const left = new Set<Part>();
  for (const move of moves(parts)) {
    const stands = move.map((part) => stand(doc, part));
    if (stands.every((is) => is === "done")) continue;
    if (stands.every((is) => is === "do") && !isTwice(move, doc)) continue;
    if (stands.includes("gone")) done.hasGone = true;
    else done.hasOthers = true;
    for (const part of move) left.add(part);
  }
  for (const part of parts) {
    if (left.has(part)) continue;
    const is = stand(done.doc, part);
    if (is === "gone") done.hasGone = true;
    else if (is === "moved" || (is === "other" && careful)) done.hasOthers = true;
    else if (is !== "done") done.doc = write(done.doc, part.at, part) as T;
  }
  return done;
}

/** A copy with the part in its place. What the place is in is made when it isn't there. */
function write(here: unknown, [step, ...rest]: Way, part: Part): unknown {
  if (step === undefined) return part.isOrder ? ordered(here as Thing[], part.after as string[]) : part.after;
  if (typeof step === "string") {
    const { ...copy } = here as Fields | undefined;
    const value = write(copy[step], rest, part);
    if (value === undefined) delete copy[step];
    if (value === undefined || Object.hasOwn(copy, step) || rest.length > 0 || !part.among) {
      if (value !== undefined) copy[step] = value;
      return copy;
    }
    const names = Object.keys(copy);
    const fields = names.toSpliced(placeIn(names, step, part.among), 0, step);
    return Object.fromEntries(fields.map((name) => [name, name === step ? value : copy[name]]));
  }
  if (isPlace(step)) return (here as unknown[]).with(step.place, write((here as unknown[])[step.place], rest, part));
  const list = (here ?? []) as Thing[];
  const at = list.findIndex(({ id }) => id === step.id);
  const value = write(list[at], rest, part) as Thing | undefined;
  if (value === undefined) return list.filter((_, i) => i !== at);
  return at < 0 ? inserted(list, value, part.among ?? []) : list.with(at, value);
}

/** Behind the one it was behind, or before the one it was before. */
function placeIn(ids: string[], one: string, among: string[]): number {
  const own = among.indexOf(one);
  const last = among.slice(0, own).findLast((id) => ids.includes(id));
  const next = among.slice(own + 1).find((id) => ids.includes(id));
  return last !== undefined ? ids.indexOf(last) + 1 : next !== undefined ? ids.indexOf(next) : ids.length;
}

const inserted = (list: Thing[], one: Thing, among: string[]): Thing[] =>
  list.toSpliced(placeIn(idsOf(list), one.id, among), 0, one);

/** In this order. What isn't named in it stays where it is. */
function ordered(list: Thing[], order: string[]): Thing[] {
  const known = list.filter(({ id }) => order.includes(id));
  known.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  return list.map((one) => (order.includes(one.id) ? (known.shift() ?? one) : one));
}
