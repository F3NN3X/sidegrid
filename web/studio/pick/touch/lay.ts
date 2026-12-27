// What touches on a display say of how its touchscreen lies over it: turned, mirrored, and where exactly.
import type { TouchPanel } from "../../../formats/types.ts";

export type Place = [number, number];
export type Lay = Required<Pick<TouchPanel, "turn" | "flipX">>;
type Points = NonNullable<TouchPanel["points"]>;

export const far = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** As the server turns and mirrors it: first the one, then the other. Top and bottom the other way round is half a turn, mirrored. */
export function laid([x, y]: Place, { turn, flipX }: Lay): Place {
  const [u, v] = { 0: [x, y], 90: [1 - y, x], 180: [1 - x, 1 - y], 270: [y, 1 - x] }[turn];
  return [flipX ? 1 - u : u, v];
}

/** This far off, as a share of the display, a touch can be before it is set right. */
const OFF = 0.25;

/**
 * How it lies, from two circles beside each other that were touched while nothing was turned. Undefined: no way of lying fits them, as when
 * one of the touches was somewhere else.
 */
export function layOf(touches: readonly Place[], circles: readonly Place[]): Lay | undefined {
  const all = ([0, 90, 180, 270] as const).flatMap((turn) => [false, true].map((flipX) => ({ turn, flipX })));
  const offOf = (lay: Lay) => Math.max(...touches.map((touch, i) => far(laid(touch, lay), circles[i])));
  const [best] = all.map((lay) => ({ lay, off: offOf(lay) })).sort((a, b) => a.off - b.off);
  return best.off <= OFF ? best.lay : undefined;
}

/** Two of them closer than this are one place, and with those every finger would come down there. */
const SAME = 0.05;
export const isSame = (a: Place, b: Place) => far(a, b) < SAME;
/** Once it is turned right, a touch is this near its circle. */
const NEAR = 0.2;
export const isNear = (touch: Place, circle: Place) => far(touch, circle) <= NEAR;

/** Four in the corners of the display lie so on the glass too, but for this much. */
const BENT = 0.06;

/** How far four touches are from fitting each other, in px of a display of this size: each could be this much beside its circle. */
export function offBy(touches: readonly Place[], [width, height]: readonly number[]): number {
  const [a, b, c, d] = touches;
  return Math.hypot(((a[0] + c[0] - b[0] - d[0]) / 4) * width, ((a[1] + c[1] - b[1] - d[1]) / 4) * height);
}

/** The four points as a display's settings have them. Undefined: they don't fit each other, so one of them was beside its circle. */
export function pointsOf(touches: readonly Place[], circles: readonly Place[]): Points | undefined {
  const [a, b, c, d] = touches;
  const isBent = far([a[0] + c[0], a[1] + c[1]], [b[0] + d[0], b[1] + d[1]]) > BENT;
  if (isBent || touches.some((one, i) => touches.slice(i + 1).some((other) => isSame(one, other)))) return undefined;
  return touches.map((touch, i) => ({ touch, at: circles[i] })) as unknown as Points;
}
