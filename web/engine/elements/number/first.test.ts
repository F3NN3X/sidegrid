import { expect, it } from "vitest";
import { firstOf } from "./first";

const MINUTE = 60_000;
const [from, to] = [100 * MINUTE, 110 * MINUTE];

it("compares only with what was read so long ago", () => {
  const now = [to, 90] as const;
  expect(firstOf([[from - 1000, 40], [from + 1000, 41], [...now]], from, to)).toBe(40);
  expect(firstOf([[from + 20_000, 40], [...now]], from, to)).toBe(40);
  // One minute of history isn't ten.
  expect(firstOf([[to - MINUTE, 40], [...now]], from, to)).toBeNull();
  // Nor is what came after a gap.
  expect(firstOf([[from - 1000, null], [from + 4 * MINUTE, 40], [...now]], from, to)).toBeNull();
  expect(firstOf([], from, to)).toBeNull();
});
