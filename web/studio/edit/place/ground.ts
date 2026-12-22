// The page as the rules see it (rules.ts): what lies where, what works there, and how px become cells.
import type { Card } from "../../../formats/types.ts";
import { cells, hasLeast } from "../../draw/room.ts";
import type { DeskApi } from "../desk/api.ts";
import type { Editing } from "../editing.ts";
import type { Ground, Lying, Point } from "./rules.ts";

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

/** Whether a place on the canvas is on the display. */
export const isOnScreen = ({ screen }: Editing, { x, y }: Point) =>
  x >= 0 && y >= 0 && x < screen.size.width && y < screen.size.height;
