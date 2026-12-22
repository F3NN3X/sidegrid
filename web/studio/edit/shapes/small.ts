import { place, type Size } from "../../../engine/grid/place.ts";
import type { Card, Page, Screen, Widget } from "../../../formats/types.ts";

/** The cards of a page that would have less room than their widgets say they need, on a display of this size. */
export function smallOn(screen: Screen, page: Page, size: Size, widgets: Readonly<Record<string, unknown>>): Card[] {
  const own = place(screen, page, size, { widgets }).filter(({ isPinned }) => !isPinned);
  return own.flatMap(({ card, box }) => {
    const least = (widgets[(card as Card).widget] as Widget | undefined)?.size?.min;
    return least && (box.width < least.width || box.height < least.height) ? [card as Card] : [];
  });
}
