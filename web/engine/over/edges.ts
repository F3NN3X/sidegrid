// Where a swipe from an edge begins that brings a pinned item in.
import type { Pinned } from "../../formats/types";

export type Edge = NonNullable<Pinned["edge"]>;

/** How near an edge it begins, in px. */
const NEAR = 28;

/** Whether a finger there can bring in what is at this edge. */
export const isNear = (edge: Edge, [x, y]: [number, number], { width, height }: Pick<DOMRect, "width" | "height">) =>
  ({ left: x, right: width - x, top: y, bottom: height - y })[edge] <= NEAR;

/** The host of a stage says which of its edges have one, for whoever would give a finger there to somebody else. */
export const EDGES = "data-edges";
