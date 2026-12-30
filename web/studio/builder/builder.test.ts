// Nothing is lost in the builder: every widget there is, opened, changed in each of its parts and put back, is the same file.
import { expect, it } from "vitest";
import type { Widget } from "../../formats/types.ts";
import { put as setField } from "../files/fields.ts";
import { back, diff, put, same } from "../files/parts.ts";
import { COLOURS, type Control, fieldsOf, othersIn, ROLES } from "../pick/part/fields.ts";
import { kindOf, onPart, partAt, partsOf, pressed, type Spec } from "../pick/part/parts.ts";
import { putInto, withValue, writtenAs } from "../pick/part/put.ts";
import { onSeen, placeNow } from "../pick/part/still.ts";
import { Draft } from "./draft.ts";

const FILES = import.meta.glob<string>(
  ["../../../builtin/widgets/*/widget.json", "../../../crates/*/tests/fixtures/packages/*/widgets/*/widget.json"],
  { eager: true, import: "default", query: "?raw" },
);
const widgets = Object.entries(FILES).map(([path, text]): [string, string] => [
  path.split("/").slice(-4, -1).join("/"),
  text,
]);
const written = (text: string) => JSON.stringify(JSON.parse(text));

it("has them all", () => expect(widgets.length).toBeGreaterThan(60));

it.each(widgets)("%s is the same after it was opened, and each of its parts was changed and put back", (_, text) => {
  const widget = JSON.parse(text) as Widget;
  const parts = partsOf(widget);
  expect(parts.length > 0 || widget.script !== undefined).toBe(true);
  for (const { at, spec } of parts) {
    const kind = kindOf(spec);
    // What can't be drawn is told, and nothing is told twice.
    const fields = fieldsOf(kind, spec).flatMap((group) => group.fields.map(({ key }) => key));
    const others = othersIn(kind, spec).map(([key]) => key);
    const inner = ["col", "row", "as", "middle", "columns"];
    expect(
      Object.keys(spec).filter((key) => !fields.includes(key) && !others.includes(key) && !inner.includes(key)),
    ).toEqual([]);
    expect(new Set([...fields, ...others]).size).toBe(fields.length + others.length);

    const change = onPart(at, kind, (now) => ({ ...now, grow: 17, made: "up" }) as unknown as Spec);
    const changed = change(widget) as Widget;
    // Only that part is another one.
    expect(partAt(changed, at)?.spec).toMatchObject({ grow: 17, made: "up" });
    const restored = onPart(at, kind, () => spec)(changed);
    expect(JSON.stringify(restored)).toBe(JSON.stringify(widget));
  }
  expect(JSON.stringify(widget)).toBe(written(text));
});

it.each(widgets)("%s is the same after each step was undone, here and in a document", (_, text) => {
  const widget = JSON.parse(text) as Widget;
  // Of the large ones a few of each kind say it all.
  const seen = new Map<string, number>();
  const some = partsOf(widget).filter(({ spec }) => {
    const kind = Object.keys(spec).join();
    seen.set(kind, (seen.get(kind) ?? 0) + 1);
    return (seen.get(kind) ?? 0) <= 1;
  });
  const draft = new Draft(widget);
  for (const { at, spec } of some) {
    const kind = kindOf(spec);
    // Its first word stays, and everything else goes and comes back where it stood.
    for (const key of Object.keys(spec).filter((one) => one !== kind)) {
      const without = onPart(at, kind, (now) => {
        const { [key]: _, ...rest } = now as Record<string, unknown>;
        return rest as Spec;
      });
      const changed = without(widget) as Widget;
      const undone = put(back(diff(widget, changed)), changed, true).doc;
      expect(JSON.stringify(undone)).toBe(JSON.stringify(widget));
      draft.change(without);
      draft.undo();
      expect(JSON.stringify(draft.now())).toBe(JSON.stringify(widget));
    }
  }
});

const widget: Widget = {
  format: 1,
  title: "One",
  icon: "cpu",
  view: { col: [{ row: [{ number: "cpu.load" }, { text: "Hi" }] }, { gauge: "cpu.load", label: "Load", max: 90 }] },
};

it("does all that was done again on the copy, in which the server said something else", () => {
  const draft = new Draft(widget);
  const say = (text: string) => onPart("view/col/0/row/1", "text", (spec) => ({ ...spec, text }) as Spec);
  draft.change(say("H"), { as: "typed" });
  draft.change(say("Hello"), { as: "typed" });
  expect(draft.now().view).toMatchObject({ col: [{ row: [{}, { text: "Hello" }] }, {}] });
  draft.change((now) => ({ ...now, title: "Two" }));
  draft.undo();
  draft.redo();
  draft.undo();
  const made = draft.whole()({ ...widget, title: "My one", source: "pkg.a.b" });
  expect(made).toMatchObject({
    title: "My one",
    source: "pkg.a.b",
    view: { col: [{ row: [{}, { text: "Hello" }] }, {}] },
  });
  // What was typed is one step.
  draft.undo();
  expect(draft.now()).toEqual(widget);
  expect(draft.isChanged()).toBe(false);
  for (let i = 0; i < 150; i++) draft.change((now) => ({ ...now, about: `${i}`, title: `${now.title}.` }));
  expect(draft.whole()(widget)).toEqual(draft.now());
  // The first ones can't be undone any more, and are still changes that aren't saved.
  while (draft.canUndo()) draft.undo();
  expect(draft.now().about).toBe("49");
  expect(draft.isChanged()).toBe(true);
  expect(draft.whole()(widget)).toEqual(draft.now());
});

it("changes nothing where another part stands by now", () => {
  expect(onPart("view/col/1", "text", (spec) => spec)(widget)).toBeUndefined();
  expect(onPart("view/col/7", "gauge", (spec) => spec)(widget)).toBeUndefined();
  expect(onPart("layouts/list", "col", (spec) => spec)(widget)).toBeUndefined();
});

it("goes on to what a part lies in when the same place is pressed again", () => {
  const at = "view/col/0/row/0";
  const all: (string | undefined)[] = [undefined];
  for (let i = 0; i < 4; i++) all.push(pressed(widget, at, i ? at : undefined, all.at(-1)));
  expect(all.slice(1)).toEqual([at, "view/col/0", "view", at]);
  expect(pressed(widget, at, "view/col/1", "view/col/1")).toBe(at);
});

it("puts a value in where the part shows one", () => {
  const number = { type: "number" } as const;
  const gauge = partAt(widget, "view/col/1")?.spec as Spec;
  // The same one changes nothing, and what is said of the value itself goes with it.
  expect(putInto(gauge, number, "gpu.load")).toEqual({ gauge: "gpu.load" });
  expect(withValue({ gauge: "a.b", label: "" } as unknown as Spec, "gauge", "c.d")).toEqual({
    gauge: "c.d",
    label: "",
  });
  const all = {
    ...{ gauge: "cpu.load", label: "Load", min: 0, max: 90, levels: { danger: 80 }, unit: "%" },
    ...{ format: "1", state: "ok", icon: "cpu", grow: 2, tap: { toggle: "my.open" } },
  } as unknown as Spec;
  expect(withValue(all, "gauge", "cpu.load")).toBe(all);
  const infoOf = (name: string) => (name === "clock.now" ? { type: "time" as const } : { unit: "%" });
  const look = { format: "1", state: "ok", icon: "cpu", grow: 2, tap: { toggle: "my.open" } };
  expect(withValue(all, "gauge", "gpu.load", infoOf)).toEqual({ gauge: "gpu.load", ...look });
  // A time isn't written with one decimal.
  expect(withValue(all, "gauge", "clock.now", infoOf)).toEqual({ gauge: "clock.now", ...look, format: undefined });
  expect(putInto({ text: "Hi" } as Spec, number, "a.b")).toEqual({ text: "Hi {a.b}" });
  expect(putInto({ text: "{c.d}" } as Spec, number, "a.b")).toEqual({ text: "{a.b}" });
  expect(putInto({ trend: ["c.d"] } as unknown as Spec, number, "a.b")).toEqual({ trend: ["c.d", "a.b"] });
  for (const spec of [widget.view, gauge])
    expect(putInto(spec as Spec, { type: "picture" }, "a.b")).toHaveProperty("why");
  expect(writtenAs("pkg.a.b.home.cpu", "pkg.a.b", "home")).toBe("this.cpu");
  expect(writtenAs("pkg.a.b.home.cpu", "pkg.a.c", "home")).toBe("pkg.a.b.home.cpu");
});

/** Something else than what is there, as each control gives it. */
function another(control: Control, now: unknown): unknown {
  const first = (all: readonly { value: string }[]) => all.find(({ value }) => value !== now)?.value;
  switch (control.is) {
    case "choice":
      return first(control.options);
    case "colour":
      return first(COLOURS);
    case "roles":
      return ROLES.slice(2, 4).map(({ value }) => value);
    case "number":
      return now === control.max ? control.min : control.max;
    case "switch":
      return now === true ? undefined : true;
    case "values":
      return Array.from({ length: control.most }, (_, i) => `made.up-${i}`);
    case "condition":
      return { value: "made.up", above: 3 };
    case "action":
      return { toggle: "my.made" };
    default:
      return "made.up";
  }
}

it.each(widgets.filter(([name]) => name.startsWith("builtin")))(
  "%s: each field is set, cleared and taken back, and nothing else is another",
  (_, text) => {
    const widget = JSON.parse(text) as Widget;
    const seen = new Set<string>();
    for (const { at, spec } of partsOf(widget)) {
      const like = Object.keys(spec).join();
      if (seen.has(like)) continue;
      seen.add(like);
      for (const { key, control, isNeeded } of fieldsOf(kindOf(spec), spec).flatMap(({ fields }) => fields)) {
        const value = another(control, spec[key]);
        expect(value === undefined || !same(value, spec[key]), `${at} ${key}`).toBe(true);
        for (const next of isNeeded ? [value] : [value, undefined]) {
          const changed = onSeen(
            widget,
            at,
            (now) => setField(now as Record<string, unknown>, key, next) as Spec,
          )(widget);
          const now = partAt(changed as Widget, at)?.spec as Spec;
          expect(now[key], `${at} ${key}`).toEqual(next);
          const { [key]: _was, ...rest } = spec as Record<string, unknown>;
          const { [key]: _is, ...left } = now as Record<string, unknown>;
          expect(JSON.stringify(left)).toBe(JSON.stringify(rest));
          const undone = put(back(diff(widget, changed)), changed, true).doc;
          expect(JSON.stringify(undone), `${at} ${key}`).toBe(JSON.stringify(widget));
        }
      }
    }
  },
);

it("changes the part that was seen, wherever it is by now, or none", () => {
  const col = (...all: object[]) => ({ ...widget, view: { col: all } }) as unknown as Widget;
  const [a, b, t] = [{ text: "A" }, { text: "B", size: "M" }, { text: "T" }];
  const is = (before: Widget, at: string, now: Widget, to: string | undefined) =>
    expect(placeNow(before, at, now)).toBe(to);
  const [one, two] = ["view/col/1", "view/col/2"];
  // Something came before it, also when it was changed itself, or what it lies in.
  is(col(a, b), one, col(t, a, b), two);
  is(col(a, b), one, col(t, a, { ...b, text: "Other" }), two);
  is(col(a, { row: [a, b] }), `${one}/row/1`, col(t, a, { row: [a, { ...b, text: "Other" }] }), `${two}/row/1`);
  is(col(a, b), one, col({ row: [a, b] }), "view/col/0/row/1");
  // What is typed in it leaves it where it is, also when it is the same as another one then.
  is(col(a, a), "view/col/0", col(b, a), "view/col/0");
  is(col(a, b), one, col(a, a), one);
  // It went, or there are two and one of them went or came.
  is(col(a, b), one, col(a), undefined);
  is(col(a, b), one, col(t, a), undefined);
  is(col(a, a, b), one, col(a, b), undefined);
  is(col(a, a), one, col(a, a, a), undefined);
  // Two that are the same are still in their order.
  is(col(a, a), one, col(t, a, a), two);

  const say = onSeen(col(a, b), one, (spec) => ({ ...spec, text: "Typed" }) as Spec);
  expect(say(col(t, a, b))).toEqual(col(t, a, { ...b, text: "Typed" }));
  expect(say(col(t, a))).toBeUndefined();
});
