// Whether anything on a screen leads to another of its pages: a rail, or a key. Pure.
import { pageOver } from "../../../engine/grid/together.ts";
import type { Card, Display, Pinned, Screen, Widget } from "../../../formats/types.ts";

type Widgets = Readonly<Record<string, unknown>>;

/** What turns the page, whichever is shown. */
const TURNS = ["screen.next", "screen.back"];

/** Whether something in it goes to one of these pages. */
function goesTo(node: unknown, pages: ReadonlySet<string>): boolean {
  if (typeof node !== "object" || node === null) return false;
  const { page, do: does } = node as { page?: unknown; do?: unknown };
  if ((typeof page === "string" && pages.has(page)) || (typeof does === "string" && TURNS.includes(does))) return true;
  return Object.values(node).some((one) => goesTo(one, pages));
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

/** `pinned`: whether what is pinned is on the display. */
export function hasWay({ pages, pinned = [] }: Screen, widgets: Widgets, isPinnedShown = true): boolean {
  if (pages.length < 2) return true;
  const all = new Set(pages.map(({ id }) => id));
  const isRailOfPages = ({ rail }: Pinned) =>
    rail?.some((item) => "pages" in item && (item.which !== "together" || pages.some((one) => pageOver(one, pages))));
  const lies = isPinnedShown ? pinned.filter(({ off }) => !off) : [];
  if (lies.some((one) => isRailOfPages(one) || goesTo(whole(one, widgets), all))) return true;
  return pages.some(({ id, cards }) => {
    const others = new Set([...all].filter((one) => one !== id));
    return cards.some((card) => !card.off && goesTo(whole(card, widgets), others));
  });
}

/** Whether somebody at this display sees the first page only: nothing leads on, and it isn't there to show one page. */
export const isStuck = (display: Display, screen: Screen, widgets: Widgets): boolean =>
  display.dots !== true && display.page === undefined && !hasWay(screen, widgets, display.pinned !== false);
