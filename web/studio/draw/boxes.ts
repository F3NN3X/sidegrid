import { type Box, place } from "../../engine/grid/place.ts";
import type { Card, Page, Screen, Widget } from "../../formats/types.ts";
import { pinnedOn } from "./cards.ts";

/** Where things lie on a page. All of it is in px of the display. */
export interface Boxes {
  /** Where each card of the page lies, by its id. */
  boxes: ReadonlyMap<string, Box>;
  /** Where a card would lie in these cells. */
  boxOf: (at: Card["at"]) => Box;
  /** The cells of the page that pinned items take: no card can lie there. */
  pinned: Card["at"][];
}

interface Asked {
  screen: Screen;
  page: Page;
  /** Its widgets by name. */
  drawn: { own: { widgets: Readonly<Record<string, unknown>> } };
}

/** Where everything on the page lies: the same function that draws it says so. */
export function boxesOn({ screen, page, drawn }: Asked): Boxes {
  const widgets = drawn.own.widgets as Record<string, Widget>;
  const placed = (cards: Card[]) => place(screen, { ...page, cards }, screen.size, { widgets });
  const own = placed(page.cards).filter(({ isPinned }) => !isPinned);
  return {
    boxes: new Map(own.map(({ card, box }) => [card.id, box])),
    boxOf: (cells) => placed([{ id: "", widget: "", at: cells }])[0]?.box as Box,
    pinned: pinnedOn(screen, page),
  };
}
