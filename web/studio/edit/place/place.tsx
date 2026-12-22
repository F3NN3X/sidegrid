import type { ComponentProps, ReactNode } from "react";
import type { Box } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";
import type { DeskApi } from "../desk/api.ts";
import type { Editing } from "../editing.ts";

/** What the frame of a card does beside choosing it, and where it is while something is dragged. */
export interface Framed extends Pick<ComponentProps<"button">, "onPointerDown" | "onKeyDown"> {
  /** Where the frame is now, and the label with it. Left out: where the card lies. */
  box?: Box;
  /** What can't be seen now. The frame is still there, and keeps the focus and the pointer. */
  hides?: "label" | "both";
}

/** What moving and resizing adds to the canvas. */
export interface Placing {
  /** Asked for each card, each time the canvas is drawn. A card has been chosen before it hears of a press or a key. */
  frame?: (card: Card) => Framed;
  /** What lies over the frames, such as edges to pull and where something would go. In px of the display, times `--k`. */
  over?: ReactNode;
}

/** Moving and resizing cards goes here. Until then a card stays where it lies. */
export function usePlacing(_edit: Editing, _desk: DeskApi): Placing {
  return {};
}
