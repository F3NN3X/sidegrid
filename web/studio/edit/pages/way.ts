// Whether somebody at a display gets to every page of its screen with one finger, or by a rule. Pure.
import { keysOf } from "../../../engine/grid/together.ts";
import type { Card, Display, Page, Pinned, Screen, Widget } from "../../../formats/types.ts";

type Widgets = Readonly<Record<string, unknown>>;

/** What turns the page, and by how many. It goes all the way round. */
const TURNS: Readonly<Record<string, number>> = { "screen.next": 1, "screen.back": -1 };

/** The ids of the pages that something in it goes to, as seen from the page at this place. */
function goals(node: unknown, pages: readonly Page[], at: number): string[] {
  if (typeof node !== "object" || node === null) return [];
  const { page, do: does } = node as { page?: unknown; do?: unknown };
  const by = typeof does === "string" && Object.hasOwn(TURNS, does) ? TURNS[does] : 0;
  const next = by && pages[(at + by + pages.length) % pages.length];
  return [
    ...(typeof page === "string" ? [page] : []),
    ...(next ? [next.id] : []),
    ...Object.values(node).flatMap((one) => goals(one, pages, at)),
  ];
}

/** A card, with what its widget brings itself. What the user chose stands in the place of that. */
function whole(card: Card | Pinned, widgets: Widgets): unknown[] {
  const { settings = [], view, layouts } = (card.widget ? (widgets[card.widget] ?? {}) : {}) as Partial<Widget>;
  const chosen = card.settings as Record<string, unknown> | undefined;
  const usual = settings
    .filter(({ id }) => chosen?.[id] === undefined)
    .map((one) => (one as { default?: unknown }).default);
  return [card, usual, view, layouts];
}

/** Where one finger gets to from this page. */
function from(page: Page, { pages, pinned = [] }: Screen, widgets: Widgets, isPinnedShown: boolean): string[] {
  const at = pages.indexOf(page);
  const lies =
    isPinnedShown && page.pinned !== false
      ? pinned.filter((one) => !one.off && (one.pages?.includes(page.id) ?? true))
      : [];
  const keyed = lies.flatMap(({ rail = [] }) =>
    rail.flatMap((item) => ("pages" in item ? keysOf(item, pages, page) : [])),
  );
  return [
    ...keyed.map(({ id }) => id),
    ...[...page.cards.filter(({ off }) => !off), ...lies].flatMap((one) => goals(whole(one, widgets), pages, at)),
  ];
}

/** Whether there are pages that nobody at this display comes to from the first one, and it isn't there to show one page. */
export function isStuck(display: Display, screen: Screen, widgets: Widgets): boolean {
  if (display.dots === true || display.page !== undefined) return false;
  const { pages, rules = [] } = screen;
  // A rule shows its page wherever somebody is, and what is on that leads on.
  const shown = display.rules === false ? [] : rules.filter(({ off }) => !off).map(({ page }) => page);
  const reached = new Set<string>();
  const next = [...pages.slice(0, 1).map(({ id }) => id), ...shown];
  for (let id = next.pop(); id !== undefined; id = next.pop()) {
    const page = reached.has(id) ? undefined : pages.find((one) => one.id === id);
    if (!page) continue;
    reached.add(id);
    next.push(...from(page, screen, widgets, display.pinned !== false));
  }
  return reached.size < pages.length;
}
