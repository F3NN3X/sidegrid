// "Arrange for this size": the same screen for a display of another shape. Every card is on it, none on another, and none smaller than it
// works, on as many pages as that takes. Nothing here is saved or drawn, and the screen it is made from stays as it is.

import type { Size } from "../../../engine/grid/place.ts";
import { pagesUnder } from "../../../engine/grid/together.ts";
import type { Card, Page, Pinned, Screen, Widget } from "../../../formats/types.ts";
import { boxesOn } from "../boxes.ts";
import { clash, goesOut, meets, overlapsOf } from "../cards.ts";
import { idsOf, LONGEST_TITLE, MOST_PAGES, newId } from "../ids.ts";
import { cells, USUAL } from "../room.ts";
import { smallOn } from "./small.ts";
import { divide, freePlaces, Room, type Wish } from "./split.ts";

type At = Card["at"];
type Widgets = Readonly<Record<string, unknown>>;

export interface Arranged {
  screen: Screen;
  /** The pages that couldn't have all their cards, by their titles, and on how many those are now. */
  split: { title: string; pages: number }[];
  /** The cards that this size is too small for, whatever is done. */
  small: Card[];
}

const between = (least: number, one: number, most: number) => Math.max(least, Math.min(most, one));

/** So near to its old shape it can stay as it lies, when each card still works. */
const SAME = 1.12;
/** The columns there can be, and how wide and how high a cell is at least, in px. */
const COLUMNS = [12, 8, 6, 4, 3, 2, 1];
const [WIDE, LEAST_HIGH, MOST_HIGH] = [48, 40, 90];
/** With more, there is far more to try, and nothing to see of it. */
const MOST_ROWS = 48;
/** A screen as wide as this has twice as many columns. */
const VERY_WIDE = 2600;

/** Cells that are small enough to give each card about what it asks for, and large enough to go on with by hand. */
function gridFor({ size, grid }: Screen, { width, height }: Size): Screen["grid"] {
  const short = Math.min(width, height);
  const by = Math.min(1, short / Math.min(size.width, size.height));
  const all = width >= VERY_WIDE ? [24, ...COLUMNS] : COLUMNS;
  const columns = all.find((count) => width / count >= WIDE) ?? 1;
  const high = between(LEAST_HIGH, short / 12, MOST_HIGH);
  const rows = between(1, height / high < 6 ? Math.round(height / high) : 6 * Math.round(height / high / 6), MOST_ROWS);
  const less = (px: number | undefined) => (px === undefined || by === 1 ? px : Math.round(px * by));
  const [gap, pad] = [less(grid.gap), less(grid.pad)];
  return { columns, rows, ...(gap !== undefined && { gap }), ...(pad !== undefined && { pad }) };
}

/** As people read them: what can be cut apart in rows goes from the top, then what can be cut in columns from the left. */
export function inOrder<T extends Pick<Card, "at">>(cards: readonly T[]): T[] {
  if (cards.length < 2) return [...cards];
  for (const [from, long] of [
    [1, 3],
    [0, 2],
  ] as const) {
    const sorted = cards.toSorted((a, b) => a.at[from] - b.at[from]);
    const groups: T[][] = [];
    let end = Number.NEGATIVE_INFINITY;
    for (const card of sorted) {
      if (card.at[from] >= end) groups.push([]);
      groups.at(-1)?.push(card);
      end = Math.max(end, card.at[from] + card.at[long]);
    }
    if (groups.length > 1) return groups.flatMap((group) => inOrder(group));
  }
  return cards.toSorted((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]);
}

type Grows = "long" | "wide" | "little";
/** What a widget does with more room: a long list shows more of its rows, a graph more of its time, and the rest is only larger. */
export function growsOf(widget: Widget | undefined): Grows {
  const all = JSON.stringify([widget?.view, widget?.layouts]);
  if (/"(trend|chart|spectrum)":/.test(all)) return "wide";
  return /"(table|list|timeline)":/.test(all) ? "long" : "little";
}

/** So many times as large as it usually is, and no larger as long as somebody else can use the room. */
const MOST: Record<Grows, number> = { long: 3, wide: 1.8, little: 1.4 };
/** How much larger than asked for costs, against smaller. */
const OVER: Record<Grows, number> = { long: 0.35, wide: 0.8, little: 1.3 };
const [UNDER, SHAPE, HIGH] = [1.6, 2.5, 6];
/** So many times its usual height a list has rows for. */
const ROWS = 2.6;

interface Asks {
  least: [number, number];
  /** In px². */
  area: number;
  most: number;
  /** The shapes it is good in, as width by height. */
  shapes: [number, number];
  /** Higher than this it is mostly empty, in px. */
  highest: number;
  grows: Grows;
}

/** The cells of a page: how many px so many of them have. */
interface Cells {
  columns: number;
  rows: number;
  /** From one to the next. */
  wide: number;
  high: number;
  gap: number;
}

function cellsOn(screen: Screen, page: Page, widgets: Widgets): Cells {
  const boxes = boxesOn({ screen, page, drawn: { own: { widgets } } });
  const { width, height } = cells({ screen }, boxes);
  const { columns, rows, gap = 8 } = screen.grid;
  return { columns, rows, wide: width, high: height, gap };
}

/** The fewest cells with so many px. One less for what is lost when each edge goes to a whole px. */
const fewest = (px: number, each: number, gap: number, most: number) =>
  each > 0 ? between(1, Math.ceil((px + 1 + gap) / each - 1e-6), most) : most;

function asksOf(card: Card, box: Size, widget: Widget | undefined, on: Cells): Asks {
  const { min = { width: 0, height: 0 }, usual = widget?.size?.min ?? USUAL } = widget?.size ?? {};
  const grows = growsOf(widget);
  const [own, common] = [Math.max(box.width, 1) / Math.max(box.height, 1), usual.width / usual.height];
  const area = Math.sqrt(Math.max(box.width * box.height, 1) * usual.width * usual.height) * (card.scale ?? 1);
  return {
    least: [fewest(min.width, on.wide, on.gap, on.columns), fewest(min.height, on.high, on.gap, on.rows)],
    area,
    most: area * MOST[grows],
    // A list can be as high as it likes, and a graph as wide.
    shapes: [
      Math.min(own, common, grows === "long" ? 0.6 : 99) / 1.2,
      Math.max(Math.min(own, common * 2), common, grows === "wide" ? 2.6 : 0) * 1.2,
    ],
    highest: grows === "long" ? Math.max(usual.height * ROWS, box.height) : Number.POSITIVE_INFINITY,
    grows,
  };
}

/** How much each gets of a page, when those that can't use more leave the rest to the others. */
function shared(asks: readonly Asks[], room: number): number[] {
  const has = (by: number) => asks.map(({ area, most }) => Math.min(area * by, most));
  const sum = (all: number[]) => all.reduce((one, other) => one + other, 0);
  if (sum(asks.map(({ most }) => most)) <= room) return asks.map(({ most }) => most);
  let [low, high] = [0, Math.max(...asks.map(({ area, most }) => most / area))];
  for (let i = 0; i < 30; i++) {
    const by = (low + high) / 2;
    if (sum(has(by)) < room) low = by;
    else high = by;
  }
  return has(high);
}

/** So many ways to cut a page are tried, and those of all pages: about 80 ms for the first. */
const [MOST_TRIED, ALL_TRIED] = [1e6, 3e6];
/** A page with less on it than this, as a share of it, was meant to have room left. */
const LOOSE = 0.7;

/** Where these lie on a page of their own, from one to another. `room` says that they have room there. */
function layOut(
  all: readonly Asks[],
  [from, to]: [number, number],
  on: Cells,
  taken: readonly At[],
  isLoose: boolean,
  room: Room,
  most: number,
): At[] {
  const asks = all.slice(from, to);
  const free = Math.max(1, on.columns * on.rows - taken.reduce((sum, [, , w, h]) => sum + w * h, 0));
  const areas = shared(asks, free * on.wide * on.high);
  const wishes = asks.map(({ least, shapes, highest, grows }, i): Wish => {
    const area = areas[i] ?? 1;
    const [low, high] = [Math.log(shapes[0]), Math.log(shapes[1])];
    const cost: Wish["cost"] = (across, down) => {
      const [width, height] = [Math.max(1, across * on.wide - on.gap), Math.max(1, down * on.high - on.gap)];
      const [size, shape] = [Math.log((width * height) / area), Math.log(width / height)];
      const off = Math.max(0, low - shape, shape - high);
      const empty = Math.max(0, Math.log(height / highest));
      return size ** 2 * (size > 0 ? OVER[grows] : UNDER) + off ** 2 * SHAPE + empty ** 2 * HIGH;
    };
    return { least, cost };
  });
  // Room that nobody has is worse than a card that is a little too large.
  const each = ((isLoose ? 1.5 : 8) * asks.length) / free;
  const needs: Room["rows"] = (first, end, across) => room.rows(from + first, from + end, across);
  return divide(wishes, on, taken, (count) => count * each, needs, most);
}

/**
 * What lies on the grid whatever page is shown. It is about as large as it was, and at the same edges. `isApart`: none has cells of another
 * one, also when no page has both.
 */
function placePinned(screen: Screen, from: Screen, widgets: Widgets, isApart = false): Screen | undefined {
  if (!screen.pinned?.some(({ at }) => at)) return screen;
  const [was, on] = [from, screen].map((one) => cellsOn(one, { ...one.pages[0], pinned: true }, widgets)) as [
    Cells,
    Cells,
  ];
  const placed: Pinned[] = [];
  let hasRoom = true;
  const pinned = screen.pinned.map((item) => {
    if (!item.at) return item;
    const min = (item.widget ? (widgets[item.widget] as Widget | undefined) : undefined)?.size?.min;
    const [w, h] = [
      between(
        fewest(min?.width ?? 0, on.wide, on.gap, on.columns),
        Math.round((item.at[2] * was.wide) / on.wide),
        Math.max(1, Math.ceil(on.columns / 2)),
      ),
      between(
        fewest(min?.height ?? 0, on.high, on.gap, on.rows),
        Math.round((item.at[3] * was.high) / on.high),
        Math.max(1, Math.ceil(on.rows / 2)),
      ),
    ];
    const at = moved(item.at, was, on, [w, h]);
    if (item.off) return { ...item, at };
    // What floats lies over cards, and never on something else that is pinned.
    const whole: At = [0, 0, on.columns, on.rows];
    const near = placed.filter((one) => isApart || clash({ ...one, at: whole }, { ...item, at: whole }));
    const taken = near.flatMap((one) => (one.at ? [one.at] : []));
    const room = taken.some((one) => meets(one, at)) ? firstFree(on, taken, [w, h]) : at;
    hasRoom &&= room !== undefined;
    const own = { ...item, at: room ?? at };
    placed.push(own);
    return own;
  });
  if (hasRoom) return { ...screen, pinned };
  // Two on different pages can have taken more room between them than side by side, and then a third has none.
  return isApart ? undefined : placePinned(screen, from, widgets, true);
}

/** As far from the edges as it was, as a share of the room there is beside it. */
function moved([x, y, w, h]: At, was: Cells, on: Cells, [across, down]: [number, number]): At {
  const to = (at: number, long: number, before: number, now: number) =>
    Math.round((before > long ? between(0, at / (before - long), 1) : 0) * now);
  return [to(x, w, was.columns, on.columns - across), to(y, h, was.rows, on.rows - down), across, down];
}

function firstFree({ columns, rows }: Cells, taken: readonly At[], [w, h]: [number, number]): At | undefined {
  for (let y = 0; y + h <= rows; y++)
    for (let x = 0; x + w <= columns; x++) if (!taken.some((one) => meets(one, [x, y, w, h]))) return [x, y, w, h];
  return undefined;
}

/** Splits the cards of a page, in their order, among as few pages as have room for them, each with about as much on it. */
function onPages(asks: readonly Asks[], room: Room): [from: number, to: number][] | undefined {
  /** How many pages it takes from each card on. */
  const counts = new Map([[asks.length, 0]]);
  for (let from = asks.length - 1; from >= 0; from--) {
    const to = room.last(from);
    if (to === from) return undefined;
    counts.set(from, 1 + (counts.get(to) ?? 0));
  }
  const pages: [number, number][] = [];
  for (let [from, left] = [0, counts.get(0) ?? 0]; from < asks.length; left--) {
    const areas = asks.slice(from).map(({ area }) => area);
    const share = areas.reduce((sum, area) => sum + area, 0) / Math.max(1, left);
    let to = room.last(from);
    // Back to where it has its share, as long as the others don't take another page for that.
    const sumTo = (end: number) => areas.slice(0, end - from).reduce((sum, area) => sum + area, 0);
    const isNearer = () => Math.abs(sumTo(to - 1) - share) < Math.abs(sumTo(to) - share);
    while (left > 1 && to - 1 > from && isNearer() && (counts.get(to - 1) ?? 0) < left) to--;
    pages.push([from, to]);
    from = to;
  }
  return pages;
}

/** Cards that aren't shown take no room, and stay about where they were. */
function hidden(card: Card, was: Cells, on: Cells): Card {
  const size = (of: number, before: number, now: number) => between(1, Math.round((of * now) / before), now);
  const own: [number, number] = [size(card.at[2], was.columns, on.columns), size(card.at[3], was.rows, on.rows)];
  return { ...card, at: moved(card.at, was, on, own) };
}

/**
 * The same screen in another size with every card in the cells it has. `small`: the cards that have too little room there, and had enough
 * before. One that is a little too small already is so because somebody wants it that way.
 */
export function keep(from: Screen, size: Size, widgets: Widgets): Arranged {
  const { width, height } = size;
  const screen: Screen = { ...from, size: { width, height } };
  const small = screen.pages.flatMap((page) => {
    const had = new Set(smallOn(from, page, from.size, widgets).map(({ id }) => id));
    return smallOn(screen, page, screen.size, widgets).filter(({ id }) => !had.has(id));
  });
  return { screen, split: [], small };
}

/** The same screen in another size, or why there can't be one. `widgets`: those that are known, by name. */
export function arrange(from: Screen, size: Size, widgets: Widgets): Arranged | { why: string } {
  const { width, height } = size;
  const asIs: Screen = { ...from, size: { width, height } };
  const shape = width / height / (from.size.width / from.size.height);
  const isTidy =
    overlapsOf(from).length === 0 && from.pages.every(({ cards }) => cards.every(({ at }) => !goesOut(from.grid, at)));
  const smallIn = (screen: Screen) => screen.pages.flatMap((page) => smallOn(screen, page, size, widgets));
  if (isTidy && Math.max(shape, 1 / shape) <= SAME && smallIn(asIs).length === 0)
    return { screen: asIs, split: [], small: [] };

  const placed = placePinned({ ...asIs, grid: gridFor(from, size) }, from, widgets);
  if (!placed) return { why: "Pinned items won't fit side by side. Choose a larger size." };
  let screen = placed;
  const taken = idsOf(from, "pages");
  const split: Arranged["split"] = [];
  const most = Math.min(MOST_TRIED, ALL_TRIED / from.pages.length);
  const pages: Page[] = [];
  for (const page of from.pages) {
    const [was, on] = [cellsOn(from, page, widgets), cellsOn(screen, page, widgets)];
    const boxes = boxesOn({ screen: from, page, drawn: { own: { widgets } } });
    const off = page.cards.filter((card) => card.off).map((card) => hidden(card, was, on));
    const cards = inOrder(page.cards.filter((card) => !card.off));
    if (cards.length === 0) {
      pages.push({ ...page, cards: off });
      continue;
    }
    const { pinned } = boxesOn({ screen, page, drawn: { own: { widgets } } });
    const free = freePlaces(on, pinned);
    const [largest] = free;
    if (!largest) return { why: `Pinned items fill ${page.title}. Reduce them or increase the screen size.` };
    const asks = cards.map((card) => {
      const one = asksOf(card, boxes.boxOf(card.at), widgets[card.widget] as Widget | undefined, on);
      // Where it can't be as large as it has to be, it gets all there is, and that is said.
      const [w, h] = one.least;
      return free.some((at) => w <= at[2] && h <= at[3])
        ? one
        : { ...one, least: [largest[2], largest[3]] as Asks["least"] };
    });
    const full = cards.reduce((sum, { at }) => sum + at[2] * at[3], 0) / (was.columns * was.rows);
    const room = new Room(
      asks.map(({ least }) => least),
      on,
      pinned,
    );
    const found = onPages(asks, room)?.map((part) => layOut(asks, part, on, pinned, full < LOOSE, room, most));
    if (!found) return { why: `${page.title} has no room for its widgets in this size.` };
    if (found.length > 1) split.push({ title: page.title, pages: found.length });
    let at = 0;
    const more: string[] = [];
    for (const [i, places] of found.entries()) {
      const own = places.map((place, j): Card => ({ ...(cards[at + j] as Card), at: place }));
      at += places.length;
      if (i === 0) pages.push({ ...page, cards: [...own, ...off] });
      else {
        const id = newId(page.id, taken);
        taken.add(id);
        more.push(id);
        const count = ` ${i + 1}`;
        // Those under this page stay behind all that it is now, and the new one belongs with them.
        const under = pagesUnder(page, from.pages).length > 0 ? page.id : page.under;
        // One that the rail leaves out is opened by a rule or a key, and nothing would open what is on it now. The same icon
        // would tell none from the others: without one, the letters of its title do.
        const { rail: _, badge: __, icon: ___, ...like } = page;
        const title = page.title.slice(0, LONGEST_TITLE - count.length) + count;
        pages.push({ ...like, ...(under !== undefined && { under }), id, title, cards: own });
      }
    }
    // What is pinned to that page alone is on the new ones too.
    if (more.length > 0 && screen.pinned)
      screen = {
        ...screen,
        pinned: screen.pinned.map((item) =>
          item.pages?.includes(page.id) ? { ...item, pages: [...item.pages, ...more] } : item,
        ),
      };
  }
  if (pages.length > MOST_PAGES) return { why: `It would take more than ${MOST_PAGES} pages in this size.` };
  screen = { ...screen, pages: pages as Screen["pages"] };
  return { screen, split, small: smallIn(screen) };
}
