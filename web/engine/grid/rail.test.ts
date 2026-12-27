// Where things lie on a rail, and that one without anything to show takes no room.
import { expect, it } from "vitest";
import type { Page, Pinned, RailItem, Screen } from "../../formats/types";
import { drawersOn, place } from "./place";
import { spotsOf } from "./rail";
import { pageOver, together } from "./together";

const page = (id: string, under?: string): Page => ({ id, title: id, cards: [], ...(under && { under }) });
const key = (id: string, half?: boolean): RailItem => ({
  id,
  title: id,
  icon: "star",
  tap: { do: "screen.lock" },
  ...(half && { half }),
});
const pages = [page("home"), page("sound"), page("mixer", "sound"), page("mics", "sound")];
const all: RailItem = { pages: true };
const belongs: RailItem = { pages: true, which: "together" };

function on(rail: RailItem[], { shown = pages[0], width = 120, style, least }: About = {}) {
  const box = { left: 0, top: 0, width, height: 600 };
  return spotsOf(rail, pages, { edge: "left", style, shown, box, px: 1, least: () => least });
}
interface About {
  shown?: Page;
  width?: number;
  style?: Pinned["style"];
  /** The least height of each widget. */
  least?: number;
}

it("gives a page under another one its key only beside those it belongs with", () => {
  const ids = (item: RailItem, shown: Page) => on([item], { shown }).map((one) => [one.page?.id, one.isShown]);
  const [home, sound, mixer] = pages;
  expect(ids(all, home).map(([id]) => id)).toEqual(["home", "sound"]);
  expect(ids(all, mixer)).toEqual([
    ["home", false],
    ["sound", true],
  ]);
  const three = (marked: string) => ["sound", "mixer", "mics"].map((id) => [id, id === marked]);
  expect(ids(belongs, mixer)).toEqual(three("mixer"));
  expect(ids(belongs, sound)).toEqual(three("sound"));
  expect(ids(belongs, home)).toEqual([]);
});

it("counts a ring, two levels and a page that isn't there as none", () => {
  const ring = [page("a", "b"), page("b", "a"), page("c", "c"), page("d", "gone")];
  for (const one of ring) {
    expect(pageOver(one, ring)).toBeUndefined();
    expect(together(one, ring)).toEqual([]);
  }
  const deep = [page("a"), page("b", "a"), page("c", "b")];
  expect(deep.map((one) => pageOver(one, deep)?.id)).toEqual([undefined, "a", undefined]);
});

it("takes no room for a rail without anything to show, and leaves every other as it was", () => {
  const screen = (rail: RailItem[]) =>
    ({
      format: 1,
      title: "One",
      size: { width: 1000, height: 600 },
      grid: { columns: 1, rows: 1, gap: 0, pad: 0 },
      theme: "sidegrid/classic",
      pages: pages.map((one) => ({ ...one, cards: [{ id: `on-${one.id}`, widget: "a/b", at: [0, 0, 1, 1] }] })),
      pinned: [{ id: "rail", edge: "right", size: 100, rail }],
    }) as unknown as Screen;
  const placed = (rail: RailItem[], at: number) => {
    const doc = screen(rail);
    const items = place(doc, doc.pages[at] as Page, doc.size);
    return [items.length, items[0]?.box.width];
  };
  expect(placed([belongs, { space: true }], 0)).toEqual([1, 1000]);
  expect(placed([belongs], 2)).toEqual([2, 900]);
  expect(placed([belongs, key("a")], 0)).toEqual([2, 900]);
  // As it was before there were pages that belong together.
  expect(placed([{ space: true }], 0)).toEqual([2, 900]);
});

it("has nothing to swipe in from an edge where its rail has nothing to show", () => {
  const from = (at: number, item: Partial<Pinned> = {}) => {
    const pinned = [{ id: "rail", edge: "right", size: 100, drawer: true, rail: [belongs], ...item }];
    return drawersOn({ pages, pinned } as unknown as Screen, pages[at] as Page, {});
  };
  expect(from(0)).toEqual([]);
  expect(from(2)).toEqual(["right"]);
  expect(from(0, { rail: [all] })).toEqual(["right"]);
  expect(from(2, { drawer: undefined })).toEqual([]);
});

it("puts two half keys side by side, one alone in the middle, and those too small for a finger under each other", () => {
  const rail = [key("a", true), key("b", true), key("c", true)];
  const [a, b, c] = on(rail).map(({ box }) => box);
  expect([a.top, a.width]).toEqual([b.top, b.width]);
  expect(b.left - a.left - a.width).toBe(6);
  expect(a.left + b.left + b.width).toBe(120);
  expect(c.left + c.width / 2).toBe(60);
  expect(c.top).toBe(a.top + a.height + 6);
  const small = on(rail, { width: 80 }).map(({ box }) => box);
  expect(small.map(({ left, width, height }) => [left, width, height])).toEqual(Array(3).fill([8, 64, 40]));
  expect(new Set(small.map(({ top }) => top)).size).toBe(3);
});

it("stands the keys where they were asked to, and never beside a space", () => {
  const rail = [key("a"), key("b"), key("c")];
  const ends = (stand: "start" | "middle" | "end" | "spread", items = rail) => {
    const boxes = on(items, { style: { stand } }).map(({ box }) => box);
    const last = boxes.at(-1);
    return [boxes[0].top, last && 600 - last.top - last.height];
  };
  expect(ends("start")[0]).toBe(8);
  expect(ends("end")[1]).toBe(8);
  expect(ends("spread")).toEqual([8, 8]);
  const [above, below] = ends("middle");
  expect(above).toBe(below);
  expect(ends("middle", [key("a"), { space: true }, key("b")])).toEqual([8, 8]);
  // More than there is room for is scrolled, wherever they stand.
  const many = Array.from({ length: 20 }, (_, i) => key(`k-${i}`));
  expect(on(many, { style: { stand: "end" } })[0]?.box.top).toBe(8);
});

it("shares what a full rail lacks between its widgets and its keys", () => {
  const rail: RailItem[] = [...["a", "b", "c", "d", "e"].map((id) => key(id)), { id: "wide", widget: "a/b" }];
  const longOf = (width: number) => {
    const spots = on(rail, { width, least: 130 });
    return [spots[0], spots[5]].map((one) => Math.round(one?.box.height ?? 0));
  };
  const [[, whole], [short, given]] = [longOf(80), longOf(107)];
  expect(whole).toBe(130);
  // More than the 75 px it could be: a key is shorter for it, and still enough for a finger.
  expect(given).toBeGreaterThan(105);
  expect(short).toBeGreaterThan(40);
  expect(short).toBeLessThan(91);
});

it("keeps the keys of a full rail apart for a finger as long as its widget can give", () => {
  const lengths = (count: number) => {
    const keys = Array.from({ length: count }, (_, i) => key(`k${i}`));
    const spots = on([...keys, { id: "wide", widget: "a/b" }], { width: 80, least: 130 });
    return [spots[0], spots[count]].map((one) => Math.round(one?.box.height ?? 0));
  };
  // Beside ten keys the widget gives all it has before one of them is shorter than 48 px, and beside twelve they give the rest.
  expect(lengths(9)).toEqual([50, 80]);
  expect(lengths(10)).toEqual([48, 45]);
  expect(lengths(12)).toEqual([40, 45]);
});
