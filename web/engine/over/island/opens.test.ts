import { expect, test } from "vitest";
import type { WireIslandShow } from "../../../formats/types";
import { keyOf, met, NO_MARKS } from "./opens";

const alert = (id: string, since: number, waiting?: number): WireIslandShow => ({
  from: "alert",
  id,
  text: { template: "", values: [] },
  since,
  waiting,
});
const isMark = (known: typeof NO_MARKS, show: WireIslandShow) => met(known, show).marks.includes(keyOf(show));

test("an alert that is a mark opens again for one more, and is none for another that has its number", () => {
  const first = alert("1", 1000);
  const known = { ...met(NO_MARKS, first), marks: [keyOf(first)] };
  expect(isMark(known, first)).toBe(true);
  expect(isMark(known, alert("1", 1000, 1))).toBe(false);
  // The server was started again, and numbers them from the beginning.
  expect(isMark(known, alert("1", 2000))).toBe(false);

  // One that goes changes nothing, and the next that comes is one more again.
  const two = { ...met(NO_MARKS, alert("1", 1000, 1)), marks: [keyOf(first)] };
  expect(isMark(two, first)).toBe(true);
  expect(isMark(met(two, first), alert("1", 1000, 1))).toBe(false);
});
