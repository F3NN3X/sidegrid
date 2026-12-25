import type { Box } from "../../../engine/grid/place.ts";
import type { Spot } from "../../../engine/grid/rail.ts";
import type { Boxes } from "../../draw/boxes.ts";

/** What the canvas tells the parts that lie on it. All of it is in px of the display, however large it is shown. */
export interface DeskApi extends Boxes {
  /** Where everything pinned lies that is seen there, by its id. */
  layer: ReadonlyMap<string, Box>;
  /** What is on each rail that is seen, by the id of the rail. */
  spots: ReadonlyMap<string, readonly Spot[]>;
  /** Where the pointer is, from the top left of the display. */
  at: (event: { clientX: number; clientY: number }) => { x: number; y: number };
  /** A card as it is drawn, such as to move it along with the pointer. */
  node: (card: string) => HTMLElement | null;
}
