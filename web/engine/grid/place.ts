// Where everything on a page lies, in px: the pinned items on the edges, and the cells of the grid in what they leave. Pure.
import type { Card, Island, Page, Pinned, Screen, Widget } from "../../formats/types";
import { own } from "../own";
import { isDown, type Spot, spotsOf } from "./rail";
import { flush, hasArtwork, type Shape, shapeOf } from "./shaped";
import { isBare } from "./together";
import { without } from "./without";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Item {
  card: Card | Pinned;
  box: Box;
  /** Lies over the page. */
  floats: boolean;
  /** Stays while the pages change. */
  isPinned: boolean;
  /** Stands on a rail, whose surface it has. */
  isOnRail?: "down" | "across";
  /** How its widget has its card shaped. */
  shape?: Shape;
  /** The theme lays nothing over it: there is a cover in it that has to stay as it is. */
  isClear?: true;
  /** Of a rail: what is on it, and where. Its widgets are items of their own, after it. */
  spots?: Spot[];
}

type Edge = NonNullable<Pinned["edge"]>;
/** What is there beside the page itself. */
export interface Around {
  /** The display's own settings. */
  display?: Record<string, unknown>;
  widgets?: Record<string, unknown>;
  /** The edge from which somebody swiped in what hides there. */
  open?: Edge;
  /** Whether the theme draws the corners of such a surface itself. */
  cutsCorners?: (surface: Pinned["surface"]) => boolean;
  /** The page's own cards that aren't shown now, by their ids. */
  away?: ReadonlySet<string>;
}

/** What a grid has between its cells and round them when it doesn't say. */
const GAP = 8;

export type Size = Pick<Box, "width" | "height">;

/** The part of the display the screen takes: all of it, or with `keep` as much as its own shape allows, in the middle. */
export function area(screen: Screen, { width, height }: Size): Box {
  const scale = Math.min(width / screen.size.width, height / screen.size.height);
  if (screen.fit !== "keep") return { left: 0, top: 0, width, height };
  const [w, h] = [screen.size.width * scale, screen.size.height * scale];
  return { left: (width - w) / 2, top: (height - h) / 2, width: w, height: h };
}

/**
 * The place of an item on an edge of `free`, and what is left of that when it takes room. Its space to the edge is also between its ends
 * and the edges beside it.
 */
function onEdge(item: Pinned, free: Box, scale: number): [place: Box, left: Box] {
  const size = (item.size ?? 0) * scale;
  const inset = (item.inset ?? 0) * scale;
  const { left, top, width, height } = free;
  const all = size + inset;
  const down = { top: top + inset, height: height - inset * 2, width: size };
  const across = { left: left + inset, width: width - inset * 2, height: size };
  switch (item.edge) {
    case "left":
      return [
        { ...down, left: left + inset },
        { ...free, left: left + all, width: width - all },
      ];
    case "right":
      return [
        { ...down, left: left + width - all },
        { ...free, width: width - all },
      ];
    case "top":
      return [
        { ...across, top: top + inset },
        { ...free, top: top + all, height: height - all },
      ];
    default:
      return [
        { ...across, top: top + height - all },
        { ...free, height: height - all },
      ];
  }
}

/** The screen's own px are those of the display it was made for: how large one is on this one. */
export const scaleOn = ({ size }: Screen, all: Size) => Math.min(all.width / size.width, all.height / size.height);

/** The island a page has on this display, if any. */
export const islandOn = (screen: Screen, page: Page, display: Around["display"]): Island | undefined =>
  screen.island?.off || page.island === false || display?.island === false ? undefined : screen.island;

/** How high an island is that lies across, and how wide one is that stands on a side, in px of the screen. */
const [HIGH, WIDE] = [
  { S: 28, M: 36, L: 46 },
  { S: 68, M: 84, L: 104 },
];
const OFFSET = 8;
/** How large one is that is open, and what is free inside at its edges. */
const OPEN = { S: [320, 80], M: [400, 100], L: [500, 126] };
export const OPEN_PAD = 12;
/** Open it takes at most this much of the height, and leaves this much free on both sides, in px. Otherwise it is a size smaller. */
const [MOST, SIDES] = [0.4, 16];
/** How high its letters are against how high it is, and a line against its letters: as in island.css. */
const [LETTERS, LINE] = [0.47, 1.25];

/** How large the island is: all but the last two in px of the screen. */
export interface IslandSize {
  edge: NonNullable<Island["edge"]>;
  thick: number;
  /** How far from its edge. */
  offset: number;
  open: Size;
  /** The most lines of an alert there is room for. */
  lines: number;
  /** How wide the page is, in px of the display. */
  wide: number;
  /** How large a px of the screen is here. */
  px: number;
}

/** `all` is what the screen takes of the display, and `px` how large a px of the screen is there. */
export function islandSize(
  { size = "M", scale = 1, edge = "top", shape, inset = OFFSET }: Island,
  all: Size,
  px: number,
): IslandSize {
  const [wide, high] = [all.width / px, all.height / px];
  const fits = (one: keyof typeof OPEN) =>
    OPEN[one][1] * scale <= high * MOST && OPEN[one][0] * scale + SIDES * 2 <= wide;
  const sizes = (["L", "M", "S"] as const).slice(["L", "M", "S"].indexOf(size));
  const own = sizes.find(fits) ?? "S";
  const [width, height] = OPEN[own].map((one) => one * scale);
  const lines = Math.floor((high * MOST - OPEN_PAD * 2) / (HIGH[own] * scale * LETTERS * LINE));
  return {
    edge,
    thick: (edge === "left" || edge === "right" ? WIDE : HIGH)[own] * scale,
    offset: shape === "notch" ? 0 : inset,
    open: { width, height },
    lines: Math.max(lines, 2),
    wide: all.width,
    px,
  };
}

/** What is left of `free` beside the island. */
function besideIsland({ edge, thick, offset, px }: IslandSize, free: Box): Box {
  return onEdge({ id: "island", edge, size: thick + offset }, free, px)[1];
}

/** Whole px, from edge to edge: two cards with the same gap between them have it exactly. */
function whole({ left, top, width, height }: Box): Box {
  const [x, y] = [Math.round(left), Math.round(top)];
  return { left: x, top: y, width: Math.round(left + width) - x, height: Math.round(top + height) - y };
}

/** What is pinned that this page has on this display, also what waits to be swiped in. */
const pinnedOn = (screen: Screen, page: Page, display: Around["display"]): Pinned[] =>
  page.pinned === false || display?.pinned === false
    ? []
    : (screen.pinned ?? []).filter(
        (p) => !p.off && (p.pages === undefined || p.pages.includes(page.id)) && !isBare(p, screen.pages, page),
      );

/** The edges from which something can be swiped in on this page. */
export const drawersOn = (screen: Screen, page: Page, display: Around["display"]): Edge[] =>
  pinnedOn(screen, page, display).flatMap(({ drawer, edge }) => (drawer && edge ? [edge] : []));

/** Everything a page shows on a display of this size, the page's own cards first. */
export function place(
  screen: Screen,
  page: Page,
  size: Size,
  { display, widgets = {}, open, cutsCorners, away }: Around = {},
): Item[] {
  let all = area(screen, size);
  const px = scaleOn(screen, all);
  const shown = pinnedOn(screen, page, display).filter((p) => !p.drawer || p.edge === open);
  const island = islandOn(screen, page, display);
  const room = island?.reserve ? islandSize(island, all, px) : undefined;
  // What shares its edge begins after it. Otherwise its room is between what is on the other edges.
  const isShared = shown.some(({ edge }) => edge === room?.edge);
  if (room && isShared) all = besideIsland(room, all);
  let free = all;
  const shaped = (card: Card | Pinned, box: Box, room: Box, space: number): Pick<Item, "box" | "shape" | "isClear"> => {
    const widget = own(widgets as Record<string, Widget>, card.widget ?? "");
    const word = shapeOf(card, widget);
    if (word === undefined) return { box: whole(box), ...(hasArtwork(widget) && { isClear: true }) };
    if (word === "capsule") return { box: whole(box), shape: { isCapsule: true } };
    const { box: wider, square } = flush(box, room, whole(area(screen, size)), space);
    return { box: whole(wider), shape: { square } };
  };
  const put = (card: Pinned, box: Box, room: Box, space: number): Item[] => {
    const item = { card, ...shaped(card, box, room, space), floats: card.mode === "float", isPinned: true };
    if (!card.rail) return [item];
    const least = (name: string) => own(widgets as Record<string, Widget>, name)?.size?.min?.height;
    const { edge, style } = card;
    const isCut = style?.corners !== undefined && cutsCorners?.(card.surface);
    const spots = spotsOf(card.rail, screen.pages, { edge, style, isCut, shown: page, box: item.box, px, least });
    const isOnRail = isDown(card, item.box) ? "down" : "across";
    const small = spots.flatMap(({ item: one, box }): Item[] => {
      // It stands on the rail, which has a surface already.
      if (!("widget" in one)) return [];
      const isClear = hasArtwork(own(widgets as Record<string, Widget>, one.widget)) || undefined;
      return [{ ...item, card: { ...one, surface: "none" }, box: whole(box), isOnRail, isClear }];
    });
    return [{ ...item, spots }, ...small];
  };
  // What floats on an edge lies beside what takes room there, and beside what floats there before it.
  const over = new Map<Edge, Box>();
  const beside = (edge: Edge) => {
    const taking = shown.filter((one) => one.edge === edge && one.mode !== "float");
    const size = taking.reduce((sum, one) => sum + (one.size ?? 0) + (one.inset ?? 0), 0);
    return onEdge({ id: edge, edge, size }, all, px)[1];
  };
  const edges = shown.flatMap((card) => {
    const { edge } = card;
    if (!edge) return [];
    const floats = card.mode === "float";
    const room = floats ? (over.get(edge) ?? beside(edge)) : free;
    const [box, left] = onEdge(card, room, px);
    if (floats) over.set(edge, left);
    else free = left;
    return put(card, box, room, (card.inset ?? 0) * px);
  });
  if (room && !isShared) free = besideIsland(room, free);
  const cells = grid(screen, free, area(screen, size), px);
  const space = (screen.grid.pad ?? GAP) * px;
  const placed = shown.flatMap((card) => (card.at ? put(card, cells(card.at), free, space) : []));
  const cards = without(
    page.cards.filter((card) => !card.off),
    away,
  ).map((card) => ({ card, ...shaped(card, cells(card.at), free, space), floats: false, isPinned: false }));
  return [...cards, ...placed, ...edges];
}

/** How far it is on each side to what is next there. */
export type Free = Record<"left" | "top" | "right" | "bottom", number>;

/** Of each box, how far it is from it to the next one, or to the edge of the page. */
export const freeRound = (boxes: Box[], { width, height }: Size): Free[] =>
  boxes.map((one) => {
    const [right, bottom] = [one.left + one.width, one.top + one.height];
    const free = { left: one.left, top: one.top, right: width - right, bottom: height - bottom };
    for (const other of boxes) {
      const [x, y] = [other.left + other.width, other.top + other.height];
      if (other === one) continue;
      if (other.top < bottom && y > one.top) {
        if (x <= one.left) free.left = Math.min(free.left, one.left - x);
        if (other.left >= right) free.right = Math.min(free.right, other.left - right);
      }
      if (other.left < right && x > one.left) {
        if (y <= one.top) free.top = Math.min(free.top, one.top - y);
        if (other.top >= bottom) free.bottom = Math.min(free.bottom, other.top - bottom);
      }
    }
    return free;
  });

/** How far it is from each edge of the page to the first box. */
export const freeInside = (boxes: Box[], { width, height }: Size): Free => ({
  left: Math.min(width, ...boxes.map(({ left }) => left)),
  top: Math.min(height, ...boxes.map(({ top }) => top)),
  right: Math.min(width, ...boxes.map((one) => width - one.left - one.width)),
  bottom: Math.min(height, ...boxes.map((one) => height - one.top - one.height)),
});

/**
 * Gives the box of a place on the grid. With no space round the cards they go to the edges of the screen, `all`, and keep their usual one
 * to what takes room beside them, such as a rail.
 */
function grid(screen: Screen, free: Box, all: Box, scale: number): (at: Card["at"]) => Box {
  const { columns, rows } = screen.grid;
  const gap = (screen.grid.gap ?? GAP) * scale;
  const pad = (screen.grid.pad ?? GAP) * scale;
  const side = (room: number) => (pad === 0 && room > 0 ? gap : pad);
  const [left, top] = [side(free.left - all.left), side(free.top - all.top)];
  const right = side(all.left + all.width - free.left - free.width);
  const bottom = side(all.top + all.height - free.top - free.height);
  const cell = (length: number, count: number) => Math.max((length - gap * (count - 1)) / count, 0);
  const [width, height] = [cell(free.width - left - right, columns), cell(free.height - top - bottom, rows)];
  return ([column, row, across, down]) =>
    whole({
      left: free.left + left + column * (width + gap),
      top: free.top + top + row * (height + gap),
      width: across * (width + gap) - gap,
      height: down * (height + gap) - gap,
    });
}
