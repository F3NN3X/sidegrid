import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Change, Doc, How } from "../files/document.ts";
import { Steps } from "./steps.ts";

type Made = { count: number };

/** A document as far as its steps go. */
function made(): Doc<Made> {
  const [done, undone]: [Made[], Made[]] = [[], []];
  let [doc, last]: [Made, string] = [{ count: 0 }, ""];
  const turn = (from: Made[], onto: Made[]) => {
    const to = from.pop();
    if (to) [doc] = [to, onto.push(doc)];
  };
  return {
    state: () => ({ doc, canUndo: done.length > 0, canRedo: undone.length > 0 }),
    change(change: Change<Made>, { as = "" }: How = {}) {
      const next = change(doc);
      if (!next) return;
      if (as === "" || as !== last) done.push(doc);
      [doc, last] = [next, as];
    },
    undo: () => turn(done, undone),
    redo: () => turn(undone, done),
  } as unknown as Doc<Made>;
}
const more: Change<Made> = ({ count }) => ({ count: count + 1 });
const counts = (...docs: Doc<Made>[]) => docs.map((doc) => doc.state().doc?.count);

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("steps in two files go back in the order they were made, and come again in it", () => {
  const [steps, screen, changes] = [new Steps(), made(), made()];
  steps.change(screen, more);
  steps.change(changes, more, { as: "size" });
  steps.change(changes, more, { as: "size" });
  steps.change(screen, () => undefined);
  steps.turn("undo");
  expect(counts(screen, changes)).toEqual([1, 0]);
  steps.turn("undo");
  expect(counts(screen, changes)).toEqual([0, 0]);
  expect(steps.can("undo")).toBe(false);
  steps.turn("redo");
  steps.turn("redo");
  expect(counts(screen, changes)).toEqual([1, 2]);
  expect(steps.can("redo")).toBe(false);
});

test("the same change goes on in another step once something else was done in between", () => {
  const [steps, screen, changes] = [new Steps(), made(), made()];
  steps.change(screen, more, { as: "tone" });
  steps.change(changes, more);
  steps.change(screen, more, { as: "tone" });
  steps.turn("undo");
  expect(counts(screen, changes)).toEqual([1, 1]);
  steps.turn("undo");
  steps.turn("undo");
  expect(counts(screen, changes)).toEqual([0, 0]);
});

test("what was put on several screens is one step", () => {
  const [steps, a, b, c] = [new Steps(), made(), made(), made()];
  expect(steps.changeAll([a, b], more)).toEqual([a, b]);
  steps.change(c, more);
  steps.turn("undo");
  steps.turn("undo");
  expect(counts(a, b, c)).toEqual([0, 0, 0]);
});

test("what couldn't be saved goes back alone, and the rest is still one step", () => {
  const [steps, a, b, c] = [new Steps(), made(), made(), made()];
  const step = steps.changeAll([a, b, c], more);
  steps.without(step, [b]);
  expect(counts(a, b, c)).toEqual([1, 0, 1]);
  steps.turn("undo");
  expect(counts(a, b, c)).toEqual([0, 0, 0]);
  expect(steps.can("undo")).toBe(false);
  steps.without(step, [a]);
  expect(counts(a, b, c)).toEqual([0, 0, 0]);
});

test("a theme that was changed before Theme was opened again can still go back", () => {
  const [steps, before] = [new Steps(), made()];
  before.change(more);
  expect(steps.can("undo")).toBe(false);
  expect(steps.can("undo", before)).toBe(true);
  steps.turn("undo", before);
  expect(counts(before)).toEqual([0]);
  steps.turn("redo");
  expect(counts(before)).toEqual([1]);
});
