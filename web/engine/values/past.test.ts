import { expect, it } from "vitest";
import type { WireHistory } from "../../formats/types";
import { Readings } from "./past";

const AT = 1_000_000_000;
const load = { name: "cpu.load", value: 5, times: 1, isOld: false };
const settled = () => new Promise((done) => setTimeout(done));

/** What the server kept: 100 for each of the last ten seconds. */
const kept = (to: number): WireHistory => {
  const points = Array.from({ length: 10 }, (_, i) => [to - (10 - i) * 1000, 90, 100, 110]);
  return { name: "cpu.load", from: to - 60_000, to, step: 1000, points, min: 90, mean: 100, max: 110 } as WireHistory;
};

/** Readings with a clock that stands, and a server that answers each question as `answers` says. */
function made(answers: (to: number) => WireHistory | undefined) {
  const asked: number[] = [];
  const clock = { now: AT };
  const ask = async () => {
    asked.push(clock.now);
    return answers(clock.now);
  };
  return {
    asked,
    clock,
    readings: new Readings(
      ask,
      () => clock.now,
      () => {},
    ),
  };
}

it("multiplies what was kept as the value itself is", async () => {
  const { readings } = made(kept);
  const scaled = { ...load, value: 0.005, times: 0.001 };
  readings.read(scaled, 1, AT);
  await settled();
  expect(readings.read(scaled, 1, AT).map(([, value]) => value)).toEqual([...Array(10).fill(0.1), 0.005]);
});

it("asks again after a failure, each time later, and after the PC slept, which leaves a gap", async () => {
  let isWell = false;
  const { readings, asked, clock } = made((to) => {
    if (!isWell) throw new Error("busy");
    return kept(to);
  });
  const run = async (seconds: number) => {
    for (let i = 0; i < seconds; i++) {
      readings.read(load, 1, clock.now);
      await settled();
      clock.now += 1000;
    }
  };
  await run(16);
  expect(asked.map((at) => (at - AT) / 1000)).toEqual([0, 2, 6, 14]);
  isWell = true;
  await run(20);
  expect(asked).toHaveLength(5);

  clock.now += 30_000;
  const across = readings.read(load, 1, clock.now);
  expect(asked).toHaveLength(6);
  expect(across.at(-2)?.[1]).toBeNull();
});

it("keeps no more points than a graph can show, however long it is", () => {
  const { readings } = made(() => undefined);
  let points = 0;
  // Two days, of a graph of one.
  for (let i = 0; i < 172_800; i += 5) points = readings.read(load, 1440, AT + i * 1000).length;
  expect(points).toBeGreaterThan(300);
  expect(points).toBeLessThanOrEqual(602);
});
