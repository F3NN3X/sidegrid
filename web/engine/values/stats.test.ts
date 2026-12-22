import { expect, it } from "vitest";
import type { WireHistory } from "../../formats/types";
import { Stats } from "./stats";

it("begins with what is read now when the server has no readings yet, and keeps up with it", async () => {
  let [now, kept] = [1000, undefined as WireHistory | undefined];
  let value = 40;
  const stats = new Stats(
    async () => kept,
    () => {},
  );
  const look = { live: () => undefined, own: () => {}, state: () => undefined, isOld: () => false, now: () => now };
  const both = () => [stats.get("cpu.load", value, "min", look), stats.get("cpu.load", value, "max", look)];
  both();
  await Promise.resolve();
  expect(both()).toEqual([40, 40]);
  value = 70;
  expect(both()).toEqual([40, 70]);
  value = 50;
  // It is asked for again, and there is still nothing.
  now += 300_000;
  both();
  await Promise.resolve();
  expect(both()).toEqual([40, 70]);
  kept = { min: 10, mean: 30, max: 60 } as WireHistory;
  now += 300_000;
  both();
  await Promise.resolve();
  expect(both()).toEqual([10, 60]);
});
