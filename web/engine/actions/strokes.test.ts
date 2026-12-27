import { expect, test } from "vitest";
import { Strokes, tuningOf } from "./strokes";

/** What two fingers are that come this many ms after each other and lie still. */
function twoAfter(ms: number, together?: number) {
  const [strokes, tuning, at] = [new Strokes(), tuningOf(together === undefined ? {} : { together }), { x: 5, y: 5 }];
  strokes.down(1, at, 0, tuning, true);
  const count = strokes.down(2, at, ms, tuning, false);
  strokes.up(1, at, ms + 50, tuning, 1000);
  strokes.up(2, at, ms + 50, tuning, 1000);
  return count;
}

test("fingers are one touch when they come as close in time as the display has it", () => {
  expect([twoAfter(120), twoAfter(121)]).toEqual([2, 1]);
  expect([twoAfter(300, 300), twoAfter(301, 300)]).toEqual([2, 1]);
  expect([twoAfter(0, 0), twoAfter(1, 0)]).toEqual([2, 1]);
});
