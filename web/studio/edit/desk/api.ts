import type { Boxes } from "../../draw/boxes.ts";

/** What the canvas tells the parts that lie on it. All of it is in px of the display, however large it is shown. */
export interface DeskApi extends Boxes {
  /** Where the pointer is, from the top left of the display. */
  at: (event: { clientX: number; clientY: number }) => { x: number; y: number };
  /** A card as it is drawn, such as to move it along with the pointer. */
  node: (card: string) => HTMLElement | null;
}
