import { expect, it } from "vitest";
import { type Line, type Listed, linesOf } from "./lines.ts";

const value = (id: string, source: string, device?: string): Listed => ({
  ...{ id, source, label: id, type: "number", from: source.toUpperCase() },
  device,
});
const all = [value("now", "clock"), value("a1", "sensors", "A"), value("fps", "sensors"), value("a2", "sensors", "A")];
const said = (lines: Line[]) => lines.map((one) => (one.is === "group" ? `${one.title} ${one.count}` : one.id));

it("has a line for each source and each device, and leaves out what is folded", () => {
  const none = new Set<string>();
  expect(said(linesOf(all, false, none))).toEqual(["CLOCK 1", "now", "SENSORS 3", "fps", "A 2", "a1", "a2"]);
  expect(said(linesOf(all, false, new Set(["clock", "sensors/A"])))).toEqual(["CLOCK 1", "SENSORS 3", "fps", "A 2"]);
  expect(said(linesOf(all, false, new Set(["sensors"])))).toEqual(["CLOCK 1", "now", "SENSORS 3"]);
  // What is of one source needs no line for it.
  expect(said(linesOf(all.slice(1), true, none))).toEqual(["fps", "A 2", "a1", "a2"]);
});
