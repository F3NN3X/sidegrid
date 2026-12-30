import { expect, it } from "vitest";
import { onward, stepped } from "./drag";

/** A thermostat from 5 to 35.2 that goes in half degrees. */
const heat = { low: 5, high: 35.2, step: 0.5, own: { from: 5, ends: [5, 35.2] }, near: 0.025, times: 1 };

it("a value with steps of its own goes on them, counted from its lowest, and to its highest too", () => {
  expect([21.2, 21.3, 5.1, 2].map((value) => stepped(value, heat))).toEqual([21, 21.5, 5, 5]);
  expect([35.05, 35.15, 40].map((value) => stepped(value, heat))).toEqual([35, 35.2, 35.2]);
  expect(stepped(7.6, { ...heat, low: 4.5, step: 1, own: { from: 4.5, ends: [] } })).toBe(7.5);
  // Without its own, nothing goes beyond a step but to the end.
  expect(stepped(35.15, { ...heat, own: undefined })).toBe(35);
});

it("a scale that begins or ends elsewhere doesn't move the steps", () => {
  const part = { ...heat, low: 18.3, high: 25.2 };
  expect([18.3, 10, 18.9, 25.2, 40].map((value) => stepped(value, part))).toEqual([18.5, 18.5, 19, 25, 25]);
  // Turned round, the source's lowest is the highest that is shown.
  const turned = { ...heat, low: -35.2, high: -5, own: { from: -5, ends: [-5, -35.2] } };
  expect([-21.3, -35.15, -5.1].map((value) => stepped(value, turned))).toEqual([-21.5, -35.2, -5]);
});

it("a key goes to the next step, from between two of them and from its highest", () => {
  const by = (value: number, steps: number) => stepped(onward(value, steps, heat), heat);
  expect([by(21, 1), by(21, -1), by(21.3, 1), by(21.3, -1), by(21.3, 2)]).toEqual([21.5, 20.5, 21.5, 21, 22]);
  expect([by(35, 1), by(35.2, 1), by(35.2, -1), by(5, -1)]).toEqual([35.2, 35.2, 35, 5]);
  // What a device says is never quite the number.
  expect([by(20.999999, 1), by(21.000002, -1)]).toEqual([21.5, 20.5]);
  const fine = { ...heat, step: 0.1 };
  expect(stepped(onward(21.299999237, 1, fine), fine)).toBe(21.4);
});
