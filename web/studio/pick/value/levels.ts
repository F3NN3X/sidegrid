// From which number on a value has another colour. Its source says that of the number it has, or of the share of its scale, and the card of
// the number that is shown: here all of them are that.
import named from "../../../../builtin/levels.json";
import { own } from "../../../engine/own.ts";
import { endsOf, type Info, manner, SHARES } from "../../../engine/values/reading.ts";
import type { Levels, ValueChange } from "../../../formats/types.ts";
import { put } from "../../files/fields.ts";

export type Bounds = Exclude<Levels, string>;
const STARTS = ["lit", "warning", "danger"] as const;

export const hasAny = (levels: Bounds | undefined): boolean => STARTS.some((key) => levels?.[key] !== undefined);

/** All its numbers as `to` makes them, without what 0.1 + 0.2 leaves behind. */
function each(bounds: Bounds, to: (start: number) => number): Bounds {
  const starts = STARTS.flatMap((key) => {
    const start = bounds[key];
    return start === undefined ? [] : [[key, Number(to(start).toPrecision(12))]];
  });
  return { ...Object.fromEntries(starts), ...(bounds.low && { low: true }) };
}

/**
 * The levels of the number that is shown: the card's own, or else those of its source. `info` has the ends of the scale as numbers, where
 * they are known. Undefined: they are of the share of a scale that nobody knows the ends of.
 */
export function levelsOf(info: Info, change: ValueChange): Bounds | undefined {
  const levels = change.levels ?? info.levels;
  const bounds = typeof levels === "string" ? own(named as Record<string, Bounds>, levels) : levels;
  if (!bounds) return {};
  const how = manner(info, {}, change);
  if (typeof levels === "string" && SHARES.includes(levels)) {
    const { low, high } = endsOf(how, () => undefined);
    // Per cent without an end are the share themselves.
    if (high === undefined && how.way.unit === "%") return bounds;
    if (low === undefined || high === undefined || high <= low) return undefined;
    return each(bounds, (share) => low + ((high - low) * share) / 100);
  }
  if (change.levels !== undefined) return bounds;
  // As the engine has it: 0 times isn't counted.
  const times = how.times || 1;
  const shown = each(bounds, (start) => start * times);
  // Turned round by a number below 0, high is what's bad where low was.
  return times < 0 ? put(shown, "low", bounds.low ? undefined : true) : shown;
}

/** With one of them changed, all of them are the card's from then on. Without any left it never has another colour. */
export function setLevel<K extends keyof Bounds>(
  info: Info,
  change: ValueChange,
  key: K,
  value: Bounds[K] | undefined,
): ValueChange {
  const next = put(levelsOf(info, change) ?? {}, key, value);
  return { ...change, levels: hasAny(next) ? next : {} };
}
