import { expect, test } from "vitest";
import { pressed } from "./middle.ts";

test("what was pressed stays in view, wherever the picture lay before", () => {
  const [room, tall] = [
    { width: 1920, height: 550 },
    { width: 300, height: 900 },
  ];
  // It is 1920 × 5760 there, and 550 of that are seen.
  const seen = ([, y]: [number, number]) => {
    const top = (y / 100) * (5760 - 550);
    return [top, top + 550];
  };
  for (const now of [0, 50, 90]) {
    const [top = 0] = seen([50, now]);
    const at = top + 0.95 * 550;
    const next = pressed([0.25, 0.95], room, tall, [50, now]);
    const [from = 0, to = 0] = seen(next);
    expect(next[0]).toBe(25);
    expect(at).toBeGreaterThan(from);
    expect(at).toBeLessThan(to);
  }
  expect(pressed([0.25, 0.95], room, tall, [50, 50])).toEqual([25, 54]);
});
