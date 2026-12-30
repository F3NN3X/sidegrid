import { expect, test, vi } from "vitest";
import type { Display } from "../../../formats/types.ts";
import type { Monitor } from "../../pick/display/window.ts";

// The studio's own things listen on it, and a test has none.
vi.stubGlobal("window", new EventTarget());
vi.stubGlobal("location", { port: "" });
const { insteadOf, together } = await import("./instead.ts");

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
