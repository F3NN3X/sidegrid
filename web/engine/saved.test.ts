// Cards that were saved before a widget had these settings: without them each part is there as it was.
import { expect, it } from "vitest";
import mix from "../../builtin/widgets/mix/widget.json";
import playing from "../../builtin/widgets/now-playing/widget.json";
import sound from "../../builtin/widgets/one-sound/widget.json";
import volumes from "../../builtin/widgets/volumes/widget.json";
import type { Condition } from "../formats/types";
import { holds } from "./logic/condition";

type Part = Record<string, unknown> & { if?: Condition };
interface Widget {
  settings: { id: string; default?: unknown }[];
  view: unknown;
  layouts: unknown;
}

/** The parts that are there when nothing was chosen but this, and all that is asked for of the PC is known. */
function partsOf({ settings, view, layouts }: Widget, chosen: Record<string, unknown> = {}): Part[] {
  const set = new Map(settings.map((one) => [`set.${one.id}`, chosen[one.id] ?? one.default]));
  const get = (name: string) => (name.startsWith("set.") ? set.get(name) : true);
  const walk = (part: unknown): Part[] => {
    if (Array.isArray(part)) return part.flatMap(walk);
    if (part === null || typeof part !== "object") return [];
    const own = part as Part;
    if (own.if && !holds(own.if, get)) return [];
    return [own, ...[own.col, own.row, own.as].flatMap(walk)];
  };
  return [view, ...Object.values(layouts as object)].flatMap(walk);
}
const has = (parts: Part[], key: string, value?: unknown) =>
  parts.filter((part) => (value === undefined ? key in part : part[key] === value)).length;

it("a mixer that was saved without them has its faders, and the volume that is set", () => {
  for (const widget of [mix, volumes, sound] as Widget[]) {
    const parts = partsOf(widget);
    expect(has(parts, "do")).toBeGreaterThan(0);
    expect(has(parts, "live")).toBe(0);
  }
  const without = partsOf(mix as Widget, { faders: false, says: "now" });
  expect(has(without, "do")).toBe(0);
  expect(has(without, "live")).toBeGreaterThan(0);
});

it("a player that was saved without it has its bar, and its times also where the bar under the sound was turned off", () => {
  const widget = playing as Widget;
  expect(has(partsOf(widget), "bar")).toBeGreaterThan(0);
  const off = partsOf(widget, { progress: "sound", timeline: false });
  expect(has(off, "text", "{media.position}")).toBeGreaterThan(0);
  const none = partsOf(widget, { progress: "sound", track: false });
  expect([has(none, "bar"), has(none, "text", "{media.position}")]).toEqual([0, 0]);
  expect(has(none, "spectrum")).toBeGreaterThan(0);
});
