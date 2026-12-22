import { expect, test } from "vitest";
import type { Screen } from "../../../formats/types.ts";
import { back, diff, put } from "../../files/parts.ts";
import { orderRule, removeRule, stepRule } from "./changes.ts";

const rule = (id: string, page = "one") => ({ id, when: "game.running", page });
const screen = (...rules: object[]) =>
  ({ pages: [{ id: "one" }, { id: "two" }], rules }) as unknown as Screen & { rules: { id: string }[] };
const order = (doc: Screen | undefined) => doc?.rules?.map(({ id }) => id).join("");

/** What another window made of the rules before this change is saved: it is done again on that, and then undone. */
function meanwhile(own: (doc: Screen) => Screen | undefined, before: Screen, theirs: Screen) {
  const done = own(theirs) as Screen;
  return { done: order(done), undone: order(put(back(diff(theirs, done)), done, true).doc), alone: order(own(before)) };
}

test("a rule is put before another one, also when another window has put in one and taken one away", () => {
  const before = screen(rule("a"), rule("b"), rule("c"), rule("d"));
  const theirs = screen(rule("a"), rule("x"), rule("c"), rule("d"));
  expect(meanwhile(orderRule("d", "a"), before, theirs)).toEqual({ alone: "dabc", done: "daxc", undone: "axcd" });
  expect(meanwhile(orderRule("a", undefined), before, theirs)).toEqual({ alone: "bcda", done: "xcda", undone: "axcd" });
  expect(meanwhile(stepRule("c", -1), before, theirs)).toEqual({ alone: "acbd", done: "acxd", undone: "axcd" });
  expect(meanwhile(stepRule("c", 1), before, theirs)).toEqual({ alone: "abdc", done: "axdc", undone: "axcd" });
  // What it was to go before is gone: it stays, and whoever did it is told.
  expect(orderRule("d", "b")(theirs)).toBeUndefined();
  expect(stepRule("b", 1)(theirs)).toBeUndefined();
});

test("a rule that is deleted takes no other along, and comes back in its place", () => {
  const before = screen(rule("a"), rule("b"), rule("c"));
  const theirs = screen(rule("c", "two"), rule("b"), rule("x"));
  expect(meanwhile(removeRule("b"), before, theirs)).toEqual({ alone: "ac", done: "cx", undone: "cbx" });
  expect(removeRule("a")(theirs)).toBeUndefined();
});
