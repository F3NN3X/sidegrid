// A shared part shows what the part showed that it was made of, and goes back to that.
import { expect, it } from "vitest";
import { filledIn, type Pieces } from "../../../engine/piece.ts";
import type { PieceElement, Widget } from "../../../formats/types.ts";
import type { Spec } from "./parts.ts";
import { asNormal, asWidget, differing, sharedFrom, without, withoutTake, withTake } from "./shared.ts";

const isKnown = (name: string) => /^(cpu|gpu|drives|media)\b/.test(name);
const part = {
  col: [
    { text: "Load" },
    { text: "{cpu.temp} of {cpu.top:int}, {item.name}", state: { danger: "!set.calm" } },
    { gauge: "cpu.load", max: 100, label: "{set.name}" },
    { rings: ["cpu.load@max", "gpu.load"] },
    { symbol: "{item.icon}" },
    { repeat: "drives", as: { col: [{ text: "{item.name} in {up.name}" }, { bar: "item.used" }] } },
    { button: "Play", tap: { do: "media.play", with: { id: "{item.id}" } } },
  ],
  grow: 2,
  if: "set.shown",
} as unknown as Spec;
const found = differing(part, isKnown);
const all = "all" in found ? found.all : [];

it("finds what can differ, and what only this widget has", () => {
  expect(all.map(({ type, is, isFixed }) => `${type} ${is}${isFixed ? " !" : ""}`)).toEqual([
    "text Load",
    "value cpu.temp",
    "value cpu.top",
    "value item.name !",
    "value set.calm !",
    "value cpu.load",
    "value set.name !",
    "value gpu.load",
    "value item.icon !",
    "value drives",
    "value up.name !",
    "text Play",
    "value item.id !",
  ]);
});

it.each([
  ["everything", () => true],
  ["only what has to", ({ isFixed }: { isFixed: boolean }) => isFixed],
])("shows the same when %s may differ", (_, isPicked) => {
  const differs = all.filter(isPicked);
  const { piece, element } = sharedFrom(part, { title: "Tile", icon: "cpu", differs, isKnown });
  const widget = { format: 1, title: "W", view: element("tile") } as unknown as Widget;
  const { grow, if: shown, ...inner } = part as Record<string, unknown>;
  expect(filledIn(widget, { tile: piece }).view).toEqual({ col: [{ ...inner, grow }], grow, if: shown });
  expect(asNormal(widget.view as PieceElement, { tile: piece })).toEqual(part);
  expect(without(widget, "tile", { tile: piece }).view).toEqual(part);
  expect(without(widget, "other", { tile: piece })).toBe(widget);
});

it.each([
  [{ text: "{my.open}" }, "remembers"],
  [{ button: "Open", tap: { remember: { open: true } } }, "remembers"],
  [{ button: "Start", tap: { do: "this.start" } }, "command"],
  [{ col: [{ piece: "other" }] }, "shared part"],
  [{ col: [{ text: "Extra", id: "extra", optional: "Extra" }] }, "a card can hide it"],
  [{ repeat: "drives", as: { row: [{ bar: "item.used", id: "bar" }] } }, "a name of its own"],
])("says why %j can't be shared", (one, why) => {
  const said = differing(one as unknown as Spec, isKnown);
  expect("why" in said && said.why).toContain(why);
});

it("lets a part keep its own name, as that belongs to the place", () => {
  const one = { col: [{ text: "a" }], id: "one", optional: "One" } as unknown as Spec;
  expect(differing(one, isKnown)).toHaveProperty("all");
  const { piece, element } = sharedFrom(one, { title: "T", icon: undefined, differs: [], isKnown });
  expect(piece.view).toEqual({ col: [{ text: "a" }] });
  expect(element("t")).toMatchObject({ id: "one", optional: "One" });
});

it("keeps what the shared part has of its own when its place has another", () => {
  const view = { text: "a", if: "set.a", drop: 2, grow: 1 };
  const pieces = { p: { format: 1, title: "P", view } } as unknown as Pieces;
  const at = (own: object) => ({ piece: "p", ...own }) as unknown as PieceElement;
  const drawn = (own: object) => filledIn({ view: at(own) } as unknown as Widget, pieces).view;
  for (const own of [{ if: "set.b" }, { drop: 1 }, { grow: 3, id: "x" }]) {
    expect(asNormal(at(own), pieces)).toEqual({ col: [view], ...own });
    expect(asNormal(at(own), pieces)).toEqual(drawn(own));
  }
  expect(asNormal(at({ grow: 1, if: "set.a" }), pieces)).toEqual(view);
  expect(asNormal(at({ grow: 1, id: "x" }), pieces)).toEqual({ ...view, id: "x" });
});

it("never gives a new field what widgets say for one that was removed", () => {
  const before = asWidget({ format: 1, title: "T", view: { gauge: "cpu.load" } } as never);
  const next = withTake(before, "view", "gauge", "value", "Value", ["value", "value-2"])(before);
  expect(next).toMatchObject({ view: { gauge: "take.value-3" }, takes: [{ id: "value-3", title: "Value" }] });
});

it("lets a field differ, and puts back what it was", () => {
  const before = asWidget({ format: 1, title: "T", view: { gauge: "cpu.load", label: "CPU" } } as never);
  const value = withTake(before, "view", "gauge", "value", "Value")(before) as Widget;
  const both = withTake(value, "view", "label", "text", "Value")(value) as Widget;
  expect(both).toMatchObject({
    view: { gauge: "take.value", label: "{take.value-2}" },
    takes: [{ default: "cpu.load" }, { id: "value-2", title: "Value 2", default: "CPU" }],
  });
  const back = withoutTake(withoutTake(both, "value") as Widget, "value-2");
  expect(back).toEqual({ ...before, takes: [] });
});
