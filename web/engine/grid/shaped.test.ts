// That a bar flush with the edge reaches the screen's edge, and never goes over a rail or another widget.
import { expect, it } from "vitest";
import type { Card, Pinned, Screen, Widget } from "../../formats/types";
import { place } from "./place";

const widgets = { "a/bar": { shape: "flush" } } as unknown as Record<string, Widget>;
const all = { width: 800, height: 480 };

/** Where the bar lies on a page of 8 × 4 cells with a gap of 10 and 20 round them, and which of its corners are square. */
function bar(at: Card["at"], pinned: Partial<Pinned>[] = []) {
  const cards = [{ id: "bar", widget: "a/bar", at }];
  const grid = { columns: 8, rows: 4, gap: 10, pad: 20 };
  const doc = { size: all, grid, pages: [{ id: "one", title: "One", cards }], pinned } as unknown as Screen;
  const item = place(doc, doc.pages[0], all, { widgets }).find(({ card }) => card.id === "bar");
  const { left, top, width, height } = item?.box ?? { left: 0, top: 0, width: 0, height: 0 };
  return { box: [left, top, left + width, top + height], square: item?.shape?.square };
}

it("goes over the space round the page to the edges a bar is at, lying and standing", () => {
  const lying = bar([0, 0, 8, 1]);
  expect([lying.box[0], lying.box[1], lying.box[2]]).toEqual([0, 0, 800]);
  expect(lying.box[3]).toBeLessThan(130);
  expect(lying.square).toEqual([true, true, false, false]);
  const standing = bar([7, 0, 1, 4]);
  expect(standing.box.slice(1)).toEqual([0, 800, 480]);
  expect(standing.box[0]).toBeGreaterThan(690);
  expect(standing.square).toEqual([false, true, true, false]);
});

it("stays where it is when a row or a column is between it and the edge", () => {
  const { box, square } = bar([1, 1, 6, 1]);
  expect(box[0]).toBeGreaterThan(100);
  expect(box[1]).toBeGreaterThan(100);
  expect(box[2]).toBeLessThan(700);
  expect(square).toEqual([false, false, false, false]);
});

it("ends at a rail", () => {
  const rail: Partial<Pinned> = { id: "rail", edge: "left", size: 100, rail: [{ pages: true }] };
  const { box, square } = bar([0, 0, 8, 1], [rail]);
  expect(box.slice(0, 3)).toEqual([120, 0, 800]);
  expect(square).toEqual([true, true, false, false]);
  const { square: beside, box: standing } = bar([0, 0, 1, 4], [rail]);
  expect([standing[0], standing[1], standing[3]]).toEqual([120, 0, 480]);
  // It lies along none of the edges, so its ends are what is against them.
  expect(beside).toEqual([true, true, true, true]);
});

it("goes to the edges of the screen with no space round the page, and keeps the gap to a rail", () => {
  const pinned = [{ id: "rail", edge: "left", size: 100, rail: [{ pages: true }] }];
  const cards = [{ id: "all", widget: "a/card", at: [0, 0, 8, 4] }];
  const grid = { columns: 8, rows: 4, gap: 10, pad: 0 };
  const doc = { size: all, grid, pages: [{ id: "one", title: "One", cards }], pinned } as unknown as Screen;
  const item = place(doc, doc.pages[0], all).find(({ card }) => card.id === "all");
  expect(item?.box).toEqual({ left: 110, top: 0, width: 690, height: 480 });
});

it("keeps a theme's effects off a cover, on the page and on a rail", () => {
  const widgets = {
    "a/cover": { view: { image: "this.cover", style: "artwork" } },
    "a/plain": { view: { text: "One" } },
  };
  const card = (id: string, name: string) => ({ id, widget: `a/${name}`, at: [0, 0, 1, 1] });
  const rail = [
    { id: "small", widget: "a/cover" },
    { id: "other", widget: "a/plain" },
  ];
  const doc = {
    size: all,
    grid: { columns: 8, rows: 4 },
    pages: [{ id: "one", title: "One", cards: [card("big", "cover"), card("text", "plain")] }],
    pinned: [{ id: "rail", edge: "left", size: 100, rail }],
  } as unknown as Screen;
  const items = place(doc, doc.pages[0], all, { widgets: widgets as unknown as Record<string, Widget> });
  expect(items.filter(({ isClear }) => isClear).map(({ card }) => card.id)).toEqual(["big", "small"]);
});
