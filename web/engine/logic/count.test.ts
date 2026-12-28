import { expect, it } from "vitest";
import type { Widget } from "../../formats/types";
import type { Scope } from "../scope";
import type { Look } from "../values/readers";
import { countsOf } from "./count";

/** A card that reads one list, `checks`, with a value and a state for each of its rows. */
function counted(counts: Widget["counts"], checks: unknown) {
  const scopeOf = (item?: Record<string, unknown>): Scope =>
    ({
      wonder: () => {},
      changed: () => {},
      names: { whole: (name: string) => () => name, frame: () => ({}), keyOf: () => "id", get: () => checks },
      in: ({ now }: { now: () => { item: Record<string, unknown> } }) => scopeOf(now().item),
      value: () => () => ({ value: item?.value, state: item?.state ?? (item?.value === undefined ? "missing" : "") }),
    }) as unknown as Scope;
  const look = { own: () => {} } as unknown as Look;
  return Object.fromEntries(countsOf({ counts } as Widget, scopeOf())(look));
}

const counts: Widget["counts"] = {
  all: { of: "checks" },
  known: { of: "checks", value: "item.value" },
  bad: { of: "checks", value: "item.value", means: ["danger"] },
};

it("counts what is known to be so, and says nothing while nobody knows", () => {
  const some = [{ id: "a", value: 1, state: "danger" }, { id: "b", value: 2 }, { id: "c" }];
  expect(counted(counts, some)).toEqual({ all: 3, known: 2, bad: 1 });
  expect(counted(counts, undefined)).toEqual({ all: undefined, known: undefined, bad: undefined });
  expect(counted(counts, [{ id: "a" }, { id: "b" }])).toEqual({ all: 2, known: undefined, bad: undefined });
  expect(counted(counts, [])).toEqual({ all: 0, known: 0, bad: 0 });
});
