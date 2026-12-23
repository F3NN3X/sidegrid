// The page as the rules see it (rules.ts): what lies where, what works there, and how px become cells.
import type { Card, Pinned } from "../../../formats/types.ts";
import { cells, hasLeast } from "../../draw/room.ts";
import type { DeskApi } from "../desk/api.ts";
import { type Editing, shownOn } from "../editing.ts";
import { takenFor } from "../pinned/items.ts";
import type { Ground, Lying, Point } from "./rules.ts";

export const lyingOf = ({ id, at, locked }: Card): Lying => ({ id, at, ...(locked && { isLocked: true }) });

/** What an item can't have, though nobody sees it here. */
const ELSEWHERE = "Something on one of its pages is there";

/** What nobody else can have: of a page what is pinned there, and of what is pinned what lies on the other pages of those that are chosen. */
function takenOn({ screen, page, isLayer, picked }: Editing, desk: DeskApi, widget?: string) {
  if (!isLayer) return { pinned: desk.pinned };
  const all = screen.pinned ?? [];
  // One that is new is there on every page, and lies over the cards where it has to.
  const items: Pinned[] = widget
    ? [{ id: "", mode: "float" }]
    : all.filter(({ id }) => picked.some((one) => one.id === id));
  return { pinned: takenFor(screen, page.id, items), why: ELSEWHERE };
}

/** `widget`: the one that is new, if there is one. A card that is too small already can stay so, and become larger. */
export function groundOf(edit: Editing, desk: DeskApi, widget?: string): Ground {
  const { screen } = edit;
  const { columns, rows } = screen.grid;
  // What is on an edge has no cells.
  const all = new Map(
    shownOn(edit, edit.cards)
      .filter(({ at }) => at[2] > 0)
      .map((card) => [card.id, card]),
  );
  const works: Ground["works"] = (id, at) => {
    const card: Card | undefined = id === undefined ? undefined : all.get(id);
    if (card && at[2] >= card.at[2] && at[3] >= card.at[3]) return true;
    const name = card?.widget ?? widget;
    return name === undefined || hasLeast(edit, desk, name, at);
  };
  return { columns, rows, cards: [...all.values()].map(lyingOf), ...takenOn(edit, desk, widget), works };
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
