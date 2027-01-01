import { expect, test } from "vitest";
import type { Point } from "../../values/past";
import { curve, places, type Spot } from "./smooth";

const five = { from: 0, to: 300_000 };
const x = (at: number) => at / 300;
const y = (value: number) => 100 - value;
/** A reading each second for five minutes. */
const each = (value: (second: number) => number) => Array.from({ length: 301 }, (_, i): Point => [i * 1000, value(i)]);

test("a smooth graph has few places, and a short peak is as high as it was", () => {
  const all = places(
    each((i) => (i === 101 ? 90 : 40 + (i % 3))),
    five,
    x,
    y,
  );
  expect(all.length).toBeLessThan(65);
  expect(all.filter(([, high]) => high === 10)).toEqual([[x(101_000), 10]]);
  // What only wavers is calm.
  // The last part has only just begun.
  const calm = all
    .slice(0, -1)
    .map(([, high]) => high)
    .filter((high) => high !== 10);
  expect(Math.max(...calm) - Math.min(...calm)).toBeLessThan(1);
});

test("the places stay where they are when a second has gone", () => {
  const wavers = (i: number) => 50 + 9 * Math.sin(i / 5);
  const later = places(each(wavers).slice(1), { from: 1000, to: 301_000 }, x, y);
  const before = places(each(wavers), five, x, y);
  expect(later.slice(1, -1)).toEqual(before.slice(1, -1));
});

test("a curve is never beyond the two places it is between", () => {
  const spots: Spot[] = [
    [0, 90],
    [10, 90],
    [20, 5],
    [30, 5],
    [70, 60],
    [80, 100],
  ];
  const numbers = (curve(spots).match(/-?[\d.]+/g) ?? []).map(Number).slice(2);
  for (let i = 1; i < spots.length; i++) {
    const [, out, , into] = numbers.slice((i - 1) * 6);
    const ends = [spots[i - 1][1], spots[i][1]];
    for (const high of [out, into]) {
      expect(high).toBeGreaterThanOrEqual(Math.min(...ends) - 0.01);
      expect(high).toBeLessThanOrEqual(Math.max(...ends) + 0.01);
    }
  }
});
