// The readings of a value that is one number of several connections: those of each, put together as the value itself is. Pure.
import type { Value, WireHistory } from "../../formats/types";
import type { Source } from "../source";
import { together } from "./several";

type Ask = Source["history"];
type Point = WireHistory["points"][number];

/** Neither stands in the name of a value. */
const [HOW, AND] = ["=", "+"];

/** The name such readings are asked for by. Undefined: nobody says how they go together, or none has any. */
export function namedOf(names: readonly (string | undefined)[], how: Value["together"]): string | undefined {
  const own = names.filter((name) => name !== undefined);
  return how && own.length > 0 ? `${how}${HOW}${own.join(AND)}` : undefined;
}

/** What each of them was at this moment. Undefined: not known. */
function reader({ points }: WireHistory) {
  let next = 0;
  return (until: number): Point | undefined => {
    while (next < points.length && Number(points[next][0]) < until) next++;
    const at = points[next - 1];
    return at && at[2] !== null ? at : undefined;
  };
}

/** One is as it was until its next point. Where none is known there is a gap, as for a single one. */
export function summed(all: readonly WireHistory[], name: string, how: Value["together"]): WireHistory {
  const [step, from, to] = [
    Math.max(...all.map((one) => one.step)),
    Math.min(...all.map((one) => one.from)),
    Math.max(...all.map((one) => one.to)),
  ];
  const starts = all.flatMap(({ points }) => points.map(([at]) => Math.floor(Number(at) / step) * step));
  const moments = [...new Set(starts)].sort((a, b) => a - b);
  const read = all.map(reader);
  const points = moments.map((at): Point => {
    const now = read.map((one) => one(at + step));
    const [low, mean, high] = [1, 2, 3].map(
      (of) =>
        together(
          now.map((one) => one?.[of]),
          how,
        ) ?? null,
    );
    return [at, low, mean, high];
  });
  const known = points.filter(([, , mean]) => mean !== null);
  const of = (at: 1 | 2 | 3, by: Value["together"]) =>
    together(
      known.map((one) => one[at]),
      by,
    ) ?? null;
  return { name, from, to, step, points, min: of(1, "min"), mean: of(2, "mean"), max: of(3, "max") };
}

/**
 * For how many seconds all of them together were above this, not each of them added up. As finely as the points say it: each is the mean of
 * its step.
 */
function secondsAbove({ points, to }: WireHistory, limit: number): number | undefined {
  const known = points.flatMap(([at, , mean], i) =>
    mean === null ? [] : [{ mean: Number(mean), lasts: Math.max(Number(points[i + 1]?.[0] ?? to) - Number(at), 0) }],
  );
  if (known.length === 0) return undefined;
  const over = known.filter(({ mean }) => mean > limit);
  return Math.round(over.reduce((sum, { lasts }) => sum + lasts, 0) / 1000);
}

/** Asks for each of them. One that has none is left out, as it is of the value now. */
export const withSums =
  (ask: Ask): Ask =>
  async (name, minutes, above) => {
    const [how, names] = name.split(HOW);
    if (names === undefined) return ask(name, minutes, above);
    const all = await Promise.all(names.split(AND).map((one) => ask(one, minutes)));
    const own = all.filter((one) => one !== undefined);
    if (own.length === 0) return undefined;
    const sum = summed(own, name, how as Value["together"]);
    const seconds = above === undefined ? undefined : secondsAbove(sum, above);
    return seconds === undefined ? sum : { ...sum, above: seconds };
  };
