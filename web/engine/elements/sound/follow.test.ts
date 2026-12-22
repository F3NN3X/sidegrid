import { expect, test } from "vitest";
import { type Lately, PLAIN, shaped } from "../spectrum/shape";
import { Follower, type Moves } from "./follow";

const NOTHING: Moves = { rise: 0, fall: 0, hold: 0 };
const QUICK: Moves = { rise: 0.015, fall: 0.35, hold: 0 };

/** Tells it the level there is, and looks at it, every 10 ms until `end`. */
function follow(moves: Moves, told: [at: number, level: number][], end: number, isLoudness = true) {
  const one = new Follower(isLoudness);
  let next: number | undefined;
  let level = 0;
  for (let now = 0; now <= end; now += 10) {
    level = told.find(([at]) => at === now)?.[1] ?? level;
    one.tell(level, now);
    next = one.step(now, moves);
  }
  return { level: Number(one.level.toFixed(2)), mark: Number(one.mark.toFixed(2)), next };
}

/** One that isn't looked at while it rests, as on the page: it was there until the sound changed, not only when it was reached. */
test.each([
  [1000, { mark: 1, next: 1000 }],
  [1500, { mark: 1, next: 500 }],
  [2500, { mark: 0.75, next: 0 }],
])("a mark after a steady sound, %i ms on", (after, is) => {
  const one = new Follower(true);
  const moves = { ...NOTHING, hold: 1 };
  one.tell(1, 0);
  one.step(0, moves);
  one.tell(0, 9000);
  if (after > 1000) one.step(9000, moves);
  const next = one.step(8000 + after, moves);
  expect({ mark: Number(one.mark.toFixed(2)), next }).toEqual(is);
});

test("a boost goes on while the sound stays the same, and then rests", () => {
  const lately: Lately = { highest: 0 };
  const boost = { ...PLAIN, isBoosted: true };
  expect(shaped([80], boost, lately, 0)[0]).toBeCloseTo(0.9);
  let quiet = shaped([40], boost, lately, 5000)[0];
  expect(quiet).toBeCloseTo(0.45);
  let now = 5000;
  while (!lately.rests && now < 60_000) {
    now += 50;
    quiet = shaped([40], boost, lately, now)[0];
  }
  expect(now).toBeLessThan(30_000);
  expect(quiet).toBeCloseTo(0.9);
  expect(shaped([40], { ...PLAIN, gain: 2 }, lately, 0)[0]).toBeCloseTo(0.8);
});

const LOUD_THEN_SILENT: [number, number][] = [
  [0, 0],
  [1000, 1],
  [1100, 0],
];
test.each([
  // As it comes, and nothing to draw afterwards.
  ["instant, loud", NOTHING, 1050, { level: 1, mark: 1, next: undefined }],
  ["instant, silent", NOTHING, 1100, { level: 0, mark: 0, next: undefined }],
  // Up at once after a long rest, and down evenly: 0.35 s take about 8.7 of 60 dB.
  ["quick, just loud", QUICK, 1000, { level: 0, mark: 0, next: 0 }],
  ["quick, loud", QUICK, 1100, { level: 1, mark: 1, next: 0 }],
  ["quick, falling", QUICK, 1450, { level: 0.86, mark: 0.86, next: 0 }],
  ["quick, over", QUICK, 4000, { level: 0, mark: 0, next: undefined }],
  // The mark stays for its second without a frame, falls by half of the whole in the next, and then rests.
  ["a mark that stays", { ...NOTHING, hold: 1 }, 1600, { level: 0, mark: 1, next: 500 }],
  ["a mark that falls", { ...NOTHING, hold: 1 }, 3090, { level: 0, mark: 0.5, next: 0 }],
  ["a mark that drops", { ...NOTHING, hold: 1, drops: true }, 2100, { level: 0, mark: 0, next: undefined }],
  ["a mark that has fallen", { ...NOTHING, hold: 1 }, 5000, { level: 0, mark: 0, next: undefined }],
])("%s", (_, moves, end, is) => {
  expect(follow(moves, LOUD_THEN_SILENT, end)).toEqual(is);
});
