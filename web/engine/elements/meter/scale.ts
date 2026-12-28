// Where a loudness is on a meter: its scale, the numbers beside it, and where its colours begin. Pure but for what it asks the scope.
import type { Meter } from "../../../formats/types";
import { own } from "../../own";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { numberOf, wordOf } from "../sound/given";

/** The dB that a meter goes over: its 0 and its 100 are these. One whose source hears less says so in dB too, down to DEEPEST. */
export const [QUIETEST, LOUDEST, DEEPEST] = [-60, 0, -120];

const CURVES = ["even", "console"] as const;
/** Where 0 dB is with the curve of a console, when its scale goes on over that. */
const UNITY = 0.75;

/**
 * How loud each side is, from 0 to 1 of the dB there are above `floor`. A meter with one number has the same on both. Below -60 dB only
 * what the source says in dB is known.
 */
export function sides(value: unknown, floor = QUIETEST): [left: number, right: number] {
  const all = value !== null && typeof value === "object" ? (value as Record<string, unknown>) : { left: value };
  const within = (one: number) => Math.min(Math.max(one, 0), 1);
  const loud = (one: unknown, db: unknown) => {
    const share = typeof one === "number" ? within(one / 100) : 0;
    if (floor >= QUIETEST) return share;
    const known = typeof db === "number" ? db : share > 0 ? QUIETEST - share * QUIETEST : undefined;
    return known === undefined ? 0 : within(1 - known / floor);
  };
  const { left, right, leftDb, rightDb } = all;
  return [loud(left, leftDb), loud(right ?? left, right === undefined ? leftDb : rightDb)];
}

/** How far apart its numbers can be, in dB. */
const STEPS = [3, 6, 10, 20, 30];
/** At most so many steps, so that its numbers have room beside each other. */
const MOST_STEPS = 4;

export interface Scale {
  low: number;
  high: number;
  curve?: (typeof CURVES)[number];
}
/** Less than this share of it between two numbers is too near. */
const NEAREST = 0.2;

/** The numbers beside it, from the loudest down. With the curve of a console the quiet ones would stand on each other. */
export function numbersOf(scale: Scale): number[] {
  const { low, high } = scale;
  const step = STEPS.find((one) => (high - low) / one <= MOST_STEPS) ?? 30;
  const first = Math.floor(high / step) * step;
  const all = Array.from({ length: Math.floor((first - low) / step) + 1 }, (_, i) => first - i * step);
  let last = Number.POSITIVE_INFINITY;
  return all.filter((db) => {
    const at = shareOf(db, scale);
    if (last - at < NEAREST) return false;
    last = at;
    return true;
  });
}

/** What a widget and its card say of the scale. */
export function scaling(spec: Meter, scope: Scope) {
  const change = own(scope.card.values, spec.meter);
  const levels = typeof change?.levels === "object" ? change.levels : spec.levels;
  const [low, high] = [
    numberOf(scope, change?.min ?? spec.min, DEEPEST, -10),
    numberOf(scope, change?.max ?? spec.max, -30, 6),
  ];
  const [warning, danger] = [levels?.warning, levels?.danger].map((one) => numberOf(scope, one, DEEPEST, LOUDEST));
  const curve = wordOf(scope, spec.curve, CURVES);
  return (look: Look) => {
    const from = low(look) ?? QUIETEST;
    const scale: Scale = { low: from, high: Math.max(high(look) ?? LOUDEST, from + 6), curve: curve(look) };
    return { scale, levels: { warning: warning(look), danger: danger(look) } };
  };
}

/** How much of a scale is under this many dB, from 0 to 1. */
export function shareOf(db: number, { low, high, curve }: Scale): number {
  const even = (from: number, to: number) => Math.min(Math.max((db - from) / (to - from), 0), 1);
  if (curve !== "console") return even(low, high);
  const top = Math.min(0, high);
  if (db > top && high > 0) return UNITY + even(0, high) * (1 - UNITY);
  return (1 - Math.sqrt(1 - even(low, top))) * (high > 0 ? UNITY : 1);
}

/** Where amber and red begin, from 0 to 1. What it has none of begins behind its end. */
export function endsOf(scale: Scale, { warning, danger }: { warning?: number; danger?: number }): [number, number] {
  const red = danger === undefined ? 1.01 : shareOf(danger, scale);
  return [Math.min(warning === undefined ? red : shareOf(warning, scale), red), red];
}

/** How loud it is in dB, as it is written. */
export const written = (level: number, floor = QUIETEST) => (level <= 0 ? "–" : (floor - level * floor).toFixed(1));
