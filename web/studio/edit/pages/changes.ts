// What can be done with the pages of a screen. Each finds its page by id, also when somebody else changed the others.
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Card, Page, Pinned, Screen } from "../../../formats/types.ts";
import { idsOf } from "../../draw/ids.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { same } from "../../files/parts.ts";
import { hasPages } from "../pinned/items.ts";

export { LONGEST_TITLE, MOST_PAGES } from "../../draw/ids.ts";

/** Where something was done between these two, when it wasn't on the page that is shown: the first page that came or is another one. */
export function doneOn(before: Screen, after: Screen, shown: string): string | undefined {
  const others = after.pages.filter(
    (page) =>
      !same(
        page,
        before.pages.find(({ id }) => id === page.id),
      ),
  );
  return others.some(({ id }) => id === shown) ? undefined : others[0]?.id;
}

const withPages = (doc: Screen, pages: Page[]): Screen => ({ ...doc, pages: pages as Screen["pages"] });

const onPage =
  (id: string, change: (page: Page) => Page): Change<Screen> =>
  (doc) =>
    doc.pages.some((page) => page.id === id)
      ? withPages(
          doc,
          doc.pages.map((page) => (page.id === id ? change(page) : page)),
        )
      : undefined;

/** An empty one behind the others. */
export const addPage: Change<Screen> = (doc) => {
  const taken = idsOf(doc, "pages");
  let n = doc.pages.length + 1;
  while (taken.has(`page-${n}`)) n++;
  return withPages(doc, [...doc.pages, { id: `page-${n}`, title: `Page ${n}`, cards: [] }]);
};

export const renamePage = (id: string, title: string) => onPage(id, (page) => ({ ...page, title }));

/** Whether the rail has an item for it. */
export const railPage = (id: string, isOn: boolean) =>
  onPage(id, ({ rail: _, ...page }) => (isOn ? page : { ...page, rail: false }));

/** The pages under this one, or those that are under none. */
export const listed = (pages: readonly Page[], under?: string): Page[] =>
  pages.filter((page) => pageOver(page, pages)?.id === under);

/** Each page with those under it right behind it. Without any it is the order they had. */
export const inGroups = (pages: readonly Page[]): Page[] =>
  listed(pages).flatMap((top) => [top, ...pagesUnder(top, pages)]);

/** Among those it stands with: the pages under the same one, or those under none, which take theirs along. */
export const movePage =
  (id: string, by: 1 | -1): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    const beside = page && listed(doc.pages, pageOver(page, doc.pages)?.id);
    const other = beside?.[beside.indexOf(page as Page) + by];
    if (!page || !other) return undefined;
    const swapped = doc.pages.map((one) => (one === page ? other : one === other ? page : one));
    return withPages(doc, inGroups(swapped));
  };

/** Puts it under another page, behind those that are there already, or under none. Undefined: that would be a second level. */
export const setUnder =
  (id: string, under: string | undefined): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    if (!page) return undefined;
    const others = doc.pages.filter((one) => one !== page);
    const over = others.find((one) => one.id === under);
    const isDeep = over && (pageOver(over, doc.pages) || pagesUnder(page, doc.pages).length > 0);
    if (under !== undefined && (!over || isDeep)) return undefined;
    if (page.under === under) return doc;
    const next = put(page, "under", under);
    const pages = under === undefined ? doc.pages.map((one) => (one === page ? next : one)) : [...others, next];
    return withPages(doc, inGroups(pages));
  };

/** Before that page, or behind all. When that one is gone, it stays where it is. Pages that belong together stay beside each other. */
export const orderPage =
  (id: string, before: string | undefined): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    if (!page || (before !== undefined && !doc.pages.some((one) => one.id === before))) return undefined;
    if (before === id) return doc;
    const others = doc.pages.filter((one) => one !== page);
    const at = others.findIndex((one) => one.id === before);
    const next = inGroups(others.toSpliced(at < 0 ? others.length : at, 0, page));
    return next.every((one, i) => one === doc.pages[i]) ? doc : withPages(doc, next);
  };

/** The same without what opens that page, wherever it stands in there. Undefined: that was all there was. */
function notTo<T>(of: T, page: string): T | undefined {
  if (typeof of !== "object" || of === null) return of;
  if (Array.isArray(of)) {
    const left = of.map((one) => notTo(one, page)).filter((one) => one !== undefined);
    return left.length > 0 || of.length === 0 ? (left as T) : undefined;
  }
  const all = Object.entries(of);
  // Something of a widget's own that has such a field beside others is no action.
  const [only] = all.length === 1 ? all : [];
  if (only?.[0] === "page" && only[1] === page) return undefined;
  // What a command is given, and what is remembered, only has names of its own.
  const inside = (key: string, one: unknown) => (key === "with" || key === "remember" ? one : notTo(one, page));
  const left = all.map(([key, one]) => [key, inside(key, one)] as const).filter(([, one]) => one !== undefined);
  // A key with nothing to do is none, and so are no more keys.
  const isLost = ["tap", "keys"].some((key) => key in of && !left.some(([name]) => name === key));
  return isLost ? undefined : (Object.fromEntries(left) as T);
}

/** A card, something pinned or on a rail, without what opens that page. The same object when there was nothing. */
function without<T extends object>(one: T, page: string): T {
  const all: Partial<Card> = one;
  let next = all;
  for (const key of ["tap", "hold"] as const) next = put(next, key, notTo(all[key], page));
  if (all.swipe) {
    const [left, right] = [notTo(all.swipe.left, page), notTo(all.swipe.right, page)];
    next = put(next, "swipe", left || right ? put(put(all.swipe, "left", left), "right", right) : undefined);
  }
  // A widget can ask what a key of its own does, also for each in a list. What was only that comes as the widget has it.
  if (all.settings) {
    const own = Object.entries(all.settings).map(([id, of]) => [id, notTo(of, page)] as const);
    next = put(next, "settings", Object.fromEntries(own.filter(([, of]) => of !== undefined)) as Card["settings"]);
  }
  return same(next, one) ? one : (next as T);
}
/** Undefined: a rail with nothing left on it. */
export const itemWithout = (item: Pinned, page: string): Pinned | undefined => {
  const next = without(item, page);
  if (!next.rail) return next;
  // A key with nothing to do is none.
  const rail = next.rail.map((one) => without(one, page)).filter((one) => !("title" in one) || one.tap !== undefined);
  if (same(rail, next.rail)) return next;
  return rail.length > 0 ? put(next, "rail", rail as Pinned["rail"]) : undefined;
};

/** What is pinned without that page, and what is pinned to it alone goes. A rail with nothing left has the pages, but for where another one has them: then it goes too. */
function pinnedWithout(pinned: readonly Pinned[], page: string): Pinned[] {
  const left = pinned.flatMap((item) => {
    if (!item.pages?.includes(page)) return [item];
    const [first, ...others] = item.pages.filter((one) => one !== page);
    return first ? [{ ...item, pages: [first, ...others] } as Pinned] : [];
  });
  let hasRail = left.some((item) => hasPages(item, "all"));
  return left.flatMap((item) => {
    const own = itemWithout(item, page);
    if (own) return [own];
    if (hasRail) return [];
    hasRail = true;
    return [put(item, "rail", [{ pages: true }])];
  });
}

/** What leads to it goes with it: the rules that show it, what opens it with a touch, and what is pinned to it alone. The pages under it stand by themselves, each with a key: one that was hidden was only so in the group. */
export const removePage =
  (id: string): Change<Screen> =>
  (doc) => {
    const pages = doc.pages.filter((page) => page.id !== id);
    if (pages.length === 0 || pages.length === doc.pages.length) return undefined;
    const next = withPages(
      doc,
      pages.map((page) => ({
        ...(page.under === id ? put(put(page, "under", undefined), "rail", undefined) : page),
        cards: page.cards.map((card) => without(card, id)),
      })),
    );
    if (doc.rules) next.rules = doc.rules.filter((rule) => rule.page !== id);
    if (doc.pinned) next.pinned = pinnedWithout(doc.pinned, id);
    return next;
  };
