// What can be done with the pages of a screen. Each finds its page by id, also when somebody else changed the others.
import type { Page, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { same } from "../../files/parts.ts";
import { idsOf } from "../ids.ts";

/** As many as a screen can have, and as long as a name can be. */
export const [MOST_PAGES, LONGEST_TITLE] = [60, 40];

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

export const movePage =
  (id: string, by: 1 | -1): Change<Screen> =>
  (doc) => {
    const at = doc.pages.findIndex((page) => page.id === id);
    const page = doc.pages[at];
    if (!page || !doc.pages[at + by]) return undefined;
    return withPages(doc, doc.pages.toSpliced(at, 1).toSpliced(at + by, 0, page));
  };

/** Before that page, or behind all. When that one is gone, it stays where it is. */
export const orderPage =
  (id: string, before: string | undefined): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    if (!page || (before !== undefined && !doc.pages.some((one) => one.id === before))) return undefined;
    if (before === id) return doc;
    const others = doc.pages.filter((one) => one !== page);
    const at = others.findIndex((one) => one.id === before);
    return withPages(doc, others.toSpliced(at < 0 ? others.length : at, 0, page));
  };

/** The rules that show it go with it, and what is pinned to it alone: both would lead nowhere. */
export const removePage =
  (id: string): Change<Screen> =>
  (doc) => {
    const pages = doc.pages.filter((page) => page.id !== id);
    if (pages.length === 0 || pages.length === doc.pages.length) return undefined;
    const next = withPages(doc, pages);
    if (doc.rules) next.rules = doc.rules.filter((rule) => rule.page !== id);
    if (doc.pinned)
      next.pinned = doc.pinned.flatMap((item) => {
        if (!item.pages?.includes(id)) return [item];
        const [first, ...others] = item.pages.filter((page) => page !== id);
        return first ? [{ ...item, pages: [first, ...others] }] : [];
      });
    return next;
  };
