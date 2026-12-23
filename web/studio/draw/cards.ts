// What can be done with a whole card, wherever it lies.
import type { Card, Page, Pinned, Screen } from "../../formats/types.ts";
import type { Change } from "../files/document.ts";

type At = Card["at"];

export const meets = ([x, y, w, h]: At, [a, b, c, d]: At) => x < a + c && a < x + w && y < b + d && b < y + h;

/** How far cells stick out of a grid, on each of its sides. */
const outOf = ({ columns, rows }: { columns: number; rows: number }, [x, y, w, h]: At) =>
  [-x, -y, x + w - columns, y + h - rows].map((by) => Math.max(0, by));

/** Whether a card would stick out of the grid, and further than it did. `was`: where it lay. One that is new lay nowhere. */
export function goesOut(grid: { columns: number; rows: number }, at: At, was?: At): boolean {
  const before = was ? outOf(grid, was) : [];
  return outOf(grid, at).some((by, i) => by > (before[i] ?? 0));
}

/** The cells of a page that pinned items take. */
export function pinnedOn({ pinned = [] }: Screen, page: Page): At[] {
  const stays = page.pinned === false ? [] : pinned;
  const inPlace = stays.filter((one) => !one.off && one.mode !== "float" && (one.pages?.includes(page.id) ?? true));
  return inPlace.flatMap(({ at }) => (at ? [at] : []));
}

/** Whether two pinned items lie on each other: in place, and both there on any page. The checker refuses that. */
export const clash = (a: Pinned, b: Pinned): boolean =>
  !a.off &&
  !b.off &&
  a.at !== undefined &&
  b.at !== undefined &&
  meets(a.at, b.at) &&
  (!a.pages || !b.pages || a.pages.some((page) => b.pages?.includes(page) === true));

/** The cells of a page that something lies in. */
const takenOn = (screen: Screen, page: Page): At[] => [
  ...page.cards.filter((card) => !card.off).map(({ at }) => at),
  ...pinnedOn(screen, page),
];

/**
 * Which cards of a screen lie on another one or on something pinned: a name for each two, that stays the same while they do. Only of the
 * cards that are `among` those of another state of it. And which pinned items lie on each other, wherever they come from: with such two the
 * file would be refused.
 */
export function overlapsOf(screen: Screen, among = screen): string[] {
  const known = new Set(among.pages.flatMap(({ cards }) => cards.map(({ id }) => id)));
  const { pinned: stays = [] } = screen;
  const both = stays.flatMap((one, i) =>
    stays
      .slice(i + 1)
      .filter((other) => clash(one, other))
      .map(({ id }) => ["pinned", ...[one.id, id].sort()].join(" ")),
  );
  const onPages = screen.pages.flatMap((page) => {
    const cards = page.cards.filter((card) => !card.off && known.has(card.id));
    const pinned = pinnedOn(screen, page);
    return cards.flatMap((card, i) => [
      ...cards
        .slice(i + 1)
        .filter(({ at }) => meets(at, card.at))
        .map(({ id }) => [page.id, ...[id, card.id].sort()].join(" ")),
      ...pinned.filter((at) => meets(at, card.at)).map((at) => `${page.id} ${card.id} ${at}`),
    ]);
  });
  return [...both, ...onPages];
}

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
export const onPage =
  (page: string, change: (cards: Card[], doc: Screen, page: Page) => Card[] | undefined): Change<Screen> =>
  (doc) => {
    const own = doc.pages.find(({ id }) => id === page);
    const cards = own && change(own.cards, doc, own);
    if (!cards) return undefined;
    const pages = doc.pages.map((one) => (one === own ? { ...own, cards } : one)) as Screen["pages"];
    return { ...doc, pages };
  };
