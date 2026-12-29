import { expect, it } from "vitest";
import { Wheel } from "./wheel";

/** The steps of these px, one event for each picture of a screen. `told`: with what Chrome says of a touchpad beside them. */
const stepsOf = (all: number[], told: boolean, every = 16) => {
  const wheel = new Wheel();
  return all.reduce((sum, deltaY, i) => {
    const more = told ? { wheelDeltaY: deltaY * -3 } : {};
    return sum + wheel.steps({ deltaY, deltaMode: 0, timeStamp: 1000 + i * every, ...more });
  }, 0);
};

it("makes few steps of a flick on a touchpad, however large its events are", () => {
  const flick = [60, 90, 120, 160, 160, 140, 120, 110, 100, 90, 80, 75, 70, 65, 60, 55];
  for (const told of [true, false]) {
    expect(stepsOf(flick, told)).toBeGreaterThan(0);
    expect(stepsOf(flick, told)).toBeLessThanOrEqual(2);
  }
});

it("counts every notch of a wheel that is turned fast", () => {
  const wheel = new Wheel();
  const notch = (i: number) => wheel.steps({ deltaY: 100, deltaMode: 0, timeStamp: i * 20, wheelDeltaY: -120 });
  expect([0, 1, 2, 3].map(notch)).toEqual([1, 1, 1, 1]);
});
