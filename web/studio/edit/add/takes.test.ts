import { expect, it, vi } from "vitest";
import type { Screen, Widget } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { Files } from "../../files/files.ts";
import { madeServer, madeStorage } from "../../files/made-up.ts";
import { Unsaved } from "../../files/unsaved.ts";
import type { Found } from "../../pick/value/found.ts";
import type { Editing } from "../editing.ts";
import { addCard } from "../place/changes.ts";
import { ofValue, putInto } from "./adding.ts";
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
// Good test, it found this: every Value widget was offered for pictures.
it("goes only into widgets that take such a value", () => {
  const taking = (one: Found) => Object.keys(widgets).filter((name) => takes(widgets[name], undefined, one));
  expect(taking(load)).toEqual(["numbers", "strip", "time-rings", "tracker", "value", "values"]);
  expect(taking(value("now", "time"))).toEqual(["numbers", "strip", "value", "values"]);
  expect(taking(value("media.cover", "picture"))).toEqual(["picture"]);
  expect(taking(value("drives", "list"))).toEqual([]);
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
