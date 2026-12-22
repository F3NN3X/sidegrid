import { expect, test } from "vitest";
import { type Cell, oddOf } from "./odd";

const card = (width: number, height: number, texts: number, isTooSmall = false): Cell => ({
  width,
  height,
  isTooSmall,
  cut: [],
  shows: new Map(texts ? [["text", texts]] : []),
});

test("a sweep finds what is odd against the nearest cards, in whatever order they are", () => {
  const usual: [number, number] = [150, 150];
  // Too small where a smaller one fits.
  expect(oddOf("p", [card(200, 200, 0, true), card(100, 100, 1)], usual)).toMatchObject([
    { what: "too small", at: ["200x200"], of: "100x100 has room" },
  ]);
  // The usual one is held to the next smaller and the next larger, though it shares no side with either.
  const grid = [card(200, 200, 2), card(100, 100, 2)];
  expect(oddOf("p", [...grid, card(150, 150, 3)], usual)).toMatchObject([{ what: "less", at: ["200x200"] }]);
  expect(oddOf("p", [card(150, 150, 1), ...grid], usual)).toMatchObject([{ what: "less", at: ["150x150"] }]);
  expect(oddOf("p", [...grid, card(150, 150, 2)], usual)).toEqual([]);
});
