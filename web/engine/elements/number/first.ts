import type { Point } from "../../values/past";

/** The history begins so near to where it is asked from: this part of the time, and never less than so many ms. */
const [NEARLY, LEAST] = [0.05, 5000];

/** What was read at `from`. Null: what is known begins later, or again after a gap, and says nothing of so long ago. */
export function firstOf(points: readonly Point[], from: number, to: number): number | null {
  const near = from + Math.max((to - from) * NEARLY, LEAST);
  // The one before that is a gap that lasts until the next one.
  return points.find(([at, value]) => value !== null && at <= near)?.[1] ?? null;
}
