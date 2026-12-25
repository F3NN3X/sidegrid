import { expect, test } from "vitest";
import type { Screen } from "../../formats/types.ts";
import { areOff, backsOf, change, choiceOf, hasBack, idFor, othersWith, type Put, wear, wearersOf } from "./choice.ts";

const page = (id: string, more = {}) => ({ id, title: id.toUpperCase(), cards: [], ...more });
const screen = (more: object = {}): Screen => ({
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: { use: "sidegrid/classic", palette: "light" },
  pages: [page("one"), page("two", { theme: "mine/neon" })],
  ...more,
});
const put = (more: Partial<Put> = {}): Put => ({
  choice: { use: "mine/ember" },
  where: "screen",
  page: "one",
  ...more,
});

test("trying a theme leaves the screen as it is, and each page with a theme of its own keeps that", () => {
  const own = screen();
  const before = structuredClone(own);
  const tried = wear(put())(own);
  expect(own).toEqual(before);
  expect(tried).toEqual({ ...own, theme: "mine/ember" });
  expect(othersWith(own, "one")).toEqual(["TWO"]);
});

test("for one page it is only there, and for the whole screen that page is no exception any more", () => {
  const own = screen();
  expect(wear(put({ where: "page" }))(own)).toEqual({
    ...own,
    pages: [page("one", { theme: "mine/ember" }), own.pages[1]],
  });
  expect(wear(put({ page: "two" }))(own)).toEqual({ ...own, theme: "mine/ember", pages: [page("one"), page("two")] });
  expect(wear(put({ where: "page", page: "gone" }))(own)).toBeUndefined();
});

test("the user's own background goes only when they say so, and never that of the screen for one page", () => {
  const background = { color: "#112233" };
  const own = screen({ background, pages: [page("one", { background }), page("two", { background })] });
  expect(wear(put())(own)).toMatchObject({ background, pages: own.pages });
  const bare = wear(put({ dropsBack: true }))(own);
  expect(bare).not.toHaveProperty("background");
  expect(bare?.pages).toEqual([page("one"), page("two", { background })]);
  expect(hasBack(own, own.pages[0], "page")).toBe(false);
  expect(wear(put({ dropsBack: true, where: "page" }))(own)).toMatchObject({ background, pages: [{ background }, {}] });
});

test("on a page without a background of its own the theme's hides that of the screen, which the other pages keep", () => {
  const own = screen({ background: { color: "#000000" } });
  expect(hasBack(own, own.pages[0], "page")).toBe(true);
  expect(wear(put({ dropsBack: true, where: "page" }))(own)).toEqual({
    ...own,
    pages: [page("one", { theme: "mine/ember", background: { dim: 0 } }), own.pages[1]],
  });
});

test("a background goes by itself only when none that goes with it is right for the theme", () => {
  const [black, white] = [{ color: "#000000" }, { color: "#ffffff" }];
  const isBlack = (back: object) => back === black;
  const offOn = (background: object | undefined, own: object | undefined, where: Put["where"]) => {
    const doc = screen({ background, pages: [page("one", { background: own }), page("two")] });
    return areOff(backsOf(doc, doc.pages[0], where), isBlack);
  };
  expect(offOn(white, black, "screen")).toBe(false);
  expect(offOn(black, white, "screen")).toBe(false);
  expect(offOn(black, black, "screen")).toBe(true);
  expect(offOn(black, undefined, "page")).toBe(true);
  expect(offOn(undefined, undefined, "screen")).toBe(false);
});

test("the palette of a page is its own, and what is as it comes is as short as can be", () => {
  const own = screen();
  const plain = change("screen", "one", (now) => ({ ...now, palette: undefined }))(own);
  expect(plain?.theme).toBe("sidegrid/classic");
  const dusk = change("page", "one", (now) => ({ ...now, palette: "dusk", options: {} }))(own);
  expect(dusk?.theme).toEqual(own.theme);
  expect(dusk?.pages[0].theme).toEqual({ use: "sidegrid/classic", palette: "dusk" });
});

test("on which screens a theme is, and on which of their pages", () => {
  const all = [
    { id: "desk", screen: screen() },
    { id: "hall", screen: screen({ title: "Hall", theme: "mine/neon" }) },
  ];
  expect(wearersOf("mine/neon", all)).toEqual([
    { id: "desk", title: "Desk", isWhole: false, pages: ["TWO"] },
    { id: "hall", title: "Hall", isWhole: true, pages: [] },
  ]);
  expect(wearersOf("mine/ember", all)).toEqual([]);
  expect(choiceOf("mine/neon")).toEqual({ use: "mine/neon" });
});

test("a new theme gets a name for its folder that nobody has", () => {
  const id = (title: string, ...taken: string[]) => idFor(title, new Set(taken));
  expect(id("My blue!")).toBe("my-blue");
  expect(id("Été", "ete", "ete-2")).toBe("ete-3");
  expect(id("con")).toBe("theme-con");
  expect(id("日本")).toBe("theme");
  const long = id("a".repeat(60), "a".repeat(48));
  expect(long).toBe(`${"a".repeat(46)}-2`);
});
