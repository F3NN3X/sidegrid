// The page as the rules see it (rules.ts): what lies where, what works there, and how px become cells.
import type { Box } from "../../../engine/grid/place.ts";
import type { Card, Widget } from "../../../formats/types.ts";
import type { DeskApi } from "../desk/api.ts";
import type { Editing } from "../editing.ts";
import type { At, Ground, Lying, Point } from "./rules.ts";

type Size = Pick<Box, "width" | "height">;

/** What a widget is made for that doesn't say it. */
const USUAL: Size = { width: 320, height: 200 };

/** So much of a cell less than usual changes nothing. */
const LITTLE = 0.25;

/** The least a widget can do with, in px. Undefined: it doesn't say. */
export const leastOf = ({ drawn, around }: Editing, widget: string): Size | undefined =>
  ((drawn.own.widgets[widget] as Widget | undefined) ?? around.widgets.get(widget)?.doc)?.size?.min;

/** Whether a widget can show something in these cells. */
export function hasLeast(edit: Editing, { boxOf }: Pick<DeskApi, "boxOf">, widget: string, at: At): boolean {
  const least = leastOf(edit, widget);
  if (!least) return true;
  const { width, height } = boxOf(at);
  return width >= least.width && height >= least.height;
}

export const lyingOf = ({ id, at, locked }: Card): Lying => ({ id, at, ...(locked && { isLocked: true }) });

/** `widget`: the one that is new, if there is one. A card that is too small already can stay so, and become larger. */
export function groundOf(edit: Editing, desk: DeskApi, widget?: string): Ground {
  const { screen, page } = edit;
  const { columns, rows } = screen.grid;
  const all = new Map(page.cards.filter((card) => !card.off).map((card) => [card.id, card]));
  const works: Ground["works"] = (id, at) => {
    const card: Card | undefined = id === undefined ? undefined : all.get(id);
    if (card && at[2] >= card.at[2] && at[3] >= card.at[3]) return true;
    const name = card?.widget ?? widget;
    return name === undefined || hasLeast(edit, desk, name, at);
  };
  return { columns, rows, cards: [...all.values()].map(lyingOf), pinned: desk.pinned, works };
}

/** Where the first cell begins, and how far it is from one to the next. */
function cells({ screen }: Editing, { boxOf }: DeskApi): Box {
  const { columns, rows } = screen.grid;
  const [first, last] = [boxOf([0, 0, 1, 1]), boxOf([columns - 1, rows - 1, 1, 1])];
  return {
    left: first.left,
    top: first.top,
    width: columns > 1 ? (last.left - first.left) / (columns - 1) : first.width,
    height: rows > 1 ? (last.top - first.top) / (rows - 1) : first.height,
  };
}

/** How many cells so many px of the display are. */
export function cellsIn(edit: Editing, desk: DeskApi, { x, y }: Point): Point {
  const { width, height } = cells(edit, desk);
  return { x: x / width, y: y / height };
}

/** The cells that a place on the display is in. */
export function cellAt(edit: Editing, desk: DeskApi, { x, y }: Point): Point {
  const { left, top } = cells(edit, desk);
  return cellsIn(edit, desk, { x: x - left, y: y - top });
}

/** As large as a widget usually is, in the cells of this page, and never less than it can do with. */
export function usualSize(edit: Editing, desk: DeskApi, widget: string): [number, number] {
  const { columns, rows } = edit.screen.grid;
  const own = edit.around.widgets.get(widget)?.doc?.size;
  const { width, height } = own?.usual ?? own?.min ?? USUAL;
  const { width: across, height: down } = cells(edit, desk);
  // Rather larger than smaller: a gauge in a flat card is a number again.
  let [w, h] = [width / across, height / down].map((count) => Math.max(1, Math.ceil(count - LITTLE))) as [
    number,
    number,
  ];
  const { min } = own ?? {};
  while (min && w < columns && desk.boxOf([0, 0, w, 1]).width < min.width) w++;
  while (min && h < rows && desk.boxOf([0, 0, 1, h]).height < min.height) h++;
  return [Math.min(w, columns), Math.min(h, rows)];
}

/** Whether a place on the canvas is on the display. */
export const isOnScreen = ({ screen }: Editing, { x, y }: Point) =>
  x >= 0 && y >= 0 && x < screen.size.width && y < screen.size.height;
