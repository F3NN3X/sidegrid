// Nothing pinned is lost in Edit: everything that is pinned on the screens there are, opened in its editor, changed and put back, is the
// same file. And what makes room for itself never lies on a card.
import { expect, it, vi } from "vitest";
import type { Card, Pinned, Screen } from "../../../formats/types.ts";
import { overlapsOf } from "../../draw/cards.ts";
import type { Change } from "../../files/document.ts";
import { put as setField } from "../../files/fields.ts";
import { Files } from "../../files/files.ts";
import { madeServer, madeStorage } from "../../files/made-up.ts";
import { back, diff, put } from "../../files/parts.ts";
import { Unsaved } from "../../files/unsaved.ts";
import { onCard } from "../card/changes.ts";
import { onCards } from "../several/changes.ts";
import {
  addItems,
  layerFrom,
  moveTo,
  onItem,
  orderOn,
  pinCards,
  placeItems,
  removeItems,
  setFloats,
  setLayerOn,
  setPages,
  unpin,
} from "./changes.ts";
import { sizeOf } from "./edges.ts";
import { comesBack, type Edge, floats, inWayOf, layerCards } from "./items.ts";

const FILES = import.meta.glob<string>(
  ["../../../../builtin/screens/*/screen.json", "../../../../crates/*/tests/fixtures/packages/*/screens/*/screen.json"],
  { eager: true, import: "default", query: "?raw" },
);
const items = Object.entries(FILES).flatMap(([path, text]) => {
  const { pinned = [] } = JSON.parse(text) as Screen;
  return pinned.map((item): [string, string, string] => [path.split("/").slice(-4, -1).join("/"), item.id, text]);
});
const written = (doc: unknown) => JSON.stringify(doc);
const EDGES: Edge[] = ["left", "right", "top", "bottom"];

it.each(items)("%s: %s is the same file after its editor", (_, id, text) => {
  const screen = JSON.parse(text) as Screen;
  const item = screen.pinned?.find((one) => one.id === id) as Pinned;
  layerCards(screen);
  // Each control, left at what it says.
  const { edge, size = 0, inset, name, drawer, pages, mode, at } = item;
  const nothing: Change<Screen>[] = [
    setFloats(id, floats(item)),
    setPages(id, pages),
    onItem(id, (now) => setField(now, "name", name)),
    onItem(id, (now) => setField(now, "inset", inset)),
    onItem(id, (now) => setField(now, "drawer", drawer)),
    onCard(id, (card) => card),
    onCards([id], (card) => card),
    edge ? moveTo(id, { edge, size }) : moveTo(id, { at: at as Card["at"] }),
    ...(edge ? [sizeOf(id, size)] : [placeItems([{ id, at: at as Card["at"] }])]),
  ];
  for (const change of nothing) expect(written(change(screen) ?? screen)).toBe(written(JSON.parse(text)));

  // Each of them changed, and taken back with one undo.
  const changes: Change<Screen>[] = [
    ...EDGES.map((to) => moveTo(id, { edge: to, size: 60 })),
    ...EDGES.map((to) => orderOn(id, { edge: to, size: 60 }, undefined)),
    moveTo(id, { at: [0, 0, 1, 1] }),
    sizeOf(id, size + 7),
    setFloats(id, mode !== "float"),
    setPages(id, pages ? undefined : [screen.pages[0].id]),
    onItem(id, (now) => setField(now, "inset", (inset ?? 0) + 3)),
    onItem(id, (now) => setField(now, "name", "Another")),
    onCard(id, (card) => setField(card, "opacity", 40)),
    removeItems([id]),
    addItems([item]),
  ];
  let count = 0;
  for (const change of changes) {
    const next = change(screen);
    if (!next || written(next) === written(screen)) continue;
    count++;
    expect(written(put(back(diff(screen, next)), next, true).doc)).toBe(written(JSON.parse(text)));
    // Everything else about it is as it was.
    const now = next.pinned?.find((one) => one.id === id);
    if (now) for (const key of ["settings", "rail", "tap", "colors"] as const) expect(now[key]).toEqual(item[key]);
  }
  expect(count).toBeGreaterThan(5);
  expect(written(screen)).toBe(written(JSON.parse(text)));
});

const card = (id: string, at: Card["at"], more?: Partial<Card>): Card => ({
  id,
  widget: "sidegrid/value",
  at,
  ...more,
});
const screen = (pages: Card[][], pinned?: Pinned[]) =>
  ({
    format: 1,
    title: "One",
    size: { width: 1200, height: 480 },
    grid: { columns: 6, rows: 4 },
    theme: "sidegrid/classic",
    pages: pages.map((cards, i) => ({ id: `page-${i}`, title: `Page ${i}`, cards })),
    ...(pinned && { pinned }),
  }) as Screen;

it("pins a card with all that was chosen for it, and unpins it again as it was", () => {
  const own = card("a", [0, 0, 2, 2], { title: "A", settings: { value: "cpu.load" }, tap: { page: "page-1" } });
  const doc = screen([[own, card("b", [2, 0, 1, 1])], [card("c", [4, 2, 1, 1])]]);
  const pinned = pinCards("page-0", new Map([["a", { edge: "bottom", size: 90 } as const]]))(doc) as Screen;
  expect(pinned.pages[0].cards.map(({ id }) => id)).toEqual(["b"]);
  expect(pinned.pinned).toMatchObject([{ id: "a", title: "A", edge: "bottom", size: 90, tap: { page: "page-1" } }]);
  const back = unpin("page-0", [{ id: "a", at: own.at }], 80)(pinned) as Screen;
  expect(back.pinned).toBeUndefined();
  expect(back.pages[0].cards.find(({ id }) => id === "a")).toEqual(own);
});

it("pins a card without its condition and its swipe, which nothing pinned has", () => {
  const swipe = { left: { page: "next" } } as Card["swipe"];
  const own = card("a", [0, 0, 2, 2], { when: "game.running", closes: true, swipe });
  const pinned = pinCards("page-0", new Map([["a", { edge: "bottom", size: 90 } as const]]))(screen([[own]])) as Screen;
  expect(pinned.pinned).toEqual([{ id: "a", widget: "sidegrid/value", edge: "bottom", size: 90 }]);
});

it("never lays what makes room on a card, or anything in place on another one", () => {
  const doc = screen([[card("a", [0, 0, 2, 2])], [card("b", [0, 0, 6, 4])]]);
  const inPlace = pinCards("page-0", new Map([["a", { at: [0, 0, 2, 2] } as const]]))(doc) as Screen;
  // The other page has a card in those cells, so it lies over that.
  expect(inPlace.pinned?.[0]?.mode).toBe("float");
  expect(setFloats("a", false)(inPlace)).toBeUndefined();
  const two = addItems([{ id: "a", widget: "sidegrid/value", at: [0, 0, 2, 2] }])(inPlace) as Screen;
  expect(two.pinned?.[1]?.id).toBe("a-2");
  for (const item of two.pinned ?? []) expect(inWayOf(two, item)).toEqual([]);
  expect(placeItems([{ id: "a-2", at: [1, 1, 2, 2] }])(two)).toBeUndefined();
});

it("never puts two pinned things on each other with an undo", async () => {
  const x: Pinned = { id: "x", widget: "sidegrid/value", at: [0, 0, 6, 2] };
  const server = madeServer();
  server.doc = screen([[]], [x]);
  const opened = async () => {
    const file = new Files(server, new Unsaved(madeStorage(), undefined)).open(
      "screens",
      "desk",
      undefined,
      overlapsOf,
    );
    file.comesBack = comesBack;
    await vi.waitFor(() => expect(file.state().is).toBe("saved"), { interval: 1 });
    return file;
  };
  for (const [size, at] of [
    // There is room beside it, and then there is none.
    [2, [0, 2, 6, 2]],
    [4, undefined],
  ] as const) {
    server.doc = screen([[]], [x]);
    const [one, two] = [await opened(), await opened()];
    one.change(removeItems(["x"]));
    await one.flush();
    two.told("?");
    await vi.waitFor(() => expect(two.state().doc?.pinned).toBeUndefined(), { interval: 1 });
    two.change(addItems([{ id: "y", widget: "sidegrid/value", at: [0, 0, 6, size] }]));
    await two.flush();
    one.told("?");
    await vi.waitFor(() => expect(one.state().doc?.pinned?.[0]?.id).toBe("y"), { interval: 1 });
    one.undo();
    const now = one.state().doc as Screen;
    expect(overlapsOf(now)).toEqual([]);
    expect(now.pinned?.find(({ id }) => id === "x")?.at).toEqual(at);
    expect(one.state().said?.about === "left").toBe(at === undefined);
  }
});

it("lays what makes room over the cards of a page that has it again", () => {
  const pinned: Pinned[] = [{ id: "x", widget: "sidegrid/value", at: [0, 0, 2, 2] }];
  const off = setLayerOn("page-0", false)(screen([[], []], pinned)) as Screen;
  const taken = { ...off, pages: [{ ...off.pages[0], cards: [card("a", [1, 1, 2, 2])] }, off.pages[1]] } as Screen;
  const on = setLayerOn("page-0", true)(taken) as Screen;
  expect(on.pinned).toEqual([{ ...pinned[0], mode: "float" }]);
  // Where nothing is in its way it is as it was.
  expect(setLayerOn("page-0", true)(off)?.pinned).toEqual(pinned);
});

it("pins on another screen only what works there", () => {
  const from = screen(
    [[], []],
    [
      {
        id: "rail",
        edge: "left",
        size: 80,
        rail: [{ pages: true }, { id: "key", title: "Go", icon: "home", tap: { page: "page-1" } }],
      },
      { id: "only", widget: "sidegrid/value", edge: "top", size: 60, pages: ["page-1"] },
      {
        id: "keys",
        widget: "sidegrid/buttons",
        edge: "top",
        size: 60,
        settings: {
          keys: [
            { title: "Go", tap: { page: "page-1" } },
            { title: "Stay", tap: { page: "page-0" } },
          ],
        },
      },
      { id: "taken", widget: "sidegrid/value", at: [0, 0, 1, 1] },
    ],
  );
  const to = layerFrom(from)(screen([[card("taken", [0, 0, 1, 1])]])) as Screen;
  expect(to.pinned?.map(({ id }) => id)).toEqual(["rail", "keys", "taken-2"]);
  expect(to.pinned?.[1]?.settings).toEqual({ keys: [{ title: "Stay", tap: { page: "page-0" } }] });
  // A key with nothing to do would have the file refused.
  expect(to.pinned?.[0]?.rail).toEqual([{ pages: true }]);
  for (const item of to.pinned ?? []) expect(inWayOf(to, item)).toEqual([]);
});
