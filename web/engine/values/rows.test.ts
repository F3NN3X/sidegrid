import { describe, expect, it } from "vitest";
import { seenBy } from "../elements/timeline/timeline";
import type { Scope } from "../scope";
import type { Look } from "./readers";
import { named, sorted } from "./rows";

const keys = (all: { key: string }[]) => all.map(({ key }) => key);

describe("the items of a list", () => {
  it("are known by their field, also when two have the same name or none", () => {
    const list = [{ id: "a" }, { id: "b" }, { id: "a" }, { load: 1 }, "word", null];
    expect(keys(named(list, "id"))).toEqual(["a", "b", "a #1", "#3", "word", "#5"]);
  });

  it("go in the order of a field, and those that nobody knows go last both ways", () => {
    const all = named(
      [
        { id: "a", load: 9 },
        { id: "b", load: null },
        { id: "c", load: 10 },
        { id: "d", load: 9 },
      ],
      "id",
    );
    expect(keys(sorted(all, "item.load"))).toEqual(["a", "d", "c", "b"]);
    expect(keys(sorted(all, "-item.load"))).toEqual(["c", "a", "d", "b"]);
  });

  it("last until now on a time scale of the whole day, as long as they have no end", () => {
    const at = (hours: number) => new Date(2026, 2, 4, hours).getTime();
    const rows = [{ id: "a", start: at(9) }];
    const scope = {
      raw: () => () => ({ value: rows }),
      names: { whole: () => () => "games", keyOf: () => "id" },
    } as unknown as Scope;
    const spec = { timeline: "games", at: "start", to: "end", span: "day" } as const;
    const seen = seenBy(spec, scope, ["a"], { high: 0, key: "" });
    const until = (now: number) => seen({ own: () => {}, now: () => now } as unknown as Look).placed.get("a")?.to;
    expect([until(at(10)), until(at(12))]).toEqual([at(10), at(12)]);
  });
});
