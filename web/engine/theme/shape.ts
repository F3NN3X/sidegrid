// The outline of a box as path data, at the size the box really has: a corner, a notch or a line drawn by hand is never stretched. Pure.
import type { Box } from "../../formats/types";
import { within } from "./paint";

export interface Size {
  width: number;
  height: number;
}

export interface Corner {
  kind: "round" | "squircle" | "cut" | "notch" | "scoop";
  /** Undefined for one size, which is a share of the shorter side. */
  isPair: boolean;
  across: number;
  down: number;
  /** Whether each is a share of a side, from 0 to 1, or px. */
  isShare: [across: boolean, down: boolean];
}

const plain = (size: number): Corner => ({
  kind: "round",
  isPair: false,
  across: size,
  down: size,
  isShare: [false, false],
});

const CORNER = /^(squircle|round|cut|notch|scoop) (\d+(?:\.\d+)?)(%?)(?: (\d+(?:\.\d+)?)(%?))?$/;

/** A corner as it is written, or undefined when it is none. */
function corner(one: unknown): Corner | undefined {
  const px = within(one, 0, 1000);
  if (px !== undefined) return plain(px);
  if (one === "square") return plain(0);
  const found = typeof one === "string" ? CORNER.exec(one) : null;
  if (!found) return undefined;
  const [, kind, size, unit, other, otherUnit] = found;
  const long = (number: string, unit: string) =>
    unit ? Math.min(Number(number), 100) / 100 : Math.min(Number(number), 1000);
  const across = long(size, unit);
  const isPair = other !== undefined;
  return {
    kind: kind as Corner["kind"],
    isPair,
    across,
    down: isPair ? long(other, otherUnit) : across,
    isShare: [unit !== "", (isPair ? otherUnit : unit) !== ""],
  };
}

/** The four corners from the top left, clockwise. Undefined when one of them is none. */
export function cornersOf({ corners }: Pick<Box, "corners">): Corner[] | undefined {
  const all = [corners ?? 0].flat().map(corner);
  if ((all.length !== 1 && all.length !== 4) || all.includes(undefined)) return undefined;
  const found = all as Corner[];
  return found.length === 1 ? [found[0], found[0], found[0], found[0]] : found;
}

/** The same corners round a box that is so many px larger on each side. */
export const grown = (corners: Corner[], by: number): Corner[] =>
  corners.map((one) => {
    const more = (size: number, isShare: boolean) => (isShare || size === 0 ? size : Math.max(size + by, 0));
    return { ...one, across: more(one.across, one.isShare[0]), down: more(one.down, one.isShare[1]) };
  });

/** Numbers that are the same each time for the same seed, from -1 to 1. */
export function wobbly(seed: number): () => number {
  let at = (Math.abs(Math.round(seed)) % 2_147_483_646) + 1;
  return () => {
    at = (at * 16_807) % 2_147_483_647;
    return (at / 2_147_483_647) * 2 - 1;
  };
}

/** How far a line drawn by hand goes before it wavers again, in px. */
const STROKE = 60;
/** Of a round corner, how far its curve pulls to the corner itself. */
const ROUND = 0.4477;
/** Lines that make up a squircle's corner. */
const STEPS = 12;

type Point = [x: number, y: number];
const at = (n: number) => String(Math.round(n * 100) / 100);
const put = (...points: Point[]) => points.map(([x, y]) => `${at(x)} ${at(y)}`).join(" ");

interface Drawn {
  /** So many px inside the edge. */
  inset?: number;
  /** How unsteadily it is drawn, from 0 to 3. */
  hand?: number;
  seed?: number;
  /** Where its top left is. */
  from?: Point;
}

/** What goes from the end of one side to the beginning of the next. `into` and `out` lead from the corner along those sides. */
function turn(kind: Corner["kind"], corner: Point, into: Point, out: Point): string {
  const [x, y] = corner;
  const between = (a: number, b: number): Point => [x + into[0] * a + out[0] * b, y + into[1] * a + out[1] * b];
  const end = between(0, 1);
  switch (kind) {
    case "round":
      return `C${put(between(ROUND, 0), between(0, ROUND), end)}`;
    case "squircle": {
      const points = Array.from({ length: STEPS }, (_, i) => {
        const angle = (((i + 1) / STEPS) * Math.PI) / 2;
        return between(1 - Math.sqrt(Math.sin(angle)), 1 - Math.sqrt(Math.cos(angle)));
      });
      return points.map((point) => `L${put(point)}`).join("");
    }
    case "cut":
      return `L${put(end)}`;
    case "notch":
      return `L${put(between(1, 1))}L${put(end)}`;
    default: {
      const [wide, high] = [Math.abs(into[0] + out[0]), Math.abs(into[1] + out[1])];
      return `A${at(wide)} ${at(high)} 0 0 0 ${put(end)}`;
    }
  }
}

/** A straight line, or one that wavers a little as a hand does. */
function side([x, y]: Point, [toX, toY]: Point, hand: number, next: () => number): string {
  if (hand === 0) return `L${put([toX, toY])}`;
  const count = Math.max(1, Math.round(Math.hypot(toX - x, toY - y) / STROKE));
  const on = (part: number, by: number): Point => [
    x + (toX - x) * part + next() * hand * by,
    y + (toY - y) * part + next() * hand * by,
  ];
  return Array.from({ length: count }, (_, i) => `Q${put(on((i + 0.5) / count, 1), on((i + 1) / count, 0.6))}`).join(
    "",
  );
}

/** The outline of a box of this size. */
export function outline({ width, height }: Size, corners: Corner[], drawn: Drawn = {}): string {
  const { inset = 0, hand = 0, seed = 7, from = [0, 0] } = drawn;
  const [w, h] = [Math.max(width - inset * 2, 0), Math.max(height - inset * 2, 0)];
  const [left, top] = [from[0] + inset, from[1] + inset];
  const next = wobbly(seed * 131 + Math.round(width) * 13 + Math.round(height));
  const size = ({ isPair, across, down, isShare }: Corner): [number, number] => {
    const shorter = Math.min(w, h);
    if (!isPair) {
      // Further in, a corner is smaller by as much.
      const px = isShare[0] ? across * shorter : Math.max(across - inset, 0);
      return [Math.min(px, shorter / 2), Math.min(px, shorter / 2)];
    }
    return [Math.min(isShare[0] ? across * w : across, w / 2), Math.min(isShare[1] ? down * h : down, h / 2)];
  };
  /** Each corner, and which way its two sides go from it: the one that comes in and the one that goes out. */
  const places: [corner: Point, into: Point, out: Point][] = [
    [
      [left, top],
      [0, 1],
      [1, 0],
    ],
    [
      [left + w, top],
      [-1, 0],
      [0, 1],
    ],
    [
      [left + w, top + h],
      [0, -1],
      [-1, 0],
    ],
    [
      [left, top + h],
      [1, 0],
      [0, -1],
    ],
  ];
  let [path, first, last]: [string, Point, Point | undefined] = ["", [0, 0], undefined];
  places.forEach(([corner, into, out], i) => {
    const [across, down] = size(corners[i]);
    const long = ([x, y]: Point): Point => [x * across, y * down];
    const [a, b] = [long(into), long(out)];
    const begin: Point = [corner[0] + a[0], corner[1] + a[1]];
    if (last) path += side(last, begin, hand, next);
    else {
      path = `M${put(begin)}`;
      first = begin;
    }
    if (across > 0 && down > 0) path += turn(corners[i].kind, corner, a, b);
    last = [corner[0] + b[0], corner[1] + b[1]];
  });
  return `${path}${last ? side(last, first, hand, next) : ""}Z`;
}
