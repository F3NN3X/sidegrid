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
  // Only what one gets to from the first page counts, page by page.
  const key = (page: string) => card({ ...own, tap: { page } });
  const three = (main: object[], two: object[], more: object = {}) =>
    ({
      pages: ["main", "two", "three"].map((id, i) => ({ id, title: id, cards: [main, two, []][i] })),
      ...more,
    }) as unknown as Screen;
  expect(
    stuck({ ...screen(), pages: [screen().pages[0], { ...screen().pages[1], cards: [key("main") as never] }] }),
  ).toBe(true);
  expect(stuck(three([key("two")], []))).toBe(true);
  expect(stuck(three([key("two")], [key("three")]))).toBe(false);
  expect(stuck(three([card({})], []))).toBe(true);
  // A page without a key on the rail, and a rail that isn't on the page.
  const railed = screen([], rail);
  expect(stuck({ ...railed, pages: [railed.pages[0], { ...railed.pages[1], rail: false }] })).toBe(true);
  expect(stuck({ ...railed, pages: [{ ...railed.pages[0], pinned: false }, railed.pages[1]] })).toBe(true);
  // A rule brings its page, and what is on that leads on, where the display lets rules do so.
  const ruled = { rules: [{ id: "game", when: "game.running", page: "two" }] };
  expect(stuck(screen([], ruled))).toBe(false);
  expect(stuck(screen([], ruled), display({ rules: false }))).toBe(true);
  expect(stuck(screen([], { rules: [{ ...ruled.rules[0], off: true }] }))).toBe(true);
  expect(stuck(three([], [], ruled))).toBe(true);
  expect(stuck(three([], [key("three")], ruled))).toBe(false);
  // A key: the widget's own, or one of the user's. One to the page it is on leads nowhere.
  expect(stuck(screen([card({})]))).toBe(false);
  expect(stuck(screen([card(own)]))).toBe(true);
  expect(stuck(screen([card({ ...own, tap: { page: "two" } })]))).toBe(false);
  expect(stuck(screen([card({ ...own, tap: { page: "main" } })]))).toBe(true);
  expect(stuck(screen([card({ off: true })]))).toBe(true);
});
