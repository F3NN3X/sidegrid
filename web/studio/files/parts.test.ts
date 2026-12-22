import { expect, it } from "vitest";
import { numbers } from "./made-up.ts";
import { back, diff, put } from "./parts.ts";

/** Pages with cards, with everything that can be there or not. */
function made(next: (most: number) => number) {
  const some = <T>(make: (id: string) => T) =>
    ["a", "b", "c", "d", "e"]
      .filter(() => next(3) > 0)
      .map((id) => ({ id, by: next(1000) }))
      .sort((a, b) => a.by - b.by)
      .map(({ id }) => make(id));
  const card = (id: string) => ({
    id,
    at: [next(3), 0, 1, 1],
    ...(next(2) ? { settings: next(3) ? { max: next(3), look: { bold: true } } : {} } : {}),
    ...(next(2) ? { theme: next(2) ? "x/y" : { use: "x/y" } } : {}),
  });
  // A card is on one page.
  const cards = some(card).map((one) => ({ one, on: next(5) }));
  const pages = some((id) => id).map((id, i) => ({
    id,
    title: `${next(3)}`,
    cards: cards.filter(({ on }) => on === i).map(({ one }) => one),
  }));
  // What has no id is told apart only by where it is.
  const view = Array.from({ length: 1 + next(3) }, () => ({ text: `${next(3)}`, ...(next(2) ? { size: "M" } : {}) }));
  return { format: 1, pages, view, ...(next(2) ? { rules: some((id) => ({ id })) } : {}) };
}

it("makes one document of the other with their difference, and back", () => {
  const next = numbers(7);
  for (let i = 0; i < 2000; i += 1) {
    const [before, after] = [made(next), made(next)];
    const parts = JSON.parse(JSON.stringify(diff(before, after)));
    expect(put(parts, before, true)).toEqual({ doc: after, hasOthers: false, hasGone: false });
    expect(put(back(parts), after, true)).toEqual({ doc: before, hasOthers: false, hasGone: false });
    // In the order it was written in, too.
    expect(JSON.stringify(put(back(parts), after, true).doc)).toBe(JSON.stringify(before));
    // Done a second time, it changes nothing.
    expect(put(parts, after, false).doc).toEqual(after);
  }
});

const page = (id: string, ...cards: object[]) => ({ id, cards });

it("keeps a card that was moved to another page when one of the two places was changed", () => {
  const cpu = { id: "cpu", title: "CPU" };
  const before = { pages: [page("one", cpu), page("two")] };
  const moved = { pages: [page("one"), page("two", cpu)] };
  const parts = back(diff(before, moved));

  const isGone = { pages: [page("two", cpu)] };
  expect(put(parts, isGone, true)).toEqual({ doc: isGone, hasOthers: false, hasGone: true });
  const isChanged = { pages: [page("one"), page("two", { ...cpu, title: "Processor" })] };
  expect(put(parts, isChanged, true)).toEqual({ doc: isChanged, hasOthers: true, hasGone: false });
});

it("never has a card twice when a page came or went with it, or somebody else moved it on", () => {
  const cpu = { id: "cpu" };
  const gpu = { id: "gpu" };
  const undone = (before: object, after: object, now: object) =>
    expect(put(back(diff(before, after)), now, true)).toEqual({ doc: now, hasOthers: true, hasGone: false });
  const both = { pages: [page("one", cpu, gpu), page("two")] };
  // A page is deleted, its cards go to another, and somebody takes one of them away or on.
  const old = { pages: [page("one", cpu), page("two", gpu)] };
  undone(old, { pages: [page("one", cpu, gpu)] }, { pages: [page("one", cpu)] });
  undone(old, { pages: [page("one", cpu, gpu)] }, { pages: [page("one", cpu), page("three", gpu)] });
  // A card goes from one page to another, and on to a third.
  const moved = { pages: [page("one", gpu), page("two", cpu)] };
  undone(both, moved, { pages: [page("one", gpu), page("two"), page("three", cpu)] });
  // A page is deleted with its card, and somebody has that somewhere else.
  undone(old, { pages: [page("one", cpu)] }, { pages: [page("one", cpu)], pinned: [gpu] });
});

it("puts both in when two add the first of something", () => {
  const mine = diff({ pages: [] }, { pages: [], rules: [{ id: "mine" }] });
  const theirs = { pages: [], rules: [{ id: "theirs" }] };
  const both = put(mine, theirs, true).doc;
  expect(both).toEqual({ pages: [], rules: [{ id: "theirs" }, { id: "mine" }] });
  expect(put(back(mine), both, true).doc).toEqual(theirs);
});

it("undoes a change to one of a list without ids when somebody else changed another one there", () => {
  const col = (...all: object[]) => ({ view: { col: all } });
  const [a, b, c] = [{ text: "A" }, { text: "B", size: "M" }, { row: [{ text: "C" }, { text: "D" }] }];
  const undo = back(diff(col(a, b, c), col(a, { ...b, size: "L" }, c)));
  const undone = (now: object, to: object) =>
    expect(put(undo, now, true)).toEqual({ doc: to, hasOthers: false, hasGone: false });
  const inner = { row: [{ text: "C" }, { text: "Other" }] };
  undone(col({ text: "Other" }, { ...b, size: "L" }, inner), col({ text: "Other" }, b, inner));
  // Something else of the same one.
  undone(col(a, { text: "Other", size: "L" }, c), col(a, { text: "Other", size: "M" }, c));

  // With another length, or in another order, it can't be told which one it was: nothing is done, and that is said.
  const left = (now: object, parts = undo) =>
    expect(put(parts, now, true)).toEqual({ doc: now, hasOthers: true, hasGone: false });
  const large = { text: "Other", size: "L" };
  left(col(large, a, { ...b, size: "L" }, c));
  left(col(a, c));
  left(col({ ...b, size: "L" }, large, c), back(diff(col(large, b, c), col(large, { ...b, size: "L" }, c))));
  // Two that changed places are one change: half of it would lose one of them.
  left(col(b, { text: "Other" }, c), back(diff(col(a, b, c), col(b, a, c))));
  // Also when it isn't known whether it was saved.
  expect(put(undo, col(large, a, c, c), false)).toEqual({ doc: col(large, a, c, c), hasOthers: true, hasGone: false });
});
