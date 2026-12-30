// Where things lie on a rail, and that one without anything to show takes no room.
import { expect, it } from "vitest";
import type { Page } from "../../formats/types";
import { pageOver, together } from "./together";

const page = (id: string, under?: string): Page => ({ id, title: id, cards: [], ...(under && { under }) });
it("counts a ring, two levels and a page that isn't there as none", () => {
  const ring = [page("a", "b"), page("b", "a"), page("c", "c"), page("d", "gone")];
  for (const one of ring) {
    expect(pageOver(one, ring)).toBeUndefined();
    expect(together(one, ring)).toEqual([]);
  }
  const deep = [page("a"), page("b", "a"), page("c", "b")];
  expect(deep.map((one) => pageOver(one, deep)?.id)).toEqual([undefined, "a", undefined]);
});
