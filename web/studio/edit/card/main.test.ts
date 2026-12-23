// What "Warn me" at a card is about, for every widget that comes with Sidegrid: a value that the server knows by that name.
import { expect, it, vi } from "vitest";
import { Known } from "../../../engine/values/known.ts";
import { Names } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Card, Widget } from "../../../formats/types.ts";

vi.stubGlobal("window", new EventTarget());
const { mainOf } = await import("./main.ts");

const load = <T>(files: Record<string, T>) =>
  Object.entries(files).map(([path, doc]): [string, T] => [path.split("/").at(-2) as string, doc]);
const WIDGETS = load(
  import.meta.glob<Widget>("../../../../builtin/widgets/*/widget.json", { eager: true, import: "default" }),
);
const SOURCES = load(
  import.meta.glob<{ values?: Record<string, Info> }>("../../../../builtin/sources/*/source.json", {
    eager: true,
    import: "default",
  }),
);
const values = new Map(SOURCES.flatMap(([, { values = {} }]) => Object.entries(values)));
const known = new Known(values, [...values.keys()]);
/** Nothing has come yet, but for which processor and graphics card do the work. */
const NOW: Record<string, unknown> = { "cpu.id": "cpu-1", "gpu.id": "gpu-1" };
const look = { live: (name) => NOW[name], own: () => {}, isOld: () => false, state: () => "ok", now: () => 0 } as Look;

function mainIn(widget: Widget, settings?: Card["settings"], layout?: string) {
  const card = { id: "one", widget: "sidegrid/one", at: [0, 0, 4, 4], settings, layout } as unknown as Card;
  const names = Names.of(card, widget, known, new Map(Object.entries(widget.my ?? {})));
  return mainOf(card, widget, { left: 0, top: 0, width: 500, height: 400 }, names, look);
}

it.each(WIDGETS)("%s: what comes out is a value of its own", (_, widget) => {
  const { settings = [], layouts = {} } = widget;
  const chosen = settings.flatMap((one) =>
    one.type === "choice" && one.options ? one.options.map(({ value }) => ({ [one.id]: value })) : [],
  );
  const all = [
    mainIn(widget),
    ...Object.keys(layouts).map((name) => mainIn(widget, undefined, name)),
    ...chosen.map((set) => mainIn(widget, set as Card["settings"])),
  ];
  for (const name of all) if (name !== undefined) expect([...values.keys()]).toContain(name);
});

it("passes over a list, and follows a setting that chooses the value", () => {
  const of = Object.fromEntries(WIDGETS);
  expect(mainIn(of.temps)).toBeUndefined();
  expect(mainIn(of.cpu)).toBe("cpu.load");
  expect(mainIn(of.value, { value: "gpu.temp" } as Card["settings"])).toBe("gpu.temp");
  const view = { col: [{ repeat: "temps", each: { number: "item.temp" } }, { number: "mem.load" }] };
  expect(mainIn({ view } as unknown as Widget)).toBe("mem.load");
});
