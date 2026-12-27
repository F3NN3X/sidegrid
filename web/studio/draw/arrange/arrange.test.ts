import { expect, it } from "vitest";
import type { Size } from "../../../engine/grid/place.ts";
import type { Card, Page, Pinned, Screen, Widget } from "../../../formats/types.ts";
import { numbers } from "../../files/made-up.ts";
import { type Boxes, boxesOn } from "../boxes.ts";
import { clash, goesOut, meets, overlapsOf } from "../cards.ts";
import { hasLeast } from "../room.ts";
import { arrange, keep } from "./arrange.ts";

import { lying } from "./lying.ts";

const found = import.meta.glob<Widget>("../../../../builtin/widgets/*/widget.json", { eager: true, import: "default" });
const widgets = Object.fromEntries(
  Object.entries(found).map(([path, widget]) => [`sidegrid/${path.split("/").at(-2)}`, widget]),
);
const names = Object.keys(widgets);
const SIZES = [
  [1920, 1080],
  [1080, 1920],
  [1920, 550],
  [800, 480],
  [480, 800],
  [1280, 720],
  [3840, 1100],
  [320, 240],
];

const any = numbers(5);
const oneOf = <T>(all: readonly T[]) => all[any(all.length)] as T;
const sizeOf = () => {
  const [width = 0, height = 0] = oneOf(SIZES);
  return { width, height };
};

/** With cards wherever there is room, or now and then on each other as in a file that was changed by hand. */
function madeUp(n: number): Screen {
  const grid = { columns: 2 + any(14), rows: 2 + any(14), gap: any(20), pad: any(20) };
  const place = (most: number): Card["at"] => {
    const [w, h] = [1 + any(Math.min(most, grid.columns)), 1 + any(Math.min(most, grid.rows))];
    return [any(grid.columns - w + 1), any(grid.rows - h + 1), w, h];
  };
  const isMessy = any(10) === 0;
  // Two that lie on each other are in no file: the checker refuses that.
  const pinned = (
    [
      ...(any(2)
        ? [{ id: "rail", edge: oneOf(["left", "top", "bottom"] as const), size: 64, rail: [{ pages: true }] }]
        : []),
      ...Array.from({ length: any(3) ? 0 : 1 + any(6) }, (_, i) => ({
        id: `pin-${i}`,
        widget: oneOf(names),
        at: place(3),
        ...(any(2) && { pages: ["page-0"] }),
      })),
    ] as Pinned[]
  ).filter((one, i, all) => !all.slice(0, i).some((other) => clash(one, other)));
  const pages = Array.from({ length: 1 + any(3) }, (_, p): Page => {
    const page: Page = { id: `page-${p}`, title: `Page ${p}`, cards: [], background: { color: "#112233" } };
    for (let i = any(16); i > 0; i--) {
      const card: Card = { id: `card-${p}-${i}`, widget: oneOf(names), at: place(7), settings: { of: i } };
      if (any(8) === 0) card.off = true;
      const next = { ...page, cards: [...page.cards, card] };
      const asked = { grid, pinned, pages: [next] } as unknown as Screen;
      if (isMessy || overlapsOf(asked).length === 0) page.cards.push(card);
    }
    return page;
  });
  const rules = [{ id: "rule", when: "cpu.load", page: "page-0" }];
  const more = { background: { color: "#000000" }, rules, pinned };
  return { format: 1, title: `Screen ${n}`, size: sizeOf(), grid, theme: "sidegrid/classic", pages, ...more } as Screen;
}

/** Any place in the cells that nothing pinned takes, that is so large. */
function roomWhere({ grid: { columns, rows } }: Screen, { pinned, boxOf }: Boxes, { width, height }: Size) {
  for (let y = 0; y < rows; y++)
    for (let x = 0; x < columns; x++) {
      // Only as wide and as high as it has to be: more would meet more.
      let [w, h] = [1, 1];
      while (x + w < columns && boxOf([x, y, w, 1]).width < width) w++;
      while (y + h < rows && boxOf([x, y, 1, h]).height < height) h++;
      const [at, box]: [Card["at"], Size] = [[x, y, w, h], boxOf([x, y, w, h])];
      if (box.width >= width && box.height >= height && !pinned.some((one) => meets(one, at))) return at;
    }
  return undefined;
}

const cardsOf = ({ pages }: Pick<Screen, "pages">) => pages.flatMap(({ cards }) => cards);
/** All that a card is but for where it lies. */
const without = ({ at: _, ...card }: Card) => card;
const byId = (a: { id: string }, b: { id: string }) => a.id.localeCompare(b.id);

it("has every card of 1,200 screens in another size, none on another and none too small", () => {
  const seen = { arranged: 0, split: 0, small: 0 };
  for (let n = 0; n < 1200; n++) {
    const from = madeUp(n);
    const [before, size] = [structuredClone(from), sizeOf()];
    const found = arrange(from, size, widgets);
    expect(from).toEqual(before);
    if (!("screen" in found)) {
      // Only where something pinned leaves no room at all.
      expect(from.pinned?.some(({ at }) => at)).toBe(true);
      continue;
    }
    seen.arranged++;
    const { screen, split, small } = found;
    if (split.length > 0) seen.split++;
    if (small.length > 0) seen.small++;

    expect(screen.size).toEqual(size);
    expect(cardsOf(screen).map(without).sort(byId)).toEqual(cardsOf(from).map(without).sort(byId));
    expect(overlapsOf(screen), `screen ${n}`).toEqual([]);
    expect(cardsOf(screen).every(({ at }) => at[2] > 0 && at[3] > 0 && !goesOut(screen.grid, at))).toBe(true);
    // The rest comes along, and a new page is like the one it was split from.
    expect(screen.rules).toEqual(from.rules);
    expect(screen.background).toEqual(from.background);
    expect(screen.pages.every(({ background }) => background !== undefined)).toBe(true);
    expect(new Set(screen.pages.map(({ id }) => id)).size).toBe(screen.pages.length);
    expect(screen.pages.length).toBe(from.pages.length + split.reduce((sum, { pages }) => sum + pages - 1, 0));

    for (const page of screen.pages) {
      const boxes = boxesOn({ screen, page, drawn: { own: { widgets } } });
      const all = { drawn: { own: { widgets } }, around: { widgets: new Map() } };
      for (const card of page.cards.filter(({ off }) => !off)) {
        if (hasLeast(all, boxes, card.widget, card.at)) continue;
        // It has no room anywhere in this size, not even with the page for itself: then that is said.
        expect(small).toContain(card);
        const { width = 0, height = 0 } = widgets[card.widget]?.size?.min ?? {};
        expect(
          roomWhere(screen, boxes, { width: width + 2, height: height + 2 }),
          `${n} ${card.widget}`,
        ).toBeUndefined();
      }
    }
  }
  // It has tried all of that.
  expect(seen.arranged).toBeGreaterThan(900);
  expect(seen.split).toBeGreaterThan(100);
  expect(seen.small).toBeGreaterThan(5);
  // A thousand takes seconds, and more on a busy PC.
}, 60_000);

it("stays as it lies in the same shape, and keeps the order in another one", () => {
  const card = (id: string, at: Card["at"]): Card => ({ id, widget: `sidegrid/${id}`, at });
  const cards = [
    card("clock", [0, 0, 6, 6]),
    card("cpu", [6, 0, 6, 6]),
    card("memory", [0, 6, 6, 6]),
    card("fps", [6, 6, 6, 6]),
  ];
  const from = {
    size: { width: 1920, height: 1080 },
    grid: { columns: 12, rows: 12 },
    pages: [{ id: "main", title: "Main", cards }],
  } as unknown as Screen;
  const as = (width: number, height: number) =>
    (arrange(from, { width, height }, widgets) as { screen: Screen }).screen;
  expect(as(1280, 720).pages).toEqual(from.pages);
  expect(as(480, 1920).pages[0].cards.map(({ id }) => id)).toEqual(["clock", "cpu", "memory", "fps"]);
  const tops = as(480, 1920).pages[0].cards.map(({ at }) => at[1]);
  expect(tops).toEqual(tops.toSorted((a, b) => a - b));
});

it("keeps pages that belong together so when one of them becomes several", () => {
  const many = (page: string) =>
    Array.from({ length: 24 }, (_, i): Card => {
      return { id: `${page}-${i}`, widget: "sidegrid/cpu", at: [(i % 8) * 2, Math.floor(i / 8) * 4, 2, 4] };
    });
  const page = (id: string, under?: string) => ({ id, title: id, cards: many(id), ...(under && { under }) });
  const from = {
    size: { width: 3840, height: 1100 },
    grid: { columns: 16, rows: 12 },
    pages: [page("sound"), page("mixer", "sound"), page("games")],
  } as unknown as Screen;
  const found = arrange(from, { width: 800, height: 480 }, widgets);
  if (!("screen" in found)) throw new Error(found.why);
  const { pages } = found.screen;
  expect(found.split).toHaveLength(3);
  const groups = pages.map(({ id, under }) => [id.split("-")[0], under]);
  const seen = groups.filter((one, i) => String(one) !== String(groups[i - 1]));
  expect(seen).toEqual([
    ["sound", undefined],
    ["sound", "sound"],
    ["mixer", "sound"],
    ["games", undefined],
  ]);
  expect(pages[0]?.id).toBe("sound");
  expect(groups.filter(([id, under]) => id === "sound" && !under)).toHaveLength(1);
  // And in the copy that is saved.
  expect(lying(from, found.screen).pages.map(({ id, under }) => [id.split("-")[0], under])).toEqual(groups);
});

it("has a card where there is room for it beside what is pinned, and not in the largest room", () => {
  const { min } = widgets["sidegrid/agents"]?.size ?? {};
  const from = {
    size: { width: 1920, height: 550 },
    grid: { columns: 12, rows: 12 },
    pinned: [{ id: "clock", widget: "sidegrid/clock", at: [0, 2, 6, 3] }],
    pages: [{ id: "main", title: "Main", cards: [{ id: "agents", widget: "sidegrid/agents", at: [6, 0, 6, 3] }] }],
  } as unknown as Screen;
  const found = arrange(from, { width: 1280, height: 400 }, widgets);
  if (!("screen" in found)) throw new Error(found.why);
  expect(found.small).toEqual([]);
  const [page] = found.screen.pages;
  const box = boxesOn({ screen: found.screen, page, drawn: { own: { widgets } } }).boxes.get("agents");
  expect(box?.width).toBeGreaterThanOrEqual(min?.width ?? Number.NaN);
  expect(box?.height).toBeGreaterThanOrEqual(min?.height ?? Number.NaN);
});

it("doesn't hold up the window with forty cards", () => {
  const cards = Array.from({ length: 40 }, (_, i): Card => {
    return {
      id: `card-${i}`,
      widget: names[i % names.length] as string,
      at: [(i % 8) * 2, Math.floor(i / 8) * 2, 2, 2],
    };
  });
  const from = {
    size: { width: 1920, height: 1080 },
    grid: { columns: 16, rows: 10 },
    pages: [{ id: "main", title: "Main", cards }],
  } as unknown as Screen;
  for (const [width, height] of [...SIZES, [2600, 8000]] as [number, number][]) {
    const start = performance.now();
    arrange(from, { width, height }, widgets);
    // It is about 200 ms. It was 5 to 60 s, and a busy PC is some times as slow.
    expect(performance.now() - start, `${width} × ${height}`).toBeLessThan(3000);
  }
});

it("keeps every card in its cells, and says which of them had room enough before", () => {
  const { height = 0 } = widgets["sidegrid/agents"]?.size?.min ?? {};
  const agents = (id: string, y: number, rows: number): Card => ({
    id,
    widget: "sidegrid/agents",
    at: [0, y, 12, rows],
  });
  const from = {
    size: { width: 1920, height: (height + 20) * 2 },
    grid: { columns: 12, rows: 12 },
    pages: [{ id: "main", title: "Main", cards: [agents("low", 0, 2), agents("high", 2, 7)] }],
  } as unknown as Screen;
  const larger = keep(from, { width: 2560, height: 720 }, widgets);
  expect(larger.screen).toEqual({ ...from, size: { width: 2560, height: 720 } });
  expect(larger.small).toEqual([]);
  const lower = keep(from, { width: 1920, height }, widgets);
  expect(lower.screen.pages).toEqual(from.pages);
  expect(lower.small.map(({ id }) => id)).toEqual(["high"]);
});
