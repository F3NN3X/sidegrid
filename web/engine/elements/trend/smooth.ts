// A graph's line as a curve: through fewer places than there are readings, or nobody would see that it is one. Pure.
import type { Point } from "../../values/past";

/** Where the line goes, in the drawing. */
export type Spot = [x: number, y: number];

/** So many places a curve has in a whole graph. */
const PLACES = 60;
/** A reading that is so far from the others about it, in parts of the height of 100, is a peak: it stays as high as it was. */
const PEAK = 12;

interface Span {
  from: number;
  to: number;
  /** All of it comes anew each time, so its parts begin where it does. What only grows keeps its parts, and doesn't waver as time goes on. */
  isList?: boolean;
}

/** One place for each part of the time: in the middle of its readings, or at the one that stands out. */
export function places(
  points: readonly Point[],
  { from, to, isList }: Span,
  x: (at: number) => number,
  y: (value: number) => number,
): Spot[] {
  const all = points.flatMap(([at, value]) => (value === null ? [] : [{ at, x: x(at), y: y(value) }]));
  const part = (to - from) / PLACES;
  // With hardly more readings than places each has its own.
  if (all.length < ((all.at(-1)?.at ?? 0) - (all[0]?.at ?? 0)) / part / 0.7)
    return all.map((one): Spot => [one.x, one.y]);
  const parts = new Map<number, typeof all>();
  for (const one of all) {
    const of = Math.floor((one.at - (isList ? from : 0)) / part);
    const there = parts.get(of);
    if (there) there.push(one);
    else parts.set(of, [one]);
  }
  return [...parts.values()].map((some): Spot => {
    const middle = (key: "x" | "y") => some.reduce((sum, one) => sum + one[key], 0) / some.length;
    const [across, high] = [middle("x"), middle("y")];
    const out = some.reduce((most, one) => (Math.abs(one.y - high) > Math.abs(most.y - high) ? one : most));
    return Math.abs(out.y - high) > PEAK ? [out.x, out.y] : [across, high];
  });
}

/** How steep it is at each place, so that it is never higher or lower than the two it is between (Fritsch and Carlson). */
function slopes(spots: readonly Spot[]): number[] {
  const wide = spots.slice(1).map(([x], i) => x - spots[i][0]);
  const steep = spots.slice(1).map(([, y], i) => (wide[i] > 0 ? (y - spots[i][1]) / wide[i] : 0));
  return spots.map((_, i) => {
    const [before, after] = [steep[i - 1], steep[i]];
    if (before === undefined || after === undefined) return before ?? after ?? 0;
    if (before * after <= 0) return 0;
    const [a, b] = [wide[i - 1], wide[i]];
    return (3 * (a + b)) / ((2 * b + a) / before + (b + 2 * a) / after);
  });
}

/** The curve through all of them as path data. */
export function curve(spots: readonly Spot[]): string {
  const steep = slopes(spots);
  return spots
    .map(([x, y], i) => {
      const to = `${x.toFixed(1)} ${y.toFixed(2)}`;
      if (i === 0) return `M${to}`;
      const [fromX, fromY] = spots[i - 1];
      const third = (x - fromX) / 3;
      const [out, into] = [fromY + steep[i - 1] * third, y - steep[i] * third];
      return `C${(fromX + third).toFixed(1)} ${out.toFixed(2)} ${(x - third).toFixed(1)} ${into.toFixed(2)} ${to}`;
    })
    .join("");
}

/** How high the curve is at each of these, from left to right. */
export function heights(spots: readonly Spot[], across: readonly number[]): number[] {
  const steep = slopes(spots);
  return across.flatMap((x) => {
    const next = spots.findIndex(([at]) => at >= x);
    if (next <= 0) return spots.at(next)?.[1] ?? [];
    const [[fromX, fromY], [toX, toY]] = [spots[next - 1], spots[next]];
    const wide = toX - fromX;
    const on = (x - fromX) / wide;
    const [out, into] = [fromY + (steep[next - 1] * wide) / 3, toY - (steep[next] * wide) / 3];
    return (1 - on) ** 3 * fromY + 3 * (1 - on) ** 2 * on * out + 3 * (1 - on) * on ** 2 * into + on ** 3 * toY;
  });
}
