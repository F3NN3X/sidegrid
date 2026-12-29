// The card that a widget is looked at on: the one the user came from, or else the first that has it on the chosen screen.
import { place } from "../../engine/grid/place.ts";
import type { Card, Page, Screen } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { wornOn } from "../draw/one.ts";
import { sizesOf } from "../draw/sizes.ts";
import { MINE } from "../files/whole.ts";
import { connectionFor } from "../pick/widget/thing.ts";
import type { Work } from "./work.ts";

export interface Seat {
  /** What it is drawn on. Its settings aren't those of a widget on no page. */
  card: Card;
  worn: Pick<Screen, "theme" | "cards" | "font">;
  width: number;
  height: number;
  /** Where the card is. Undefined: no page of this screen has the widget. */
  on?: { screen: string; page: Page };
}

const PLAIN = { theme: "sidegrid/classic" };

export function seatOf(
  { name, widget }: Pick<Work, "name" | "widget">,
  around: Around,
  screenId: string | undefined,
  cardId?: string,
): Seat {
  const screen = screenId === undefined ? undefined : around.screens.get(MINE + screenId)?.doc;
  const cards = (screen?.pages ?? []).flatMap((page) => page.cards.map((card) => ({ page, card })));
  const its = cards.filter(({ card }) => card.widget === name);
  const found = its.find(({ card }) => card.id === cardId) ?? its[0];
  if (screen && screenId !== undefined && found) {
    const { page, card } = found;
    const widgets = { [name]: widget };
    const box = place(screen, page, screen.size, { widgets }).find((one) => one.card.id === card.id)?.box;
    if (box) {
      const { width, height } = box;
      return { card, worn: wornOn({ screen, page }), width, height, on: { screen: screenId, page } };
    }
  }
  const connection = connectionFor(around, name);
  const card: Card = { id: "one", widget: name, at: [0, 0, 1, 1], ...(connection && { connection }) };
  return { card, worn: screen ? wornOn({ screen }) : PLAIN, ...sizesOf(widget).usual };
}
