import { expect, test } from "vitest";
import type { Point } from "../../values/past";
import { columns, placing } from "./trend";

/** How high each column is, of 240 readings that are all the same but one. */
function topsOf(usual: number, one: number, isList: boolean) {
  const points = Array.from({ length: 240 }, (_, i): Point => [i, i === 101 ? one : usual]);
  const drawn = { points, from: 0, to: 240, isList };
  const all = columns(drawn, placing(drawn, { low: 0, high: 100 }, false)).matchAll(/V([\d.]+)/g);
  return [...all].map(([, y]) => y);
}

test("a peak in a list stays in a graph made of columns, and a dip in a history is seen", () => {
  const list = topsOf(10, 80, true);
  expect(list).toHaveLength(48);
  expect(list.filter((y) => y === "20.00")).toHaveLength(1);
  expect(new Set(list)).toEqual(new Set(["90.00", "20.00"]));
  // Five readings to a column: the one that dipped takes a fifth of the way down with it.
  expect(new Set(topsOf(60, 10, false))).toEqual(new Set(["40.00", "50.00"]));
});
