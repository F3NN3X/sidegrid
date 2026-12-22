import { expect, it, vi } from "vitest";
import type { Card, Screen, Widget } from "../../../formats/types.ts";
import { overlapsOf } from "../../draw/cards.ts";
import { Files } from "../../files/files.ts";
import { madeServer, madeStorage, numbers } from "../../files/made-up.ts";
import { Unsaved } from "../../files/unsaved.ts";
import { placeCards } from "../place/changes.ts";
import { lyingOf } from "../place/ground.ts";
import { type AllLand, type At, dropAll, type Ground, type Side, seekAll } from "../place/rules.ts";
import {
  comeOn,
  copyCards,
  hideCards,
  lockCards,
  moveCards,
  onNewPage,
  removeCards,
  showCards,
  showOn,
} from "./changes.ts";
import { like } from "./like.ts";

const [COLUMNS, ROWS] = [12, 10];
const PINNED: At = [10, 0, 2, 2];
const card = (id: string, at: At, more: Partial<Card> = {}): Card => ({
  id,
  widget: "sidegrid/value",
  at,
  settings: { of: id },
  ...more,
});
const FIVE = ["a", "b", "c", "d", "e"];
const screen = {
  title: "Desk",
  grid: { columns: COLUMNS, rows: ROWS },
  pages: [
    {
      id: "one",
      title: "First",
      cards: [
        card("a", [0, 0, 2, 2]),
        card("stays", [6, 6, 3, 3]),
        card("b", [2, 0, 2, 2]),
        card("c", [0, 2, 4, 1]),
        card("d", [4, 0, 2, 3]),
        card("e", [0, 3, 3, 2]),
      ],
    },
    { id: "two", title: "Second", cards: [card("a-2", [0, 0, 4, 4])] },
    { id: "full", title: "Third", cards: [card("all", [0, 2, 12, 8])] },
  ],
  pinned: [{ id: "pin", at: PINNED }],
} as unknown as Screen;

async function opened(first = screen) {
  const server = madeServer();
  server.doc = first;
  const files = new Files(server, new Unsaved(madeStorage(), undefined));
  const doc = files.open("screens", "desk", undefined, overlapsOf);
  await vi.waitFor(() => expect(doc.state().is).toBe("saved"), { interval: 1 });
  return { doc, server, files, now: () => doc.state().doc as Screen };
}
const saved = ({ doc }: Pick<Awaited<ReturnType<typeof opened>>, "doc">) =>
  vi.waitFor(() => expect(doc.state().is).toBe("saved"), { interval: 1 });
const cardsOf = (doc: Screen, page = 0) => (doc.pages[page] as Screen["pages"][0]).cards;
const allIds = (doc: Screen) => doc.pages.flatMap(({ cards }) => cards.map(({ id }) => id));

it("moves five to another page in one step, and one undo brings them back in their places", async () => {
  const { doc, now } = await opened();
  doc.change(moveCards("one", "two", FIVE));
  expect(cardsOf(now()).map(({ id }) => id)).toEqual(["stays"]);
  expect(cardsOf(now(), 1).map(({ id }) => id)).toEqual(["a-2", ...FIVE]);
  expect(overlapsOf(now())).toEqual([]);
  // As they lay to each other.
  const [a, b] = cardsOf(now(), 1).slice(1) as [Card, Card];
  expect([b.at[0] - a.at[0], b.at[1] - a.at[1]]).toEqual([2, 0]);
  doc.undo();
  expect(now()).toEqual(screen);
  expect(doc.state().canUndo).toBe(false);
  doc.change(onNewPage((page) => moveCards("one", page, FIVE)));
  expect(now().pages).toHaveLength(4);
  // Alone there, each is where it was.
  expect(cardsOf(now(), 3)).toEqual(cardsOf(screen).filter(({ id }) => id !== "stays"));
  doc.undo();
  expect(now()).toEqual(screen);
});

it("moves none when not all have room, says how many would, and leaves a locked one where it is", async () => {
  const { doc, now } = await opened();
  const five = cardsOf(screen).filter(({ id }) => FIVE.includes(id));
  // Two rows of ten are free there: one needs three, and another four beside each other.
  expect(comeOn(screen, screen.pages[2] as Screen["pages"][0], five)).toEqual({ fit: 3 });
  doc.change(moveCards("one", "full", FIVE));
  doc.change(copyCards("full", five));
  expect(now()).toEqual(screen);

  doc.change(lockCards(["b"], true));
  const locked = now();
  doc.change(moveCards("one", "two", FIVE));
  doc.change(removeCards("one", FIVE));
  doc.change(placeCards("one", [{ id: "b", at: [2, 7, 2, 2] }]));
  expect(now()).toBe(locked);
  doc.change(lockCards(["b"], false));
  expect(now()).toEqual(screen);
  doc.change(removeCards("one", FIVE));
  expect(allIds(now())).toEqual(["stays", "a-2", "all"]);
  doc.undo();
  expect(now()).toEqual(screen);
});

it("gives each copy an id that nobody on the screen has", async () => {
  const { doc, now } = await opened();
  const [a, , b] = cardsOf(screen) as [Card, Card, Card];
  doc.change(copyCards("two", [a, { ...b, id: "pin", locked: true, off: true }]));
  expect(cardsOf(now(), 1).map(({ id }) => id)).toEqual(["a-2", "a-3", "pin-2"]);
  expect(cardsOf(now(), 1)[2]).not.toHaveProperty("locked");
  expect(cardsOf(now(), 1)[2]).not.toHaveProperty("off");
  for (let i = 0; i < 3; i++) doc.change(copyCards("one", [a, a]));
  expect(new Set(allIds(now())).size).toBe(allIds(now()).length);
  expect(overlapsOf(now())).toEqual([]);
});

it("doubles nothing and puts nothing back that somebody else changed in the middle", async () => {
  const all = await opened();
  const { doc, server, files, now } = all;
  const theirs = async (change: (doc: Screen) => Screen | undefined) => {
    server.put((doc) => change(doc) as Screen);
    files.told("screens", "desk", server.version());
    await saved(all);
  };
  // The save is on its way when another window takes one of them away.
  server.next = (save) => {
    server.put((doc) => removeCards("one", ["c"])(doc) as Screen);
    return save();
  };
  doc.change(moveCards("one", "two", FIVE));
  await saved(all);
  expect(allIds(now()).sort()).toEqual(["a", "a-2", "all", "b", "d", "e", "stays"]);
  expect(cardsOf(now(), 1).map(({ id }) => id)).toEqual(["a-2"]);
  expect(doc.state().said?.about).toBe("dropped");

  // Undone after somebody took one of them away on the other page: that one doesn't come back, and none is there twice.
  const four = FIVE.filter((id) => id !== "c");
  doc.change(moveCards("one", "two", four));
  await saved(all);
  await theirs(removeCards("two", ["a"]));
  doc.undo();
  await saved(all);
  expect(allIds(now()).sort()).toEqual(["a-2", "all", "b", "d", "e", "stays"]);
  expect(cardsOf(now()).map(({ id }) => id)).toEqual(["stays", "b", "d", "e"]);
  expect(server.doc).toEqual(now());
});

it("shows a hidden card where it was, or where there is room now", async () => {
  const { doc, now } = await opened();
  doc.change(hideCards(["a", "b"]));
  doc.change(showCards("one", ["a", "b"]));
  expect(now()).toEqual(screen);
  doc.change(hideCards(["a"]));
  doc.change(placeCards("one", [{ id: "b", at: [0, 0, 2, 2] }]));
  doc.change(showCards("one", ["a"]));
  expect(cardsOf(now())[0]).toMatchObject({ id: "a", at: [2, 0, 2, 2] });
  expect(overlapsOf(now())).toEqual([]);
});

it("shows a locked card only where it was, and others beside it", async () => {
  const { doc, now } = await opened();
  doc.change(lockCards(["a"], true));
  doc.change(hideCards(["a", "b"]));
  doc.change(placeCards("one", [{ id: "d", at: [2, 0, 2, 2] }]));
  // The place of b is taken, and the one of a isn't.
  doc.change(showCards("one", ["a", "b"]));
  expect(cardsOf(now())[0]).toEqual({ ...cardsOf(screen)[0], locked: true });
  expect(cardsOf(now())[2]?.at).not.toEqual([2, 0, 2, 2]);
  expect(cardsOf(now())[2]).not.toHaveProperty("off");
  expect(overlapsOf(now())).toEqual([]);

  doc.change(hideCards(["a", "b"]));
  doc.change(placeCards("one", [{ id: "d", at: [0, 0, 2, 2] }]));
  const before = now();
  const [a, , b] = cardsOf(before) as [Card, Card, Card];
  expect(showOn(before, before.pages[0], [a, b])).toMatchObject({ taken: [{ id: "a" }] });
  doc.change(showCards("one", ["a", "b"]));
  expect(now()).toBe(before);
  doc.change(lockCards(["a"], false));
  doc.change(showCards("one", ["a"]));
  expect(cardsOf(now())[0]).not.toHaveProperty("off");
  expect(overlapsOf(now())).toEqual([]);
});

it("never puts any on each other or loses one in a thousand moves of several, and moves no locked one", async () => {
  const SIDES: Side[] = ["left", "right", "above", "below"];
  const locked = { ...screen, pages: screen.pages.map((page) => ({ ...page, cards: [...page.cards] })) } as Screen;
  cardsOf(locked)[1] = card("stays", [6, 6, 3, 3], { locked: true });
  let { doc, now } = await opened(locked);
  const any = numbers(5);
  const kinds = new Map<string, number>();
  let was = [now()];
  for (let turn = 0; turn < 1000; turn++) {
    const ground: Ground = {
      columns: COLUMNS,
      rows: ROWS,
      cards: cardsOf(now()).map(lyingOf),
      pinned: [PINNED],
      works: () => true,
    };
    const ids = FIVE.filter(() => any(3) === 0).concat(any(30) === 0 ? ["stays"] : []);
    if (ids.length === 0) continue;
    const found = any(2) ? undefined : seekAll(ground, ids, SIDES[any(4)] as Side);
    const lands: AllLand | undefined =
      typeof found === "object" ? found.lands : dropAll(ground, ids, { x: any(21) - 10, y: any(17) - 8 });
    kinds.set(lands.kind, (kinds.get(lands.kind) ?? 0) + 1);
    if (lands.kind === "no") continue;
    expect(ids).not.toContain("stays");
    const before = now();
    doc.change(placeCards("one", [...lands.to, ...lands.others]));
    for (const { id, at } of lands.to) expect(cardsOf(now()).find((one) => one.id === id)?.at).toEqual(at);
    expect(allIds(now())).toEqual(allIds(before));
    expect(overlapsOf(now())).toEqual([]);
    for (const { at } of cardsOf(now()))
      expect(at[0] >= 0 && at[1] >= 0 && at[0] + at[2] <= COLUMNS && at[1] + at[3] <= ROWS).toBe(true);
    expect(cardsOf(now())[1]).toEqual(cardsOf(locked)[1]);
    if (now() !== before) was.push(now());
    if (was.length < 60) continue;
    for (const one of was.toReversed().slice(1)) {
      doc.undo();
      expect(now()).toEqual(one);
    }
    ({ doc, now } = await opened(locked));
    was = [now()];
  }
  for (const kind of ["free", "swap", "no"]) expect(kinds.get(kind) ?? 0).toBeGreaterThan(10);
});

it("gives another card of its kind the settings and the look, and what it shows only when asked", () => {
  const widget = {
    settings: [
      { id: "value", type: "value", title: "Value" },
      { id: "name", type: "text", title: "Name" },
      { id: "form", type: "choice", title: "Form", options: [{ value: "bar" }, { value: "dial" }], default: "bar" },
      { id: "unit", type: "switch", title: "Unit", default: true },
      { id: "size", type: "number", title: "Size", default: 1 },
    ],
  } as unknown as Widget;
  const from = card("cpu", [0, 0, 2, 2], {
    title: "Processor",
    colors: { accent: "#ff0000" },
    locked: true,
    tap: { page: "two" } as Card["tap"],
    settings: { value: "cpu.load", name: "CPU", form: "dial", size: "wrong", old: 1 },
  });
  const to = card("gpu", [4, 4, 3, 3], {
    title: "Graphics",
    surface: "plain",
    settings: { value: "gpu.load", unit: false, size: 2, theirs: 1 },
  });
  expect(like(from, to, widget, false)).toEqual({
    id: "gpu",
    widget: "sidegrid/value",
    at: [4, 4, 3, 3],
    title: "Graphics",
    colors: { accent: "#ff0000" },
    settings: { value: "gpu.load", form: "dial", size: 2, theirs: 1 },
  });
  expect(like(from, to, widget, true)).toEqual({
    id: "gpu",
    widget: "sidegrid/value",
    at: [4, 4, 3, 3],
    title: "Processor",
    colors: { accent: "#ff0000" },
    settings: { value: "cpu.load", name: "CPU", form: "dial", size: 2, theirs: 1 },
  });
});

it("never gives another card what a touch does, nor its icon or its list unless asked", () => {
  const list = { id: "keys", type: "list", title: "Keys", fields: [{ id: "press", type: "action", title: "Press" }] };
  const widget = {
    settings: [
      { id: "press", type: "action", title: "Press" },
      { id: "sign", type: "icon", title: "Icon", default: "star" },
      list,
    ],
  } as unknown as Widget;
  const theirs = { press: { page: "two" }, sign: "moon", keys: [{ press: { page: "two" } }] };
  const own = { press: { page: "one" }, sign: "sun", keys: [{ press: { page: "one" } }] };
  const from = card("from", [0, 0, 2, 2], { settings: theirs as Card["settings"] });
  const to = card("to", [2, 0, 2, 2], { settings: own as Card["settings"] });
  expect(like(from, to, widget, false)).toEqual(to);
  expect(like(from, to, widget, true).settings).toEqual({ ...theirs, press: own.press });
  expect(like(from, { ...to, settings: undefined }, widget, true).settings).not.toHaveProperty("press");
});
