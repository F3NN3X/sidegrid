import type { Box } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";

/** What the canvas tells the parts that lie on it. All of it is in px of the display, however large it is shown. */
export interface DeskApi {
  /** Where each card of the page lies, by its id. */
  boxes: ReadonlyMap<string, Box>;
  /** Where a card would lie in these cells. */
  boxOf: (at: Card["at"]) => Box;
  /** The cells of the page that pinned items take: no card can lie there. */
  pinned: Card["at"][];
  /** Where the pointer is, from the top left of the display. */
  at: (event: { clientX: number; clientY: number }) => { x: number; y: number };
  /** A card as it is drawn, such as to move it along with the pointer. */
  node: (card: string) => HTMLElement | null;
}
