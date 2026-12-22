import { expect, it, vi } from "vitest";
import types from "../../../../schemas/value.schema.json";
import type { Screen, Widget } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { Files } from "../../files/files.ts";
import { madeServer, madeStorage } from "../../files/made-up.ts";
import { Unsaved } from "../../files/unsaved.ts";
import type { Found } from "../../pick/value/found.ts";
import type { Editing } from "../editing.ts";
import { addCard } from "../place/changes.ts";
import { canBeOn, ofValue, putInto } from "./adding.ts";
import { takes } from "./takes.ts";

const FILES = import.meta.glob<Widget>("../../../../builtin/widgets/*/widget.json", { eager: true, import: "default" });
const widgets = Object.fromEntries(Object.entries(FILES).map(([path, widget]) => [path.split("/").at(-2), widget]));
const value = (id: string, type: Found["type"] = "number", more = {}): Found => ({
  id,
  type,
  label: id,
  from: "This PC",
  isAway: false,
  ...more,
});
const load = value("gpu.vram.load");
const settingsOf = (taken: ReturnType<typeof takes>) => (taken && "settings" in taken ? taken.settings : taken);

it("goes only into widgets that take such a value", () => {
  const taking = (one: Found) => Object.keys(widgets).filter((name) => takes(widgets[name], undefined, one));
  expect(taking(load)).toEqual(["numbers", "strip", "time-rings", "tracker", "value", "values"]);
  expect(taking(value("now", "time"))).toEqual(["numbers", "strip", "value", "values"]);
  expect(taking(value("media.cover", "picture"))).toEqual(["picture"]);
  expect(taking(value("drives", "list"))).toEqual([]);
});

it("is offered for the page only when the widget for it shows it", () => {
  const all = new Map(Object.entries(widgets).map(([name, doc]) => [`sidegrid/${name}`, { name, files: [], doc }]));
  const edit = { around: { widgets: all } as unknown as Around };
  const offered = types.properties.type.enum.filter((type) => {
    const one = value("made.up", type as Found["type"]);
    if (!canBeOn(edit, one)) return false;
    expect(JSON.stringify(ofValue(edit, one).settings), type).toContain("made.up");
    return true;
  });
  expect(offered).toEqual(["number", "text", "word", "bool", "time", "picture"]);
});

it("goes to the end of a list, once, and as long as that has room", () => {
  const [first, ...rest] = ["cpu.temp", "gpu.temp", "mem.load", "net.down"];
  const next = settingsOf(takes(widgets.values, undefined, load));
  expect(next).toEqual({ values: [first, ...rest, load.id] });
  expect(takes(widgets.values, next as Record<string, unknown>, load)).toEqual({ why: "It shows this value already" });
  const full = { tracks: Array.from({ length: 12 }, (_, i) => ({ value: `made.up-${i}` })) };
  expect(takes(widgets.tracker, full, load)).toEqual({ why: "It has as many values as it can" });
  // Its name isn't written: another value can come in its place.
  const drive = value("drives.c.temp", "number", { label: "Disk C, temperature" });
  expect(settingsOf(takes(widgets.tracker, { tracks: [] }, drive))).toEqual({ tracks: [{ value: "drives.c.temp" }] });
});

it("takes the place of the one value there is, and the name that was for that goes", () => {
  const taken = takes(widgets.value, { value: "gpu.temp", name: "My card", style: "gauge" }, load);
  expect(taken).toEqual({ settings: { value: load.id, style: "gauge" }, has: "gpu.temp" });
  // A place that is empty comes first.
  expect(settingsOf(takes(widgets["time-rings"], undefined, load))).toEqual({ value: load.id });
});

it("is one step to undo each time, and then all is as it was", async () => {
  const server = madeServer();
  const at = (id: string, x: number, settings?: object) => ({
    id,
    widget: `sidegrid/${id}`,
    at: [x, 0, 2, 2],
    ...(settings && { settings }),
  });
  const cards = [at("value", 0, { value: "gpu.temp", name: "My card" }), at("values", 2)];
  const screen = { title: "Desk", grid: { columns: 8, rows: 4 }, pages: [{ id: "one", title: "First", cards }] };
  server.doc = JSON.parse(JSON.stringify(screen)) as Screen;
  const doc = new Files(server, new Unsaved(madeStorage(), undefined)).open("screens", "desk");
  await vi.waitFor(() => expect(doc.state().is).toBe("saved"));
  const all = new Map(
    Object.entries(widgets).map(([name, one]) => [`sidegrid/${name}`, { name, files: [], doc: one }]),
  );
  const edit = { around: { widgets: all, connections: [] } as unknown as Around } as Editing;

  const before = [doc.state().doc];
  const { widget, settings } = ofValue(edit, load);
  for (const change of [
    putInto(edit, "value", load),
    putInto(edit, "values", load),
    addCard("one", { widget, settings, at: [4, 0, 2, 2] }),
    // In the place of another card, which is gone then.
    addCard("one", { widget, settings, at: [2, 0, 2, 2], instead: "values" }),
  ]) {
    doc.change(change);
    before.push(doc.state().doc);
  }
  expect(new Set(before.map((one) => JSON.stringify(one))).size).toBe(5);
  expect(doc.state().doc?.pages[0].cards.map(({ settings }) => settings)).toEqual([
    { value: load.id },
    settings,
    settings,
  ]);
  for (const was of before.reverse().slice(1)) {
    doc.undo();
    expect(doc.state().doc).toEqual(was);
  }
  expect(doc.state()).toMatchObject({ doc: screen, canUndo: false });
});
