import { expect, it } from "vitest";
import type { Display, Screen } from "../../../formats/types.ts";
import { isStuck } from "./way.ts";

const display = (more: Partial<Display> = {}) => ({ id: "bar", title: "Bar", kind: "page", ...more }) as Display;
const card = (more: object) => ({ id: "a", widget: "sidegrid/keys", at: [0, 0, 1, 1], ...more });
const screen = (cards: object[] = [], more: object = {}) =>
  ({
    pages: [
      { id: "main", title: "Main", cards },
      { id: "two", title: "Two", cards: [] },
    ],
    ...more,
  }) as unknown as Screen;
const next = { do: "screen.next" };
const widgets = { "sidegrid/keys": { settings: [{ type: "list", id: "keys", default: [{ do: next }] }] } };
const own = { settings: { keys: [] } };

it("says that a display shows only the first page when no dots, rail or key leads to the others", () => {
  const rail = { pinned: [{ id: "rail", edge: "left", rail: [{ pages: true }] }] };
  const stuck = (one: Screen, by = display()) => isStuck(by, one, widgets);
  expect(stuck(screen())).toBe(true);
  expect(stuck(screen(), display({ dots: true }))).toBe(false);
  expect(stuck(screen(), display({ page: "two" }))).toBe(false);
  expect(stuck({ ...screen(), pages: [screen().pages[0]] })).toBe(false);
  // A rail, unless this display shows nothing that is pinned.
  expect(stuck(screen([], rail))).toBe(false);
  expect(stuck(screen([], rail), display({ pinned: false }))).toBe(true);
  expect(stuck(screen([], { pinned: [{ ...rail.pinned[0], off: true }] }))).toBe(true);
  expect(stuck(screen([], { pinned: [{ id: "r", edge: "left", rail: [{ pages: true, which: "together" }] }] }))).toBe(
    true,
  );
  // A key: the widget's own, or one of the user's. One to the page it is on leads nowhere.
  expect(stuck(screen([card({})]))).toBe(false);
  expect(stuck(screen([card(own)]))).toBe(true);
  expect(stuck(screen([card({ ...own, tap: { page: "two" } })]))).toBe(false);
  expect(stuck(screen([card({ ...own, tap: { page: "main" } })]))).toBe(true);
  expect(stuck(screen([card({ off: true })]))).toBe(true);
});
