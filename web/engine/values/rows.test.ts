import { describe, expect, it } from "vitest";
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
});
