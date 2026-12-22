// What the panel changes in a screen. A card is found by its id, wherever it is by then, and what is as it comes leaves the file.
import type { Card, Page, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";

/** Without the field when it is undefined. */
export function put<T extends object, K extends keyof T>(of: T, key: K, value: T[K] | undefined): T {
  if (value !== undefined) return { ...of, [key]: value };
  const { [key]: _, ...rest } = of;
  return rest as T;
}

/** Undefined when nothing is in it. */
export const orNone = <T extends object>(of: T): T | undefined => (Object.keys(of).length > 0 ? of : undefined);

export const onCard =
  (id: string, change: (card: Card) => Card | undefined): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find(({ cards }) => cards.some((card) => card.id === id));
    const card = page?.cards.find((one) => one.id === id);
    const next = card && change(card);
    if (!page || !next) return undefined;
    const cards = page.cards.map((one) => (one === card ? next : one));
    return { ...doc, pages: doc.pages.map((one) => (one === page ? { ...page, cards } : one)) as Screen["pages"] };
  };

export const onPage =
  (id: string, change: (page: Page) => Page): Change<Screen> =>
  (doc) =>
    doc.pages.some((page) => page.id === id)
      ? { ...doc, pages: doc.pages.map((page) => (page.id === id ? change(page) : page)) as Screen["pages"] }
      : undefined;

/** So many columns and rows are taken by what lies on any of the pages. */
export function takenBy({ pages, pinned = [] }: Screen): { columns: number; rows: number } {
  const all = [...pages.flatMap(({ cards }) => cards), ...pinned].flatMap(({ at }) => (at ? [at] : []));
  return {
    columns: Math.max(1, ...all.map(([x, , across]) => x + across)),
    rows: Math.max(1, ...all.map(([, y, , down]) => y + down)),
  };
}

/** Undefined when somebody has put something meanwhile where there would be nothing any more. */
export const setGrid =
  (key: keyof Screen["grid"], value: number | undefined): Change<Screen> =>
  (doc) => {
    if ((key === "columns" || key === "rows") && (value === undefined || value < takenBy(doc)[key])) return undefined;
    return { ...doc, grid: put(doc.grid, key, value) };
  };
