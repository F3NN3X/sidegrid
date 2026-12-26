// Which pages belong together: one that is under another one, and those beside it there. Pure.
import type { Page, Pinned, RailPages } from "../../formats/types";

/** What of a page says where it belongs. */
type One = Pick<Page, "id" | "under">;

const named = <T extends One>({ under }: One, pages: readonly T[]) =>
  under === undefined ? undefined : pages.find(({ id }) => id === under);

/** The page that this one is under. There is one level only, so one that is under another itself counts as none, and so does a ring. */
export function pageOver<T extends One>(page: One, pages: readonly T[]): T | undefined {
  const over = named(page, pages);
  return over && !named(over, pages) ? over : undefined;
}

/** The pages under this one, in their order. */
export const pagesUnder = <T extends One>(page: One, pages: readonly T[]): T[] =>
  pages.filter((one) => pageOver(one, pages)?.id === page.id);

/** The page that the shown one is under, and all that are under it. Empty: it belongs with nobody. */
export function together<T extends One>(shown: One, pages: readonly T[]): T[] {
  const first = pageOver(shown, pages) ?? pages.find(({ id }) => id === shown.id);
  const others = first ? pagesUnder(first, pages) : [];
  return first && others.length > 0 ? [first, ...others] : [];
}

/** The pages that have a key there while this one is shown. */
export function keysOf({ which }: RailPages, pages: readonly Page[], shown: Page): Page[] {
  if (which !== "together") return pages.filter((page) => page.rail !== false && !pageOver(page, pages));
  const all = together(shown, pages).filter((page) => page.rail !== false);
  // A key to where one is already is of no use alone.
  return all.some(({ id }) => id !== shown.id) ? all : [];
}

/** Whether a rail has nothing to show with this page. Only one for pages that belong together can be without anything. */
export function isBare({ rail }: Pick<Pinned, "rail">, pages: readonly Page[], shown: Page): boolean {
  if (!rail) return false;
  const isTogether = rail.some((one) => "pages" in one && one.which === "together");
  return (
    isTogether && rail.every((one) => "space" in one || ("pages" in one && keysOf(one, pages, shown).length === 0))
  );
}
