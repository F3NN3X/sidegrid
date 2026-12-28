import { expect, it } from "vitest";
import type { Widget } from "../../formats/types";
import type { Scope } from "../scope";
import type { Look } from "../values/readers";
import { countsOf } from "./count";

/** A card that reads one list, `checks`, with a value and a state for each of its rows. */
function counted(counts: Widget["counts"], checks: unknown, isListOld = false) {
  const scopeOf = (item?: Record<string, unknown>): Scope =>
    ({
      wonder: () => {},
      changed: () => {},
      names: { whole: (name: string) => () => name, frame: () => ({}), keyOf: () => "id", get: () => checks },
      in: ({ now }: { now: () => { item: Record<string, unknown> } }) => scopeOf(now().item),
      raw: () => () => ({ value: checks, isOld: isListOld }),
      value: () => () => ({
        value: item?.value,
        state: item?.state ?? (item?.value === undefined ? "missing" : "normal"),
        isOld: item?.isOld === true,
        how: { card: {}, levels: item?.levels ?? { warning: 80 }, info: {} },
        ends: {},
      }),
    }) as unknown as Scope;
  const look = { own: () => {} } as unknown as Look;
  return Object.fromEntries(countsOf({ counts } as Widget, scopeOf())(look));
}

const of = "checks";
const value = "item.value";
const counts: Widget["counts"] = {
  all: { of },
  known: { of, value },
  ok: { of, value, means: "ok" },
  judged: { of, value, means: ["ok", "warning", "danger"] },
};
const nothing = { known: undefined, ok: undefined, judged: undefined };

it("counts what is known to be so, and says nothing while nobody knows", () => {
  const some = [{ id: "a", value: 1, state: "danger" }, { id: "b", value: 2 }, { id: "c" }];
  expect(counted(counts, some)).toEqual({ all: 3, known: 2, ok: 1, judged: 2 });
  expect(counted(counts, undefined)).toEqual({ all: undefined, ...nothing });
  expect(counted(counts, [{ id: "a" }, { id: "b" }])).toEqual({ all: 2, ...nothing });
  expect(counted(counts, [])).toEqual({ all: 0, known: 0, ok: 0, judged: 0 });
});

it("takes what nothing judges for neither well nor bad", () => {
  const words = [
    { id: "a", value: "running" },
    { id: "b", value: 7, levels: "full" },
    { id: "c", value: 7 },
  ];
  expect(counted(counts, words)).toEqual({ all: 3, known: 3, ok: 1, judged: 1 });
});

it("doesn't take an old reading for what is so now", () => {
  const some = [
    { id: "a", value: 1, isOld: true },
    { id: "b", value: 2 },
  ];
  expect(counted(counts, some)).toEqual({ all: 2, known: 1, ok: 1, judged: 1 });
  expect(counted(counts, some, true)).toEqual({ all: undefined, ...nothing });
});
