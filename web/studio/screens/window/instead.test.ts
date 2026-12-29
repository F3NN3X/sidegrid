import { expect, test, vi } from "vitest";
import type { Display } from "../../../formats/types.ts";
import type { Monitor } from "../../pick/display/window.ts";
import type { Seen } from "./instead.ts";

// The studio's own things listen on it, and a test has none.
vi.stubGlobal("window", new EventTarget());
vi.stubGlobal("location", { port: "" });
const { insteadOf, isLong, pairOf, seenAt, together, withOver } = await import("./instead.ts");

const monitor = (path: string, more?: Partial<Monitor>): Monitor => ({
  ...{ title: "Example", path, main: false, shared: false, width: 1920, height: 550 },
  ...more,
});
const display = (id: string, path: string): Display => ({ id, title: id, kind: "window", monitor: "Example", path });
const MAIN = monitor("main", { main: true });
const [OLD, NEW] = [monitor("Old"), monitor("New")];
const desk = display("desk", "OLD");

test("only a new monitor that nobody has can be in the place of one that is gone", () => {
  expect(insteadOf([desk], [MAIN, NEW], [])).toEqual([{ own: desk, monitor: NEW }]);
  for (const now of [
    [MAIN, OLD, NEW],
    [MAIN],
    [MAIN, NEW, monitor("third")],
    [MAIN, { ...NEW, shared: true }],
    [MAIN, { ...NEW, path: "" }],
  ])
    expect(insteadOf([desk], now, [])).toEqual([]);
  expect(insteadOf([desk, display("side", "new")], [MAIN, NEW], [])).toEqual([]);
});

test("a monitor that was on beside it, or that the user said no to, is never asked about", () => {
  const beside = together([desk], [MAIN, OLD, NEW]);
  expect(beside).toEqual(["old|main", "old|new"]);
  expect(insteadOf([desk], [MAIN, NEW], beside)).toEqual([]);
  expect(together([desk], [MAIN, NEW])).toEqual([]);
  // A third one is new to it.
  expect(insteadOf([desk], [MAIN, NEW, monitor("third")], beside)).toMatchObject([{ monitor: { path: "third" } }]);
});

test("what the user is told stays when the monitors are others by then, until it can be asked again", () => {
  const over = { own: desk, monitor: NEW, isOver: true } as const;
  expect(withOver([], [over])).toEqual([over]);
  const again = { own: desk, monitor: NEW };
  expect(withOver([again], [over])).toEqual([again]);
});

test("it has to be so for a minute that somebody looked at", () => {
  const pair = pairOf({ own: desk, monitor: NEW });
  const after = (times: number[], seen: Seen = new Map()) =>
    isLong(
      times.reduce((all, now) => seenAt(all, [pair], now * 1000), seen),
      pair,
    );
  const minute = Array.from({ length: 21 }, (_, i) => 100 + i * 3);
  expect(after(minute)).toBe(true);
  expect(after(minute.slice(1))).toBe(false);
  expect(after([100, 160])).toBe(false);
  // It was on again in between.
  const half = minute.slice(0, 10).reduce((all, now) => seenAt(all, [pair], now * 1000), new Map() as Seen);
  expect(after(minute.slice(11), seenAt(half, [], 130_000))).toBe(false);
});
