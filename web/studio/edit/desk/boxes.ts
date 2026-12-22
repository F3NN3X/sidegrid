import { type Box, place } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";
import type { Editing } from "../editing.ts";
import type { DeskApi } from "./api.ts";
import { pinnedOn } from "./cards.ts";

/** Where everything on the page lies: the same function that draws it says so. */
export function boxesOn({
  screen,
  page,
  drawn,
}: Pick<Editing, "screen" | "page"> & { drawn: { own: Pick<Editing["drawn"]["own"], "widgets"> } }): Pick<
  DeskApi,
  "boxes" | "boxOf" | "pinned"
> {
  const { widgets } = drawn.own;
  const placed = (cards: Card[]) => place(screen, { ...page, cards }, screen.size, { widgets });
  const own = placed(page.cards).filter(({ isPinned }) => !isPinned);
  return {
    boxes: new Map(own.map(({ card, box }) => [card.id, box])),
    boxOf: (cells) => placed([{ id: "", widget: "", at: cells }])[0]?.box as Box,
    pinned: pinnedOn(screen, page),
  };
}
