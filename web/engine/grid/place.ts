// Where everything on a page lies, in px: the pinned items on the edges, and the cells of the grid in what they leave. Pure.
import type { Card, Page, Pinned, Screen } from "../../formats/types";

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
}

/** What a grid has between its cells and round them when it doesn't say. */
const GAP = 8;

export type Size = Pick<Box, "width" | "height">;

/** The part of the display the screen takes: all of it, or with `keep` as much as its own shape allows, in the middle. */
function area(screen: Screen, { width, height }: Size): Box {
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

/** Whole px, from edge to edge: two cards with the same gap between them have it exactly. */
function whole({ left, top, width, height }: Box): Box {
  const [x, y] = [Math.round(left), Math.round(top)];
  return { left: x, top: y, width: Math.round(left + width) - x, height: Math.round(top + height) - y };
}

/** Everything a page shows on a display of this size, the page's own cards first. */
export function place(screen: Screen, page: Page, display: Size): Item[] {
  const all = area(screen, display);
  // The screen's own px are those of the display it was made for.
  const scale = Math.min(all.width / screen.size.width, all.height / screen.size.height);
  const pinned = page.pinned === false ? [] : (screen.pinned ?? []);
  const shown = pinned.filter((p) => !p.off && !p.swipe && (p.pages === undefined || p.pages.includes(page.id)));
  let free = all;
  const edges = shown.flatMap((card) => {
    if (!card.edge) return [];
    const floats = card.mode === "float";
    const [box, left] = onEdge(card, floats ? all : free, scale);
    if (!floats) free = left;
    return [{ card, box: whole(box), floats }];
  });
  const cells = grid(screen, free, scale);
  const placed = shown.flatMap((card) =>
    card.at ? [{ card, box: cells(card.at), floats: card.mode === "float" }] : [],
  );
  const cards = page.cards.filter((card) => !card.off).map((card) => ({ card, box: cells(card.at), floats: false }));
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
