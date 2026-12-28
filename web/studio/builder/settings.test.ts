// A setting that goes, comes or changes: nothing of it is left, and all else is the same.
import { expect, it } from "vitest";
import schema from "../../../schemas/widget.schema.json";
import type { Setting, Widget, WireValue } from "../../formats/types.ts";
import { back, diff, put } from "../files/parts.ts";
import { fieldsOf } from "../pick/part/fields.ts";
import { ABOUT, fresh } from "../pick/part/fresh.ts";
import { isNot } from "../pick/part/move.ts";
import { fieldsIn, kindOf, partsOf } from "../pick/part/parts.ts";
import {
  changeSetting,
  newPreset,
  newSetting,
  settingOf,
  tie,
  usesOfField,
  withoutSetting,
} from "../pick/part/settings.ts";
import { onSeen } from "../pick/part/still.ts";
import { addArrangement, removeArrangement, whyFull } from "./layouts.ts";

const FILES = import.meta.glob<string>("../../../builtin/widgets/*/widget.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const SOURCES = import.meta.glob<{ values?: Record<string, object> }>("../../../builtin/sources/*/source.json", {
  eager: true,
  import: "default",
});
const widgets = Object.entries(FILES).map(([path, text]): [string, Widget] => [
  path.split("/").at(-2) as string,
  JSON.parse(text),
]);
const undone = (before: Widget, after: Widget) => JSON.stringify(put(back(diff(before, after)), after, true, true).doc);

it.each(widgets)("%s: a setting goes with all that reads it, or says what can't be without it", (_, widget) => {
  for (const { id } of widget.settings ?? []) {
    const gone = withoutSetting(widget, id);
    if (isNot(gone)) {
      expect(gone.why).toMatch(/can't be without it: \w/);
      continue;
    }
    expect(JSON.stringify(gone.widget)).not.toMatch(new RegExp(`\\bset\\.${id}(?![a-z0-9-])`));
    expect(undone(widget, gone.widget)).toBe(JSON.stringify(widget));
    // A part that says nothing of it is the same object.
    const left = new Set(partsOf(gone.widget).map(({ spec }) => spec));
    const others = partsOf(widget).filter(({ spec }) => !JSON.stringify(spec).includes(`set.${id}`));
    if (gone.parts === 0) expect(others.every(({ spec }) => left.has(spec))).toBe(true);
  }
});

it.each(widgets)("%s: a colour that only a setting gave goes with it", (_, widget) => {
  for (const { id } of widget.settings ?? []) {
    // One that isn't in the way of the others.
    const part = { text: "A", state: { danger: { value: `set.${id}`, is: "no such thing" } } };
    const gone = withoutSetting({ ...widget, view: part, layouts: undefined, pick: undefined } as Widget, id);
    if (!isNot(gone)) expect(gone.widget.view).toEqual({ text: "A" });
  }
});

/** What a card can have that a preset can't: options that are gone, and pictures of the user's. */
function own({ type, id, ...rest }: Setting): [string, unknown] {
  const fields = "fields" in rest ? (rest.fields as Setting[]) : [];
  if (type === "choice") return [id, "many" in rest && rest.many ? ["gone"] : "gone"];
  if (type === "picture" || type === "icon") return [id, "mine/cat.png"];
  return [id, type === "list" ? [Object.fromEntries(fields.map(own))] : "default" in rest ? rest.default : undefined];
}

it.each(widgets)("%s: a preset has nothing that can't be saved in one", (_, widget) => {
  const { settings = [] } = widget;
  const written = settings.filter((one) => one.type !== "choice" || one.options);
  const { title, settings: set } = newPreset(widget, Object.fromEntries(written.map(own)), "Long ".repeat(12));
  expect(title.length).toBeLessThanOrEqual(schema.properties.presets.items.properties.title.maxLength);
  // With nothing chosen there is nothing to put in one.
  expect(newPreset(widget, undefined, "A").settings).toEqual({});
  // An option of a list that is asked for then can't be told to be gone.
  const text = JSON.stringify(set, (key, value) =>
    settings.some(
      (one) => one.type === "list" && one.fields.some((f) => f.id === key && f.type === "choice" && !f.options),
    )
      ? undefined
      : value,
  );
  expect(text).not.toMatch(/gone|mine\//);
});

it.each(widgets)("%s: gets as many arrangements as a file can have, and no more", (_, widget) => {
  const { layouts, pick } = schema.properties;
  let now = widget.view ? widget : { ...widget, view: { text: "A" } as Widget["view"] };
  for (let i = 0; i < 40; i++)
    now = addArrangement(now, "view", `Another ${i}`, { below: { width: i + 1 } })?.widget ?? now;
  const [all, rules] = [Object.keys(now.layouts ?? {}).length, now.pick?.length ?? 0];
  expect(all === layouts.maxProperties || rules === pick.maxItems).toBe(true);
  expect(all).toBeLessThanOrEqual(layouts.maxProperties);
  expect(rules).toBeLessThanOrEqual(pick.maxItems);
  expect(whyFull(now)).toMatch(/Limit of/);
});

it("gives a new part in a list something that each one there has", () => {
  const known = Object.values(SOURCES).flatMap(({ values = {} }) =>
    Object.entries(values).map(([id, value]) => ({ type: "number", ...value, id }) as unknown as WireValue),
  );
  const lists = known.filter(({ type }) => type === "list");
  expect(lists.some(({ id }) => id === "game.spread")).toBe(true);
  for (const { fields } of lists)
    for (const kind of Object.keys(ABOUT)) {
      const made = fresh(kind, { known: lists, can: [], icon: "cpu", fields: fieldsIn(fields as never) });
      expect(JSON.stringify(made) ?? "").not.toMatch(/"item\.(from|key)"|"(of|by|at)":\[?"(from|key)"/);
    }
});

it("knows which parts say something by a field of a list setting", () => {
  const list = { repeat: "set.lines", as: { col: [{ text: "{item.name}" }, { number: "item.is" }] } };
  const other = { repeat: "drives", as: { stat: "item.name" } };
  const widget = { view: { col: [list, other, { gauge: "cpu.load" }] } } as unknown as Widget;
  expect(usesOfField(widget, "lines", "name")).toEqual(["Text"]);
  expect(usesOfField(widget, "lines", "is")).toEqual(["Value"]);
  expect(usesOfField(widget, "lines", "nam")).toEqual([]);
});

const settings = [
  { type: "switch", id: "graph", title: "Graph", default: false },
  { type: "text", id: "name", title: "Name", default: "My PC" },
  {
    type: "choice",
    id: "card",
    title: "Card",
    default: "a",
    options: [
      { value: "a", title: "A" },
      { value: "b", title: "B" },
    ],
  },
];
const widget = {
  ...{ format: 1, title: "One", icon: "cpu", settings },
  presets: [
    { id: "two", title: "Two", settings: { card: "b", graph: true } },
    { id: "one", title: "One", settings: { card: "b" } },
  ],
  view: {
    col: [
      { text: "{set.name} now" },
      { trend: "cpu.load", if: "set.graph" },
      { gauge: "gpus.{set.card}.load", max: 90, if: { all: ["!set.graph", "cpu.load"] } },
    ],
  },
} as unknown as Widget;

it("puts what it was at first where it was read, and takes along what was only there with it", () => {
  const without = (id: string) => withoutSetting(widget, id) as { widget: Widget; parts: number };
  expect(without("name").widget.view).toMatchObject({ col: [{ text: "My PC now" }, {}, {}] });
  const graph = without("graph");
  expect(graph.parts).toBe(1);
  expect(graph.widget.view).toEqual({
    col: [{ text: "{set.name} now" }, { gauge: "gpus.{set.card}.load", max: 90, if: "cpu.load" }],
  });
  const card = without("card");
  expect(card.widget.view).toMatchObject({ col: [{}, {}, { gauge: "gpus.a.load" }] });
  expect(card.widget.presets).toEqual([{ id: "two", title: "Two", settings: { graph: true } }]);
});

it("takes a setting away also when an arrangement is only for a rail", () => {
  const railed = {
    ...widget,
    layouts: { low: { text: "{cpu.load}" } },
    pick: [{ rail: "across", use: "low" }],
  } as Widget;
  expect(withoutSetting(railed, "name")).toMatchObject({ widget: { pick: [{ rail: "across", use: "low" }] } });
});

it("keeps a setting right when what it can be is another, and its presets with it", () => {
  const next = changeSetting(
    widget,
    "card",
    (now) =>
      ({
        ...now,
        options: [
          { value: "b", title: "B" },
          { value: "c", title: "C" },
        ],
      }) as typeof now,
  );
  expect(next?.settings?.[2]).toMatchObject({ default: "b" });
  expect(
    changeSetting(
      next as Widget,
      "card",
      (now) =>
        ({
          ...now,
          options: [
            { value: "c", title: "C" },
            { value: "d", title: "D" },
          ],
        }) as typeof now,
    )?.presets,
  ).toEqual([
    { id: "two", title: "Two", settings: { graph: true } },
    { id: "one", title: "One", settings: {} },
  ]);
  const made = newSetting("number", widget.settings ?? [], { default: 5, max: 10 }, "Name");
  expect(made).toMatchObject({ id: "name-2", title: "Name 2", default: 5 });
  expect(newPreset(widget, { graph: true, gone: 1 }, "Two")).toEqual({
    id: "two-2",
    title: "Two",
    settings: { graph: true },
  });
});

it("lets a card choose a field, which is what it was until then", () => {
  const at = "view/col/2";
  const spec = partsOf(widget).find((part) => part.at === at)?.spec as never;
  const field = fieldsOf(kindOf(spec), spec)
    .flatMap(({ fields }) => fields)
    .find(({ key }) => key === "max");
  const tied = tie(widget, spec, field as never, "Top");
  expect(tied?.settings.at(-1)).toEqual({ type: "number", id: "top", title: "Top", default: 90 });
  expect(tied?.spec).toMatchObject({ max: "set.top" });
  expect(settingOf("{set.top}")).toBe("top");
  const next = { ...onSeen(widget, at, () => tied?.spec)(widget), settings: tied?.settings } as Widget;
  // And back again it is the same widget.
  expect((withoutSetting(next, "top") as { widget: Widget }).widget).toEqual(widget);
});

it("puts an arrangement where it is used, and takes it away with that", () => {
  const first = addArrangement(widget, "view", "Small", { below: { width: 300 } });
  const second = addArrangement(first?.widget as Widget, "small", "Small", { below: { width: 200 } });
  const third = addArrangement(second?.widget as Widget, "view", "Low", { below: { width: 400, height: 90 } });
  expect(third?.widget.pick?.map(({ use }) => use)).toEqual(["small-2", "small", "low"]);
  expect(third?.widget.layouts?.low).toEqual(widget.view);
  const gone = ["low", "small", "small-2"].reduce(removeArrangement, third?.widget as Widget);
  expect(gone).toEqual(widget);
});
