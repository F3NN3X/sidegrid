// What is pinned, as Edit sees it: which edge or cells it has, where it is shown, and what is in its way. Pure.
import { type Box, islandOn, place, type Size } from "../../../engine/grid/place.ts";
import type { Spot } from "../../../engine/grid/rail.ts";
import { isBare, pageOver } from "../../../engine/grid/together.ts";
import { takes } from "../../../engine/theme/look.ts";
import type { Whole } from "../../../engine/theme/whole.ts";
import type { Card, Page, Pinned, Screen, Widget } from "../../../formats/types.ts";
import { clash, meets } from "../../draw/cards.ts";
import { put } from "../../files/fields.ts";

export type Edge = NonNullable<Pinned["edge"]>;
type At = Card["at"];
export const EDGES: readonly { value: Edge; title: string }[] = [
  { value: "left", title: "Left" },
  { value: "right", title: "Right" },
  { value: "top", title: "Top" },
  { value: "bottom", title: "Bottom" },
];

/** No cells, so nothing is ever under it. */
const NOWHERE: At = [0, 0, 0, 0];
const cards = new WeakMap<Pinned, Card>();

/** The same for the same item. It is only for reading: a change is made to the item itself, which it finds by its id. */
function asCard(item: Pinned): Card {
  const found = cards.get(item);
  if (found) return found;
  const card = { ...item, widget: item.widget ?? "", at: item.at ?? NOWHERE } as unknown as Card;
  cards.set(item, card);
  return card;
}

const of = (card: Card) => card as unknown as Pinned;
export const edgeOf = (card: Card): Edge | undefined => of(card).edge;
export const isRail = (card: Card): boolean => of(card).rail !== undefined;
export const floats = ({ mode }: Pinned): boolean => mode === "float";

/** Whether it is a rail with a key for every page, or for those that belong together. */
export const hasPages = ({ rail }: Pinned, which: "all" | "together") =>
  rail?.some((item) => "pages" in item && (item.which ?? "all") === which) === true;

/** The page rail: what has all pages in it, whether it is shown or not. */
export const railOf = ({ pinned = [] }: Screen): Pinned | undefined => pinned.find((item) => hasPages(item, "all"));

/** The other rails, whatever is on them. */
export const otherRailsOf = (screen: Screen): Pinned[] => {
  const first = railOf(screen);
  return (screen.pinned ?? []).filter((item) => item.rail && item !== first);
};

/** The rail that has the key of this page. One that is under another page has it beside those it belongs with. */
export const railWith = (screen: Screen, page: Page): Pinned | undefined =>
  pageOver(page, screen.pages) ? screen.pinned?.find((item) => hasPages(item, "together")) : railOf(screen);

/** The page rail, or without one the first there is. */
export const firstRailOf = (screen: Screen): Pinned | undefined =>
  railOf(screen) ?? screen.pinned?.find(({ rail }) => rail);

/** What a rail of that screen is called that has no name. */
export function railTitle(item: Pinned, screen: Screen): string {
  if (hasPages(item, "all")) return "Page rail";
  const first = firstRailOf(screen);
  return !first || first.id === item.id ? "Rail" : "Second rail";
}

/** Everything pinned as cards, in the order it is drawn in: in place, on the edges, and over the page. */
export function layerCards({ pinned = [] }: Screen): Card[] {
  const height = (item: Pinned) => (item.at ? 0 : 1) + (floats(item) ? 2 : 0);
  return pinned.toSorted((a, b) => height(a) - height(b)).map(asCard);
}

/** Whether it is there on that page, when that shows the layer at all. */
export const isOn = ({ off, pages }: Pinned, page: string): boolean => !off && (pages?.includes(page) ?? true);
export const isCardOn = (card: Card, page: string): boolean => isOn(of(card), page);

/**
 * The screen as the canvas shows it while its layer is changed, also on a page that hides that. What waits to be swiped in lies over others,
 * so it is there only while it is one of the `chosen`. `whole`: that item is there on every page, whatever is said of it.
 */
export function seen(screen: Screen, chosen: readonly string[], whole?: string): Screen {
  const pages = screen.pages.map((page) => (page.pinned === undefined ? page : put(page, "pinned", undefined)));
  const pinned = screen.pinned?.map((item): Pinned => {
    if (item.id === whole) return { ...item, drawer: undefined, off: undefined, pages: undefined };
    return item.drawer && chosen.includes(item.id) ? put(item, "drawer", undefined) : item;
  });
  return { ...screen, pages: pages as Screen["pages"], ...(pinned && { pinned }) };
}

type Widgets = Readonly<Record<string, unknown>>;

/** Where everything pinned lies on a page of a screen from `seen`, by its id. */
export function layerBoxes(screen: Screen, page: string, widgets: Widgets): Map<string, Box> {
  const on = screen.pages.find(({ id }) => id === page) ?? screen.pages[0];
  const all = place(screen, on, screen.size, { widgets: widgets as Record<string, Widget> });
  return new Map(
    all.flatMap(({ card, box, isPinned, isOnRail }) => (isPinned && !isOnRail ? [[card.id, box] as const] : [])),
  );
}

/** What is on each rail of a page, by the id of the rail. `whole`: the theme it wears, once that is known. */
export function layerSpots(
  screen: Screen,
  page: string,
  widgets: Widgets,
  whole?: Whole,
): Map<string, readonly Spot[]> {
  const on = screen.pages.find(({ id }) => id === page) ?? screen.pages[0];
  const cutsCorners = (surface: Pinned["surface"]) => whole !== undefined && !takes(whole, surface).corners;
  const all = place(screen, on, screen.size, { widgets: widgets as Record<string, Widget>, cutsCorners });
  return new Map(all.flatMap(({ card, spots }) => (spots ? [[card.id, spots] as const] : [])));
}

/** Where a card of a page lies, or something pinned, also where that isn't seen now. */
export function boxOf(screen: Screen, page: Page, widgets: Widgets, id: string): Box | undefined {
  if (screen.pinned?.some((one) => one.id === id)) return layerBoxes(seen(screen, [], id), page.id, widgets).get(id);
  const all = place(screen, page, screen.size, { widgets: widgets as Record<string, Widget> });
  return all.find(({ card }) => card.id === id)?.box;
}

/** The items on an edge of a page as they lie there, the outermost first, or only those that float or don't. */
export const onEdge = ({ pinned = [] }: Screen, page: string, edge: Edge, isOver: boolean): Pinned[] =>
  pinned.filter((item) => item.edge === edge && floats(item) === isOver && isOn(item, page));

/** What is in the way of an item in place. */
export type InWay = { item: Pinned } | { card: Card; page: Page };

/** What it lies on: another one in place, which can't be, or a card of a page that it takes the room from. */
export function inWayOf({ pinned = [], pages }: Screen, item: Pinned): InWay[] {
  const { at } = item;
  if (!at || item.off) return [];
  const others = pinned.filter((one) => one.id !== item.id && clash(one, item));
  const under = floats(item)
    ? []
    : pages
        .filter((page) => page.pinned !== false && isOn(item, page.id))
        .flatMap((page) =>
          page.cards.filter((card) => !card.off && meets(card.at, at)).map((card) => ({ card, page })),
        );
  return [...others.map((item) => ({ item })), ...under];
}

/** Whether it lies on something that it didn't lie on before. `then`: the screen as it was, when that is another one too. */
export function isWorse(screen: Screen, was: Pinned | undefined, now: Pinned, then = screen): boolean {
  const nameOf = (one: InWay) => ("item" in one ? one.item.id : `${one.page.id} ${one.card.id}`);
  const before = new Set(was && inWayOf(then, was).map(nameOf));
  return inWayOf(screen, now).some((one) => !before.has(nameOf(one)));
}

/** The cells that an item can't have on this page, and that nobody sees there: they are taken on another one of its pages. */
export function takenFor({ pinned = [], pages }: Screen, page: string, items: readonly Pinned[]): At[] {
  const hidden = pinned.filter(
    (one) =>
      !isOn(one, page) && items.some((item) => item !== one && clash(one, { ...item, at: one.at, off: undefined })),
  );
  const under = pages.filter(
    (one) => one.pinned !== false && items.some((item) => item.at && !floats(item) && isOn(item, one.id)),
  );
  // A card that is under it already doesn't hold it there.
  const cells = under.flatMap(({ cards }) => cards.filter(({ off }) => !off).map(({ at }) => at));
  const isUnder = (at: At) => items.some((item) => item.at && meets(item.at, at));
  return [...hidden.flatMap(({ at }) => (at ? [at] : [])), ...cells.filter((at) => !isUnder(at))];
}

/** Where it has room among what is pinned: these cells, or else the first ones that are free, and not over a card if there are such. */
export function settled(screen: Screen, item: Pinned): Pinned | undefined {
  const { at } = item;
  if (!at || item.off) return item;
  const { columns, rows } = screen.grid;
  const [w, h] = [Math.min(at[2], columns), Math.min(at[3], rows)];
  const own: At = [Math.min(at[0], columns - w), Math.min(at[1], rows - h), w, h];
  const free = (one: Pinned) => inWayOf(screen, one).length === 0;
  const over = (cells: At): Pinned => ({ ...item, at: cells, mode: "float" });
  if (free({ ...item, at: own })) return { ...item, at: own };
  if (free(over(own))) return over(own);
  let first: Pinned | undefined;
  for (let y = 0; y + h <= rows; y++)
    for (let x = 0; x + w <= columns; x++) {
      const next = { ...item, at: [x, y, w, h] as At };
      if (free(next)) return next;
      if (!first && free(over(next.at))) first = over(next.at);
    }
  return first;
}

/** What comes back with an undo, and would lie on something that was pinned there meanwhile, lies where there is room. */
export function comesBack(screen: Screen, before: Screen): Screen {
  const seen = new Set(before.pinned?.flatMap(({ id, off }) => (off ? [] : [id])));
  const come = screen.pinned?.filter(({ id }) => !seen.has(id)) ?? [];
  let now = screen;
  for (const item of come) {
    const own = settled(now, item) ?? item;
    now = { ...now, pinned: now.pinned?.map((one) => (one === item ? own : one)) };
  }
  return now;
}

/** The least and the most an item can be across its edge, in px of the screen. It never takes more than half of it. */
export function limitsOf({ size }: Screen, edge: Edge): [least: number, most: number] {
  return [16, Math.min(800, Math.floor((isDown(edge) ? size.width : size.height) / 2))];
}
/** Whether what is on that edge stands, and has its size from side to side. */
export const isDown = (edge: Edge) => edge === "left" || edge === "right";

/** How wide a rail is that nobody has said it of, as the first screen has it. */
const RAIL = 80;
/** So much more than its least a widget gets, where it can be read from further away. */
const MORE = 1.15;

/** How large something is across an edge it comes to: as it was, when that is enough for it there. */
export function acrossOf(screen: Screen, edge: Edge, least: Size | undefined, now?: number): number {
  const [low, high] = limitsOf(screen, edge);
  const needs = least && (isDown(edge) ? least.width : least.height);
  const size = Math.max(now ?? (needs === undefined ? RAIL : Math.round(needs * MORE)), needs ?? 0);
  return Math.max(low, Math.min(high, size));
}

/** The pages on which the island lies on the edge of this item, and keeps no room for itself. */
export function underIsland(screen: Screen, item: Pinned): Page[] {
  const { edge } = item;
  if (!edge) return [];
  return screen.pages.filter((page) => {
    const island = page.pinned === false ? undefined : islandOn(screen, page, undefined);
    const isThere = isOn(item, page.id) && !isBare(item, screen.pages, page);
    return island && !island.reserve && (island.edge ?? "top") === edge && isThere;
  });
}
