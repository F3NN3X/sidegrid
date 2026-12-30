import { expect, it } from "vitest";
import { onward, stepped } from "./drag";

/** A thermostat from 5 to 35.2 that goes in half degrees. */
const heat = { low: 5, high: 35.2, step: 0.5, isOwn: true, near: 0.025, times: 1 };

it("a value with steps of its own goes on them, counted from its lowest, and to its highest too", () => {
  expect([21.2, 21.3, 5.1, 2].map((value) => stepped(value, heat))).toEqual([21, 21.5, 5, 5]);
  expect([35.05, 35.15, 40].map((value) => stepped(value, heat))).toEqual([35, 35.2, 35.2]);
  expect(stepped(7.6, { ...heat, low: 4.5, step: 1 })).toBe(7.5);
  // Without its own, nothing goes beyond a step but to the end.
  expect(stepped(35.15, { ...heat, isOwn: undefined })).toBe(35);
});

it("a key goes to the next step, from between two of them and from its highest", () => {
  const by = (value: number, steps: number) => stepped(onward(value, steps, heat), heat);
  expect([by(21, 1), by(21, -1), by(21.3, 1), by(21.3, -1), by(21.3, 2)]).toEqual([21.5, 20.5, 21.5, 21, 22]);
  expect([by(35, 1), by(35.2, 1), by(35.2, -1), by(5, -1)]).toEqual([35.2, 35.2, 35, 5]);
  // 0.3 / 0.1 is a little less than 3 for a computer.
  const fine = { ...heat, low: 0, high: 1, step: 0.1 };
  expect(stepped(onward(0.3, 1, fine), fine)).toBe(0.4);
});
