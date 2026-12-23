// Where everything on a page lies, in px: the pinned items on the edges, and the cells of the grid in what they leave. Pure.
import type { Card, Island, Page, Pinned, Screen, Widget } from "../../formats/types";
import { own } from "../own";
import { type Spot, spotsOf } from "./rail";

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
  isOnRail?: boolean;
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
/** How thick the island is, and how far from its edge. */
export function islandSize({ size = "M", scale = 1, edge = "top", shape, offset = OFFSET }: Island) {
  const thick = (edge === "left" || edge === "right" ? WIDE : HIGH)[size] * scale;
  return { edge, thick, offset: shape === "notch" ? 0 : offset };
}

/** What is left of `free` beside the island. */
function besideIsland(island: Island, free: Box, px: number): Box {
  const { edge, thick, offset } = islandSize(island);
  return onEdge({ id: "island", edge, size: thick + offset }, free, px)[1];
}

/** Whole px, from edge to edge: two cards with the same gap between them have it exactly. */
function whole({ left, top, width, height }: Box): Box {
  const [x, y] = [Math.round(left), Math.round(top)];
  return { left: x, top: y, width: Math.round(left + width) - x, height: Math.round(top + height) - y };
}

/** Everything a page shows on a display of this size, the page's own cards first. */
export function place(screen: Screen, page: Page, size: Size, { display, widgets = {}, open }: Around = {}): Item[] {
  let all = area(screen, size);
  const px = scaleOn(screen, all);
  const pinned = page.pinned === false || display?.pinned === false ? [] : (screen.pinned ?? []);
  const shown = pinned.filter(
    (p) => !p.off && (!p.swipe || p.edge === open) && (p.pages === undefined || p.pages.includes(page.id)),
  );
  const island = islandOn(screen, page, display);
  const room = island?.reserve ? island : undefined;
  // What shares its edge begins after it. Otherwise its room is between what is on the other edges.
  const isShared = shown.some(({ edge }) => edge === (room?.edge ?? "top"));
  if (room && isShared) all = besideIsland(room, all, px);
  let free = all;
  const put = (card: Pinned, box: Box): Item[] => {
    const item = { card, box: whole(box), floats: card.mode === "float", isPinned: true };
    if (!card.rail) return [item];
    const least = (name: string) => own(widgets as Record<string, Widget>, name)?.size?.min?.height;
    const spots = spotsOf(card.rail, screen.pages, { edge: card.edge, box: item.box, px, least });
    const small = spots.flatMap(({ item: one, box }): Item[] => {
      // It stands on the rail, which has a surface already.
      if (!("widget" in one)) return [];
      return [{ ...item, card: { ...one, surface: "none" }, box: whole(box), isOnRail: true }];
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
    const [box, left] = onEdge(card, floats ? (over.get(edge) ?? beside(edge)) : free, px);
    if (floats) over.set(edge, left);
    else free = left;
    return put(card, box);
  });
  if (room && !isShared) free = besideIsland(room, free, px);
  const cells = grid(screen, free, px);
  const placed = shown.flatMap((card) => (card.at ? put(card, cells(card.at)) : []));
  const cards = page.cards
    .filter((card) => !card.off)
    .map((card) => ({ card, box: cells(card.at), floats: false, isPinned: false }));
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

/** Gives the box of a place on the grid. */
function grid(screen: Screen, free: Box, scale: number): (at: Card["at"]) => Box {
  const { columns, rows } = screen.grid;
  const gap = (screen.grid.gap ?? GAP) * scale;
  const pad = (screen.grid.pad ?? GAP) * scale;
  const cell = (length: number, count: number) => Math.max((length - pad * 2 - gap * (count - 1)) / count, 0);
  const [width, height] = [cell(free.width, columns), cell(free.height, rows)];
  return ([column, row, across, down]) =>
    whole({
      left: free.left + pad + column * (width + gap),
      top: free.top + pad + row * (height + gap),
      width: across * (width + gap) - gap,
      height: down * (height + gap) - gap,
    });
}
