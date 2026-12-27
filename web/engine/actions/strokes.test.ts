import { expect, test } from "vitest";
import { gestureOf, type Read, Strokes, tuningOf } from "./strokes";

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

/** Fingers that each go so far, in this many ms. `late`: how many ms the last one comes after the others. */
function gone(by: [number, number][], ms = 200, late = 0) {
  const [strokes, tuning] = [new Strokes(), tuningOf(undefined)];
  const at = (i: number) => (i === by.length - 1 ? late : 0);
  by.forEach((_, i) => void strokes.down(i, { x: 100 * i, y: 200 }, at(i), tuning, i === 0));
  let read: Read | undefined;
  by.forEach(([x, y], i) => {
    read = strokes.up(i, { x: 100 * i + x, y: 200 + y }, at(i) + ms, tuning, 1000) ?? read;
  });
  const gesture = read && gestureOf(read, tuning);
  return gesture && `${gesture.fingers} ${gesture.way}`;
}

test("fingers whose first one went elsewhere are nothing, and the next touch is one again", () => {
  const [strokes, tuning] = [new Strokes(), tuningOf(undefined)];
  const up = (ids: number[], isFirst: boolean) => {
    for (const id of ids) strokes.down(id, { x: 100 * id, y: 200 }, 0, tuning, isFirst && id === ids[0]);
    return ids.map((id) => strokes.up(id, { x: 100 * id, y: 90 }, 200, tuning, 1000)).at(-1);
  };
  expect(up([2, 3], false)).toBeUndefined();
  expect(up([4, 5], true)?.is).toBe("swipe");
});

test("several fingers are a gesture when all of them do the same, quickly and at once", () => {
  const [up, down, left, still]: [number, number][] = [
    [10, -90],
    [-5, 120],
    [-90, 8],
    [2, 1],
  ];
  expect(gone([up, up])).toBe("two up");
  expect(gone([down, down])).toBe("two down");
  expect(gone([left, left, left])).toBe("three left");
  expect(gone([down, down, down])).toBe("three down");
  expect(gone([still, still, still])).toBe("three tap");
  // One finger, or four, and two that turn the page or tap.
  for (const none of [[up], [up, up, up, up], [left, left], [still, still]]) expect(gone(none)).toBeUndefined();
  // Not the same way, one of them still, across, not far enough, too slow, and held.
  const near: [number, number] = [0, -40];
  const across: [number, number] = [70, -90];
  for (const none of [
    [up, down],
    [up, up, still],
    [across, across],
    [near, near],
  ])
    expect(gone(none)).toBeUndefined();
  expect(gone([up, up], 950)).toBeUndefined();
  expect(gone([still, still, still], 600)).toBeUndefined();
  // The first ones were gone before the last one came: those were taps.
  expect(gone([still, still, still], 60, 80)).toBeUndefined();
  expect(gone([still, still, still], 100, 80)).toBe("three tap");
});
