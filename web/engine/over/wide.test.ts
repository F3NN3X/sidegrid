import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Action } from "../../formats/types";
import { deedOf } from "../actions/run";
import type { Scope } from "../scope";
import type { Went } from "../source";
import { Wide } from "./wide";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const show = (wide: Wide, screen: string, page: string) => {
  wide.on = { screen, page, ids: new Set(["card"]), pinned: new Set() };
};
const LATE = { isDone: false, why: "The page took too long to open. Try again." };
const GONE = { isDone: false, why: "This card isn't on the page that is open now." };

/** The card "card" of page one of screen A, whose touch does these. */
function touched(all: unknown[], run: () => Promise<Went> = async () => ({ isDone: true })) {
  const wide = new Wide();
  show(wide, "A", "one");
  const source = { run, touch: async () => ({ isDone: true }) };
  const scope = { source, wide, card: { id: "card" }, command: (name: string) => name, about: () => undefined };
  return { wide, went: deedOf(all as Action[], scope as unknown as Scope)?.run(false) as Promise<Went> };
}

test("a card doesn't fill the display when the page it waits for comes too late", async () => {
  for (const to of [{ page: "two" }, { screen: "B" }]) {
    const { wide, went } = touched([to, { full: 0 }]);
    await vi.advanceTimersByTimeAsync(2000);
    expect(await went).toEqual(LATE);
    expect(wide.now).toBeUndefined();
  }
});

test("a page of another screen has only come when that screen is there", async () => {
  const { wide, went } = touched([{ screen: "B" }, { page: "one" }, { full: 0 }]);
  await vi.advanceTimersByTimeAsync(100);
  expect(wide.now).toBeUndefined();
  show(wide, "B", "one");
  expect(await went).toEqual(GONE);
});

test("the second touch the server asks for goes on from the page of the first", async () => {
  let isAsked = false;
  const run = async (): Promise<Went> => {
    if (isAsked) return { isDone: true };
    isAsked = true;
    return { isDone: false, asks: "twice" };
  };
  const { wide, went } = touched([{ page: "two" }, { do: "made.a" }, { full: 0 }], run);
  const first = await went;
  show(wide, "A", "two");
  expect(await first.again?.(true)).toEqual(GONE);
  expect(wide.now).toBeUndefined();
});
