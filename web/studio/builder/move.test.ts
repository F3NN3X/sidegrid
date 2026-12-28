// Nothing is lost when parts come, go and move: in every widget there is, all other parts are the same, and undo gives the file back.
import { expect, it } from "vitest";
import type { Screen, Widget } from "../../formats/types.ts";
import { back, diff, put } from "../files/parts.ts";
import { fitted, losing, onCards } from "../pick/part/lost.ts";
import {
  add,
  copy,
  type Goal,
  goalOf,
  isBox,
  isNot,
  move,
  type Placed,
  remove,
  type Side,
  whyNot,
} from "../pick/part/move.ts";
import { partAt, partsOf, type Spec } from "../pick/part/parts.ts";

const FILES = import.meta.glob<string>("../../../builtin/widgets/*/widget.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const widgets = Object.entries(FILES)
  .map(([path, text]): [string, Widget] => [path.split("/").at(-2) as string, JSON.parse(text)])
  .filter(([, { script }]) => !script);
const SIDES: Side[] = ["before", "after", "above", "below", "left", "right", "in"];

/** The same row of numbers each time. */
function dice(seed: number) {
  let now = seed;
  return (below: number) => {
    now = (now * 48271) % 2147483647;
    return now % below;
  };
}
const undone = (before: Widget, after: Widget) => JSON.stringify(put(back(diff(before, after)), after, true).doc);
/** All that isn't a row or a column, as it stands, by what is in it. */
const things = (widget: Widget) => partsOf(widget).flatMap(({ spec }) => (isBox(spec) ? [] : [JSON.stringify(spec)]));
/** Those of the first without the second, each as often as it is there. */
function less(all: readonly string[], some: readonly string[]): string[] {
  const left = [...some];
  return all.filter((one) => !left.includes(one) || !left.splice(left.indexOf(one), 1));
}

it.each(widgets)("%s: parts move, go and are copied, and nothing else is another", (name, first) => {
  const roll = dice(name.length * 7919 + 1);
  let widget = first;
  let done = 0;
  for (let i = 0; i < 60; i++) {
    const parts = partsOf(widget);
    const [part, to] = [parts[roll(parts.length)], parts[roll(parts.length)]];
    if (!part || !to) continue;
    const goal: Goal = { at: to.at, side: SIDES[roll(SIDES.length)] as Side };
    const what = roll(4);
    const next =
      what === 0 ? remove(widget, part.at) : what === 1 ? copy(widget, part.at) : move(widget, part.at, goal);
    if (isNot(next)) continue;
    done++;
    expect(undone(widget, next.widget)).toBe(JSON.stringify(widget));
    const { view: _a, layouts: _b, details: _c, ...rest } = widget;
    expect(next.widget).toMatchObject(rest);
    // No row or column is ever left empty: such a file can't be saved.
    for (const { spec } of partsOf(next.widget))
      if (isBox(spec)) expect(((spec.col ?? spec.row) as unknown[]).length).toBeGreaterThan(0);
    const [before, after] = [things(widget), things(next.widget)];
    // What a list or a ring has in it is told with it, so those round the part are others too.
    const round = parts.filter(
      ({ at, spec }) => !isBox(spec) && [part.at, to.at].some((one) => one.startsWith(`${at}/`)),
    );
    if (what === 2 || what === 3) {
      expect(JSON.stringify(partAt(next.widget, next.at)?.spec)).toBe(JSON.stringify(part.spec));
      expect(less(before, after).length).toBeLessThanOrEqual(round.length);
    }
    if (what === 1) expect(less(before, after).length).toBeLessThanOrEqual(round.length);
    if (what === 0) {
      const own = things({ ...widget, view: part.spec, layouts: undefined, details: undefined } as Widget);
      expect(less(less(before, after), own).length).toBeLessThanOrEqual(round.length);
    }
    widget = next.widget;
  }
  expect(done).toBeGreaterThan(0);
});

const [a, b, c] = [{ text: "A", grow: 2 }, { text: "B" }, { gauge: "cpu.load", made: { up: [1] } }];
const of = (view: object, more: object = {}) =>
  ({ format: 1, title: "One", icon: "cpu", view, ...more }) as unknown as Widget;
const viewOf = (placed: Placed | { why: string }) => (isNot(placed) ? placed.why : placed.widget.view);

it("makes a row or a column where there is none, and takes what is left empty along", () => {
  const widget = of({ col: [a, { row: [b, c] }] });
  expect(viewOf(move(widget, "view/col/1/row/1", { at: "view/col/0", side: "right" }))).toEqual({
    col: [{ row: [a, c], gap: 8, grow: 2 }, { row: [b] }],
  });
  expect(
    viewOf(move(of({ col: [a, { row: [b] }] }), "view/col/1/row/0", { at: "view/col/0", side: "before" })),
  ).toEqual({
    col: [b, a],
  });
  expect(viewOf(remove(of({ col: [a, { row: [{ col: [b] }] }] }), "view/col/1/row/0/col/0"))).toEqual({ col: [a] });
  expect(viewOf(add(of(c), { at: "view", side: "left" }, b as Spec))).toEqual({ row: [b, c], gap: 8 });
  expect(viewOf(add(of({ rings: ["a.b"] }), { at: "view", side: "in" }, b as Spec))).toEqual({
    rings: ["a.b"],
    middle: b,
  });
  expect(remove(of({ col: [a] }), "view/col/0")).toHaveProperty("why");
  expect(remove(widget, "view")).toHaveProperty("why");
  // A list with nothing for each one is none, and so is a column of a table.
  expect(viewOf(remove(of({ col: [a, { repeat: "drives", as: b }] }), "view/col/1/as"))).toEqual({ col: [a] });
  const table = { table: "drives", columns: [{ cell: a }, { cell: b, head: "B" }] };
  expect(viewOf(remove(of(table), "view/columns/1/cell"))).toEqual({ table: "drives", columns: [{ cell: a }] });
});

it("keeps what is about each one of a list in that list, and each arrangement by itself", () => {
  const each = {
    repeat: "drives",
    as: { col: [{ number: "item.temp" }, b, { repeat: "fans", as: { text: "{item.name}" } }] },
  };
  const widget = of({ col: [a, each] }, { layouts: { small: b } });
  const out = { at: "view/col/0", side: "after" } as const;
  expect(whyNot(widget, "view/col/1/as/col/0", out)).toMatch(/list fields/);
  expect(whyNot(widget, "view/col/1/as/col/1", out)).toBeUndefined();
  expect(whyNot(widget, "view/col/1/as/col/2", out)).toBeUndefined();
  expect(whyNot(widget, "view/col/0", { at: "layouts/small", side: "after" })).toBeDefined();
  expect(whyNot(widget, "view/col/1", { at: "view/col/1/as/col/1", side: "after" })).toBeDefined();
});

it("gives a copy names of its own, and leaves what it does as it is", () => {
  const key = { button: "Go", id: "go", optional: "Go", tap: { do: "a.b", with: { id: "go", text: "T" } } };
  expect(viewOf(copy(of({ col: [key, { ...b, id: "go-2" }] }), "view/col/0"))).toEqual({
    col: [key, { ...key, id: "go-3", optional: "Go 2" }, { ...b, id: "go-2" }],
  });
});

it("goes one place on with a key, into what is beside it and out of what it is in", () => {
  const widget = of({ col: [a, { row: [b, c] }] });
  const step = (at: string, to: Parameters<typeof goalOf>[2]) => {
    const goal = goalOf(widget, at, to);
    return isNot(goal) ? goal.why : viewOf(move(widget, at, goal));
  };
  expect(step("view/col/0", "later")).toEqual({ col: [{ row: [b, c] }, a] });
  expect(step("view/col/0", "earlier")).toMatch(/first already/);
  expect(step("view/col/0", "into")).toEqual({ col: [{ row: [b, c, a] }] });
  expect(step("view/col/1/row/0", "earlier")).toEqual({ col: [a, b, { row: [c] }] });
  expect(step("view/col/1/row/1", "out")).toEqual({ col: [a, { row: [b] }, c] });
  expect(step("view/col/1/row/1", "into")).toEqual({ col: [a, { row: [{ col: [b, c], gap: 8 }] }] });
});

it("undoes a move whole or not at all when somebody else changed one of the two places", () => {
  // Each one here has an id, so the two rows are told apart.
  const [x, y, z] = [{ text: "X" }, { text: "Y" }, { text: "Z" }];
  const rows = (one: object[], two: object[]) =>
    of({
      col: [
        { id: "one", row: one },
        { id: "two", row: two },
      ],
    });
  const [before, after] = [rows([x, y], [z]), rows([y], [z, x])];
  const other = rows([{ text: "Other" }], [z, x]);
  const taken = put(back(diff(before, after)), other, true, true);
  expect(taken.doc).toEqual(other);
  expect(taken.hasOthers).toBe(true);
});

it("knows what a card loses with a change, and takes no more than that off it", () => {
  const settings = [
    {
      type: "choice",
      id: "look",
      title: "Look",
      default: "a",
      options: [
        { value: "a", title: "A" },
        { value: "b", title: "B" },
      ],
    },
    { type: "number", id: "top", title: "Top", default: 10, max: 100 },
  ];
  const before = of({ col: [{ ...a, id: "a", optional: "A" }, b] }, { settings, layouts: { small: b } });
  const card = {
    id: "one",
    widget: "mine/one",
    at: [0, 0, 1, 1],
    settings: { look: "b", top: 90 },
    hide: ["a"],
    layout: "small",
  };
  const screen = { title: "Desk", pages: [{ id: "p", title: "Main", cards: [card] }] } as unknown as Screen;
  const around = { screens: new Map([["mine/desk", { name: "mine/desk", doc: screen }]]) } as never;
  const lost = (after: Widget) => losing(around, "mine/one", before, after);
  expect(lost({ ...before, title: "Two" })).toEqual([]);
  expect(lost({ ...before, layouts: undefined })).toEqual([{ id: "desk", title: "Desk", pages: ["Main"] }]);
  const less = { ...before, settings: [settings[0], { ...settings[1], max: 50 }], view: b } as unknown as Widget;
  expect(lost(less)).toHaveLength(1);
  expect(onCards(screen, "mine/one", (one) => fitted(one, less)).pages[0]?.cards[0]).toEqual({
    ...{ id: "one", widget: "mine/one", at: [0, 0, 1, 1] },
    ...{ settings: { look: "b" }, layout: "small" },
  });
  expect(onCards(screen, "mine/one", (one) => fitted(one, before))).toBe(screen);
});
