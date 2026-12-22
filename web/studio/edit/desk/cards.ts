// What can be done with a whole card, wherever it lies.
import type { Card, Page, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { idsOf, newId } from "../ids.ts";

type At = Card["at"];

const meets = ([x, y, w, h]: At, [a, b, c, d]: At) => x < a + c && a < x + w && y < b + d && b < y + h;

/** The cells of a page that pinned items take. */
export function pinnedOn({ pinned = [] }: Screen, page: Page): At[] {
  const stays = page.pinned === false ? [] : pinned;
  const inPlace = stays.filter((one) => !one.off && one.mode !== "float" && (one.pages?.includes(page.id) ?? true));
  return inPlace.flatMap(({ at }) => (at ? [at] : []));
}

/** The cells of a page that something lies in. */
const takenOn = (screen: Screen, page: Page): At[] => [
  ...page.cards.filter((card) => !card.off).map(({ at }) => at),
  ...pinnedOn(screen, page),
];

/** The first place from the top left where so many cells are free. */
export function freeAt(screen: Screen, page: Page, [across, down]: [number, number]): At | undefined {
  const { columns, rows } = screen.grid;
  const taken = takenOn(screen, page);
  for (let y = 0; y + down <= rows; y++)
    for (let x = 0; x + across <= columns; x++) {
      const at: At = [x, y, across, down];
      if (!taken.some((one) => meets(one, at))) return at;
    }
  return undefined;
}

/**
 * Where a card has room: at the size asked for, or else at the largest it can have. `fits` says whether it is large enough with so many
 * cells.
 */
export function roomFor(
  screen: Screen,
  page: Page,
  [across, down]: [number, number],
  fits: (across: number, down: number) => boolean,
): At | undefined {
  const sizes = Array.from({ length: across }, (_, i) => i + 1).flatMap((w) =>
    Array.from({ length: down }, (_, i): [number, number] => [w, i + 1]),
  );
  sizes.sort(([a, b], [c, d]) => c * d - a * b);
  for (const [w, h] of sizes) {
    const at = (w === across && h === down) || fits(w, h) ? freeAt(screen, page, [w, h]) : undefined;
    if (at) return at;
  }
  return undefined;
}

/** Changes the cards of one page. */
const onPage =
  (page: string, change: (cards: Card[], doc: Screen, page: Page) => Card[] | undefined): Change<Screen> =>
  (doc) => {
    const own = doc.pages.find(({ id }) => id === page);
    const cards = own && change(own.cards, doc, own);
    if (!cards) return undefined;
    const pages = doc.pages.map((one) => (one === own ? { ...own, cards } : one)) as Screen["pages"];
    return { ...doc, pages };
  };

/** Another one like it, in these cells. */
export const copyCard = (page: string, card: string, at: At): Change<Screen> =>
  onPage(page, (cards, doc, own) => {
    const like = cards.find(({ id }) => id === card);
    // Somebody else can have put something there since.
    if (!like || takenOn(doc, own).some((one) => meets(one, at))) return undefined;
    return [...cards, { ...like, id: newId(like.id, idsOf(doc, "cards")), at }];
  });

export const removeCard = (page: string, card: string): Change<Screen> =>
  onPage(page, (cards) => (cards.some(({ id }) => id === card) ? cards.filter(({ id }) => id !== card) : undefined));
