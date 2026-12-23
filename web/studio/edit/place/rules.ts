// Where a card lands. Only whole cells, never on another card or on what is pinned, and never smaller than it works. Nothing is drawn here
// and nothing is changed: each function says what would be.
import type { Card } from "../../../formats/types.ts";
import { goesOut, meets } from "../../draw/cards.ts";

export type At = Card["at"];
/** In cells, with what is behind the point: 1.5 is the middle of the second. */
export interface Point {
  x: number;
  y: number;
}

/** A card and its cells. */
export interface Lying {
  id: string;
  at: At;
  /** It stays where it is, as large as it is, whatever else is moved. */
  isLocked?: boolean;
}

/** What there is on a page. */
export interface Ground {
  columns: number;
  rows: number;
  /** The cards that are shown. In a file that was changed by hand they can lie on each other, or stick out of the page. */
  cards: readonly Lying[];
  /** What nobody else can have. */
  pinned: readonly At[];
  /** What is said of those. */
  why?: string;
  /** Whether a card can show something in these cells. Undefined: the one that is new. */
  works: (card: string | undefined, at: At) => boolean;
}

export type Side = "left" | "right" | "above" | "below";

/**
 * What letting go would do. `free`: it takes free room. `replace`: it takes the place of `on`, which goes. `swap`: it and `on` change
 * places. `share`: `on` gives it some of its room. `into`: it becomes a part of `on`, and no card of its own.
 */
export type Lands =
  | { kind: "free"; at: At; others: Lying[] }
  | { kind: "replace" | "swap" | "share"; at: At; on: string; others: Lying[] }
  | { kind: "into"; at: At; on: string; others: Lying[]; does: string }
  | { kind: "no"; at: At; why: string };

/** What is pinned keeps its cells on its pages. */
const PINNED = "Something pinned is there";
/** This near to an edge of a card, as a share of its size, it is about that edge. */
const NEAR = 0.28;

const between = (least: number, one: number, most: number) => Math.max(least, Math.min(most, one));
const isIn = ([x, y, w, h]: At, point: Point) => point.x >= x && point.x < x + w && point.y >= y && point.y < y + h;
const without = (cards: readonly Lying[], id: string | undefined) => cards.filter((card) => card.id !== id);

/** The nearest place that is whole on the page, for what isn't larger than the page. */
const inside = ({ columns, rows }: Ground, [x, y, w, h]: At): At => [
  between(0, x, columns - w),
  between(0, y, rows - h),
  w,
  h,
];

/** The largest free place round a point that isn't larger than the size asked for, and of those the one with the point in its middle. */
function roomAt(ground: Ground, card: string | undefined, point: Point, [width, height]: [number, number]) {
  const { columns, rows, cards, pinned, works } = ground;
  const [column, row] = [Math.floor(point.x), Math.floor(point.y)];
  const taken = [...without(cards, card).map(({ at }) => at), ...pinned];
  /** From where to where each column is free, up and down from the row of the point. */
  const reach = Array.from({ length: columns }, (_, x) => {
    const over = taken.filter(([left, , w]) => x >= left && x < left + w);
    const top = Math.max(0, ...over.filter(([, y]) => y <= row).map(([, y, , h]) => y + h));
    return { top, bottom: Math.min(rows, ...over.filter(([, y]) => y > row).map(([, y]) => y)) };
  });
  const found: { at: At; far: number }[] = [];
  for (let left = column; left >= 0 && left > column - width; left--) {
    let [top, bottom] = [0, rows];
    for (let right = left; right < Math.min(columns, left + width); right++) {
      top = Math.max(top, reach[right]?.top ?? rows);
      bottom = Math.min(bottom, reach[right]?.bottom ?? 0);
      if (top > row) break;
      if (right < column) continue;
      const [w, h] = [right - left + 1, Math.min(height, bottom - top)];
      const y = between(Math.max(top, row - h + 1), Math.round(point.y - h / 2), Math.min(bottom - h, row));
      found.push({ at: [left, y, w, h], far: Math.hypot(left + w / 2 - point.x, y + h / 2 - point.y) });
    }
  }
  found.sort((a, b) => b.at[2] * b.at[3] - a.at[2] * a.at[3] || a.far - b.far);
  return found.find(({ at }) => works(card, at))?.at;
}

/** Where on a card a point is: near one of its edges, or else in the middle. An edge that has no second cell behind it can't be shared. */
function sideAt([x, y, w, h]: At, point: Point): Side | undefined {
  const [u, v] = [(point.x - x) / w, (point.y - y) / h];
  const across: [Side, number][] =
    w > 1
      ? [
          ["left", u],
          ["right", 1 - u],
        ]
      : [];
  const down: [Side, number][] =
    h > 1
      ? [
          ["above", v],
          ["below", 1 - v],
        ]
      : [];
  const [nearest] = [...across, ...down].sort(([, a], [, b]) => a - b);
  return nearest && nearest[1] <= NEAR ? nearest[0] : undefined;
}

const isFlat = (side: Side) => side === "left" || side === "right";

/** So many cells of a place on one side of it, and the rest. */
function split([x, y, w, h]: At, side: Side, count: number): [part: At, rest: At] {
  switch (side) {
    case "left":
      return [
        [x, y, count, h],
        [x + count, y, w - count, h],
      ];
    case "right":
      return [
        [x + w - count, y, count, h],
        [x, y, w - count, h],
      ];
    case "above":
      return [
        [x, y, w, count],
        [x, y + count, w, h - count],
      ];
    default:
      return [
        [x, y + h - count, w, count],
        [x, y, w, h - count],
      ];
  }
}

/** Takes as much as it wants, at most half, and more or less than that only when one of the two wouldn't work. */
function share(ground: Ground, card: string | undefined, on: Lying, side: Side, wanted: number): Lands {
  const all = isFlat(side) ? on.at[2] : on.at[3];
  const half = between(1, wanted, Math.floor(all / 2));
  const counts = Array.from({ length: all - 1 }, (_, i) => i + 1);
  counts.sort((a, b) => Math.abs(a - half) - Math.abs(b - half));
  for (const count of counts) {
    const [at, rest] = split(on.at, side, count);
    if (ground.works(card, at) && ground.works(on.id, rest))
      return { kind: "share", at, on: on.id, others: [{ id: on.id, at: rest }] };
  }
  return { kind: "no", at: on.at, why: "There isn't room enough for both" };
}

interface Dropped {
  /** The card that is moved. Undefined: a new one. */
  card?: string;
  size: [number, number];
  /** Where it is held over the page. It gets just that place when it is free, and else the best one round the point. */
  over?: At;
  /** What it does inside of a card that takes it, in words, or why that one can't now. Undefined: it has no place for such a thing. */
  into?: (card: string) => { does: string } | { why: string } | undefined;
}

/** What letting go at a point would do: over free room, near an edge of a card, or over its middle. */
export function drop(ground: Ground, at: Point, how: Dropped): Lands {
  const lands = landing(ground, at, how);
  if (lands.kind === "no" || lands.kind === "into") return lands;
  // Where a card lies that sticks out, no other one can go.
  const isOut = [{ id: how.card, at: lands.at }, ...lands.others].some((one) =>
    goesOut(ground, one.at, ground.cards.find(({ id }) => id === one.id)?.at),
  );
  return isOut ? { kind: "no", at: lands.at, why: "It would stick out of the page" } : lands;
}

function landing(ground: Ground, at: Point, { card, size, over, into }: Dropped): Lands {
  const { cards, pinned, works, columns, rows, why = PINNED } = ground;
  const point = { x: between(0, at.x, columns - 0.01), y: between(0, at.y, rows - 0.01) };
  const cell: At = [Math.floor(point.x), Math.floor(point.y), 1, 1];
  const others = without(cards, card);
  const under = pinned.find((one) => isIn(one, point));
  if (under) return { kind: "no", at: under, why };

  const on = others.find((one) => isIn(one.at, point));
  if (!on) {
    const held = over && over[2] <= columns && over[3] <= rows ? inside(ground, over) : undefined;
    const isFree = held && ![...others.map((one) => one.at), ...pinned].some((one) => meets(one, held));
    const free = isFree && works(card, held) ? held : roomAt(ground, card, point, size);
    if (free) return { kind: "free", at: free, others: [] };
    return { kind: "no", at: cell, why: "There isn't room enough for it" };
  }
  const side = sideAt(on.at, point);
  const taken = into?.(on.id);
  if (on.isLocked && !taken) return { kind: "no", at: on.at, why: "The one there is locked" };
  const shared = side && !on.isLocked && share(ground, card, on, side, isFlat(side) ? size[0] : size[1]);
  if (shared && (shared.kind === "share" || !taken)) return shared;
  if (taken && "why" in taken) return { kind: "no", at: on.at, why: taken.why };
  if (taken) return { kind: "into", at: on.at, on: on.id, others: [], does: taken.does };
  const own = cards.find(({ id }) => id === card)?.at;
  if (!own) {
    if (works(card, on.at)) return { kind: "replace", at: on.at, on: on.id, others: [] };
    return { kind: "no", at: on.at, why: "It is too small for it" };
  }
  if (works(card, on.at) && works(on.id, own))
    return { kind: "swap", at: on.at, on: on.id, others: [{ id: on.id, at: own }] };
  return { kind: "no", at: on.at, why: "They can't swap: one would be too small" };
}

const STEP: Record<Side, Point> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  above: { x: 0, y: -1 },
  below: { x: 0, y: 1 },
};

export const moved = ([x, y, w, h]: At, to: Side): At => [x + STEP[to].x, y + STEP[to].y, w, h];

/** Where a point comes in that goes to the next cell on a side: over a card at the edge it comes to, and else in the middle of the cell. */
function enter(others: Lying[], cell: Point, to: Side): Point {
  const on = others.find(({ at }) => isIn(at, cell));
  if (!on) return cell;
  const [x, y, w, h] = on.at;
  const middle = { x: x + w / 2, y: y + h / 2 };
  const near = NEAR / 2;
  if (isFlat(to)) return w > 1 ? { ...middle, x: x + w * (to === "right" ? near : 1 - near) } : middle;
  return h > 1 ? { ...middle, y: y + h * (to === "below" ? near : 1 - near) } : middle;
}

/** Where the keys hold a card that can't just go one cell on: over what is in its way. Undefined: nothing is. */
function begin({ cards, pinned }: Ground, { id, at }: Lying, to: Side): Point | undefined {
  const next = moved(at, to);
  const others = without(cards, id);
  const inWay = [...others.map((one) => one.at), ...pinned].find((one) => meets(one, next));
  if (!inWay) return undefined;
  const [x, y, w, h] = inWay;
  return enter(others, { x: x + w / 2, y: y + h / 2 }, to);
}

/**
 * Where the keys take that point next. Over a card there are five places: its middle and the edges that can be shared. Past them, and over
 * free room, it goes by cells. It stays where it is when the page ends.
 */
function next({ cards, columns, rows }: Ground, card: string, point: Point, to: Side): Point {
  const others = without(cards, card);
  const { x: dx, y: dy } = STEP[to];
  const on = others.find(({ at }) => isIn(at, point));
  let cell = { x: Math.floor(point.x + dx) + 0.5, y: Math.floor(point.y + dy) + 0.5 };
  if (on) {
    const [x, y, w, h] = on.at;
    const middle = { x: x + w / 2, y: y + h / 2 };
    const now = sideAt(on.at, point);
    const isBack = now && now !== to && isFlat(now) === isFlat(to);
    if (isBack) return middle;
    const canShare = isFlat(to) ? w > 1 : h > 1;
    if (now !== to && canShare)
      return { x: middle.x + dx * w * (0.5 - NEAR / 2), y: middle.y + dy * h * (0.5 - NEAR / 2) };
    cell = { x: dx ? (dx > 0 ? x + w + 0.5 : x - 0.5) : cell.x, y: dy ? (dy > 0 ? y + h + 0.5 : y - 0.5) : cell.y };
  }
  if (cell.x < 0 || cell.y < 0 || cell.x > columns || cell.y > rows) return point;
  return enter(others, cell, to);
}

/** What the keys hold a card over, and what letting go there would do. */
export interface Held {
  point: Point;
  lands: Lands;
}

const nameOf = ({ x, y }: Point) => `${x} ${y}`;

/**
 * What the keys come to next with a card, past all where it can't be let go. `held`: where it is held already, and else it begins where it
 * lies. Undefined: nothing is in its way, and it can just go one cell on. Or why there is nothing more on that side.
 */
export function seek(ground: Ground, card: Lying, to: Side, held?: Held): Held | string | undefined {
  const size: Dropped["size"] = [card.at[2], card.at[3]];
  let point = held ? next(ground, card.id, held.point, to) : begin(ground, card, to);
  if (!point) return undefined;
  // Cards that lie on each other can send it back and forth.
  const seen = new Set(held && [nameOf(held.point)]);
  let why: string | undefined;
  while (!seen.has(nameOf(point))) {
    seen.add(nameOf(point));
    // Back where it lies.
    if (isIn(card.at, point)) return { point, lands: { kind: "free", at: card.at, others: [] } };
    const lands = drop(ground, point, { card: card.id, size });
    const isNew = ![held?.lands.at, card.at].some((at) => String(at) === String(lands.at));
    if (lands.kind === "no") why ??= lands.why;
    else if (isNew) return { point, lands };
    point = next(ground, card.id, point, to);
  }
  return why ?? "That is as far as it goes";
}

export interface Pulled {
  at: At;
  /** The neighbours that come along. */
  others: Lying[];
  /** Why it goes no further. */
  why?: string;
}

/** From where to where a place goes, across or down. */
const spanOf = (at: At, isAcross: boolean): [number, number] =>
  isAcross ? [at[0], at[0] + at[2]] : [at[1], at[1] + at[3]];
const withSpan = ([x, y, w, h]: At, isAcross: boolean, from: number, to: number): At =>
  isAcross ? [from, y, to - from, h] : [x, from, w, to - from];

/** With an edge so many cells further, or why that can't be. */
function pulledBy(ground: Ground, { id, at: was }: Lying, side: Side, by: number): Pulled | string {
  const { cards, pinned, works } = ground;
  const isAcross = isFlat(side);
  const isEnd = side === "right" || side === "below";
  const [from, to] = spanOf(was, isAcross);
  const [edge, line] = isEnd ? [to, to + by] : [from, from + by];
  const [low, high] = isEnd ? [from, line] : [line, to];
  if (high <= low) return "It can't be smaller";
  // One that sticks out can come back, but nothing goes further out, or out as a whole.
  const most = (isAcross ? ground.columns : ground.rows) - (isEnd ? 0 : 1);
  if ((line < 0 && line < edge) || (line > most && line > edge)) return "The page ends here";
  const at = withSpan(was, isAcross, low, high);
  if (high - low < to - from && !works(id, at)) return "It can't be smaller";
  if (pinned.some((one) => meets(one, at))) return ground.why ?? PINNED;

  const [start, end] = spanOf(was, !isAcross);
  const others: Lying[] = [];
  for (const other of without(cards, id)) {
    const [first, last] = spanOf(other.at, isAcross);
    const [a, b] = spanOf(other.at, !isAcross);
    // One that reaches past it on the side would lie on somebody else when it became larger.
    const touches = (isEnd ? first : last) === edge && a >= start && b <= end;
    if (!touches && !meets(other.at, at)) continue;
    if (other.isLocked) {
      if (meets(other.at, at)) return "The one beside it is locked";
      continue;
    }
    const [begins, ends] = isEnd ? [line, last] : [first, line];
    const next = withSpan(other.at, isAcross, begins, ends);
    if (ends <= begins || (ends - begins < last - first && !works(other.id, next)))
      return "The one beside it can't be smaller";
    if (pinned.some((one) => meets(one, next))) return ground.why ?? PINNED;
    others.push({ id: other.id, at: next });
  }
  return { at, others };
}

/** Pulls an edge of a card by so many cells. The neighbours that touch it come along, and it stops where one of them can't any more. */
export function resize(ground: Ground, card: Lying, side: Side, by: number): Pulled {
  let best: Pulled = { at: card.at, others: [] };
  const step = Math.sign(by);
  for (let count = step; step !== 0 && Math.abs(count) <= Math.abs(by); count += step) {
    const now = pulledBy(ground, card, side, count);
    if (typeof now === "string") return { ...best, why: now };
    best = now;
  }
  return best;
}

/** What letting several go would do. `swap`: what is in their way goes the other way, to where they were or past them. */
export type AllLand =
  | { kind: "free" | "swap"; to: Lying[]; others: Lying[] }
  | { kind: "no"; to: Lying[]; why: string };

const goneBy = ([x, y, w, h]: At, by: Point): At => [x + by.x, y + by.y, w, h];

/** The least and the most that several can go across or down, and still are whole on the page. Where they stick out they can stay. */
function reachOf({ columns, rows }: Ground, cards: readonly Lying[], isAcross: boolean): [number, number] {
  const spans = cards.map(({ at }) => spanOf(at, isAcross));
  const least = Math.min(...spans.map(([from]) => from));
  const most = Math.max(...spans.map(([, to]) => to));
  return [Math.min(0, -least), Math.max(0, (isAcross ? columns : rows) - most)];
}

/** How far something has to go to be on the other side of these, when they go only across or only down. */
function pastOf(own: readonly Lying[], go: Point): Partial<Point> {
  const isAcross = go.x !== 0;
  const spans = own.map(({ at }) => spanOf(at, isAcross));
  const length = Math.max(...spans.map(([, to]) => to)) - Math.min(...spans.map(([from]) => from));
  return isAcross ? { x: -Math.sign(go.x) * length } : { y: -Math.sign(go.y) * length };
}

/** Several cards so many cells further, as they lie to each other. They stop at the edges of the page. */
export function dropAll(ground: Ground, ids: readonly string[], by: Point): AllLand {
  const { cards, pinned } = ground;
  const own = cards.filter(({ id }) => ids.includes(id));
  const others = cards.filter(({ id }) => !ids.includes(id));
  const go = {
    x: between(reachOf(ground, own, true)[0], by.x, reachOf(ground, own, true)[1]),
    y: between(reachOf(ground, own, false)[0], by.y, reachOf(ground, own, false)[1]),
  };
  const to = own.map(({ id, at }) => ({ id, at: goneBy(at, go) }));
  const no = (why: string): AllLand => ({ kind: "no", to, why });
  if (own.some((one) => one.isLocked)) return no("One of them is locked");
  if (pinned.some((one) => to.some(({ at }) => meets(one, at)))) return no("Something pinned is there");
  const inWay = others.filter((one) => to.some(({ at }) => meets(one.at, at)));
  if (inWay.some((one) => one.isLocked)) return no("One that is there is locked");
  const rest = others.filter((one) => !inWay.includes(one));
  /** Where they and what was in their way would lie, when that is right for all. */
  const landsWith = (by: Point): AllLand | undefined => {
    const back = inWay.map(({ id, at }) => ({ id, at: goneBy(at, by) }));
    const all = [...to, ...back, ...rest];
    const isTidy = [...to, ...back].every((one) => {
      const was = cards.find(({ id }) => id === one.id)?.at;
      if (goesOut(ground, one.at, was) || pinned.some((at) => meets(at, one.at))) return false;
      return !all.some((other) => other !== one && meets(other.at, one.at));
    });
    return isTidy ? { kind: back.length > 0 ? "swap" : "free", to, others: back } : undefined;
  };
  // Beside each other they can be of another size: what is in the way goes past all of them then.
  const past = (go.x === 0) !== (go.y === 0) && own.length > 0 && { x: 0, y: 0, ...pastOf(own, go) };
  return (
    landsWith({ x: 0 - go.x, y: 0 - go.y }) ??
    (past ? landsWith(past) : undefined) ??
    no("There isn't room for all of them")
  );
}

/**
 * What the keys come to next with several cards, past all where they can't be let go. `by`: how far they are held already. Or why there is
 * nothing more on that side.
 */
export function seekAll(
  ground: Ground,
  ids: readonly string[],
  to: Side,
  by: Point = { x: 0, y: 0 },
): { by: Point; lands: AllLand } | string {
  const own = ground.cards.filter(({ id }) => ids.includes(id));
  const [least, most] = reachOf(ground, own, isFlat(to));
  let why: string | undefined;
  for (let next = by; ; ) {
    next = { x: next.x + STEP[to].x, y: next.y + STEP[to].y };
    const far = isFlat(to) ? next.x : next.y;
    if (own.length === 0 || far < least || far > most) return why ?? "That is as far as it goes";
    const lands = dropAll(ground, ids, next);
    if (lands.kind !== "no") return { by: next, lands };
    why ??= lands.why;
  }
}

/** Says of any place on a page whether nothing is in it, without looking at each card again. */
function freeIn({ columns, rows, cards, pinned }: Ground): (at: At) => boolean {
  /** How many cells are taken above and left of each corner. */
  const sums = Array.from({ length: rows + 1 }, () => new Array<number>(columns + 1).fill(0));
  const taken = Array.from({ length: rows }, () => new Array<number>(columns).fill(0));
  for (const [x, y, w, h] of [...cards.map(({ at }) => at), ...pinned])
    for (let row = y; row < Math.min(rows, y + h); row++) taken[row]?.fill(1, x, Math.min(columns, x + w));
  const sum = (x: number, y: number) => sums[y]?.[x] ?? 0;
  for (let y = 0; y < rows; y++)
    for (let x = 0; x < columns; x++)
      (sums[y + 1] as number[])[x + 1] = (taken[y]?.[x] ?? 0) + sum(x, y + 1) + sum(x + 1, y) - sum(x, y);
  return ([x, y, w, h]) =>
    x >= 0 &&
    y >= 0 &&
    x + w <= columns &&
    y + h <= rows &&
    sum(x + w, y + h) - sum(x, y + h) - sum(x + w, y) + sum(x, y) === 0;
}

/** All as they lie to each other, as near as they can be to where they lay. */
function comeTogether(ground: Ground, cards: readonly Lying[]): Lying[] | undefined {
  if (cards.some((one, i) => cards.slice(i + 1).some((other) => meets(one.at, other.at)))) return undefined;
  const isFree = freeIn(ground);
  const [left, right] = reachOf(ground, cards, true);
  const [top, bottom] = reachOf(ground, cards, false);
  let best: { by: Point; far: number } | undefined;
  for (let y = top; y <= bottom; y++)
    for (let x = left; x <= right; x++) {
      const far = Math.hypot(x, y);
      if (best && far >= best.far) continue;
      if (cards.every(({ at }) => isFree(goneBy(at, { x, y })))) best = { by: { x, y }, far };
    }
  return best && cards.map(({ id, at }) => ({ id, at: goneBy(at, (best as { by: Point }).by) }));
}

/** One after the other: where it lay, or else in the first place from the top left. Only those that have room. */
function comeSingly(ground: Ground, cards: readonly Lying[]): Lying[] {
  const placed: Lying[] = [];
  for (const { id, at } of cards) {
    const isFree = freeIn({ ...ground, cards: [...ground.cards, ...placed] });
    let found = isFree(at) ? at : undefined;
    for (let y = 0; !found && y + at[3] <= ground.rows; y++)
      for (let x = 0; !found && x + at[2] <= ground.columns; x++) {
        const next: At = [x, y, at[2], at[3]];
        if (isFree(next)) found = next;
      }
    if (found) placed.push({ id, at: found });
  }
  return placed;
}

/** Where cards would lie that come to a page, each as large as it is: all of them, or how many have room. */
export function comeAll(ground: Ground, cards: readonly Lying[]): { to: Lying[] } | { fit: number } {
  if (cards.length === 0) return { to: [] };
  const together = comeTogether(ground, cards);
  if (together) return { to: together };
  const bySize = cards.toSorted((a, b) => b.at[2] * b.at[3] - a.at[2] * a.at[3]);
  const [best] = [cards, bySize].map((all) => comeSingly(ground, all)).sort((a, b) => b.length - a.length);
  if (!best || best.length < cards.length) return { fit: best?.length ?? 0 };
  return { to: cards.map(({ id }) => best.find((one) => one.id === id) as Lying) };
}
