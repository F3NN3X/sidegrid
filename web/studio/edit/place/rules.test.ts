import { expect, it, vi } from "vitest";
import type { Screen } from "../../../formats/types.ts";
import { goesOut, overlapsOf } from "../../draw/cards.ts";
import { Files } from "../../files/files.ts";
import { madeServer, madeStorage, numbers } from "../../files/made-up.ts";
import { Unsaved } from "../../files/unsaved.ts";
import { addCard, placeCards } from "./changes.ts";
import {
  type At,
  drop,
  type Ground,
  type Held,
  type Lands,
  type Lying,
  type Pulled,
  resize,
  type Side,
  seek,
} from "./rules.ts";

const [COLUMNS, ROWS] = [12, 10];
const SIDES: Side[] = ["left", "right", "above", "below"];
const PINNED: At = [10, 0, 2, 2];
const card = (id: string, at: At) => ({ id, widget: `sidegrid/${id}`, at, settings: { of: id } });
const screen = {
  title: "Desk",
  grid: { columns: COLUMNS, rows: ROWS },
  pages: [
    {
      id: "one",
      title: "First",
      cards: [card("a", [0, 0, 4, 5]), card("b", [4, 0, 4, 5]), card("c", [0, 5, 8, 5]), card("d", [8, 4, 4, 6])],
    },
    { id: "two", title: "Second", cards: [card("other", [0, 0, 12, 10])] },
  ],
  pinned: [{ id: "pin", at: PINNED }],
} as unknown as Screen;

/** Each of them needs two cells across, and some of them two down. */
const works: Ground["works"] = (id, [, , w, h]) => w >= 2 && (h >= 2 || (id ?? "a") > "b");
const cardsOf = (doc?: Screen) => doc?.pages[0].cards ?? [];
const groundOf = (doc?: Screen): Ground => ({
  columns: COLUMNS,
  rows: ROWS,
  cards: cardsOf(doc).map(({ id, at }) => ({ id, at })),
  pinned: [PINNED],
  works,
});

/** How many things lie in each cell. Outside the page it fails. */
function cellsOf(places: At[]): number[] {
  const cells = Array<number>(COLUMNS * ROWS).fill(0);
  for (const [x, y, w, h] of places) {
    expect(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= COLUMNS && y + h <= ROWS).toBe(true);
    for (let column = x; column < x + w; column++)
      for (let row = y; row < y + h; row++) cells[row * COLUMNS + column] = (cells[row * COLUMNS + column] ?? 0) + 1;
  }
  return cells;
}

async function opened(first = screen) {
  const server = madeServer();
  server.doc = first;
  const files = new Files(server, new Unsaved(madeStorage(), undefined));
  const doc = files.open("screens", "desk", undefined, overlapsOf);
  await vi.waitFor(() => expect(doc.state().is).toBe("saved"), { interval: 1 });
  return { doc, server, files };
}

it("never puts two cards on each other or loses one in a thousand moves, and undo gives back what was", async () => {
  let { doc } = await opened();
  const any = numbers(11);
  const kinds = new Map<string, number>();
  /** Every state there was, since the last time all of it was undone. */
  let was: Screen[] = [doc.state().doc as Screen];

  for (let turn = 0; turn < 1000; turn++) {
    const before = doc.state().doc as Screen;
    const ground = groundOf(before);
    const own = ground.cards[any(ground.cards.length)] as Lying;
    const point = { x: any(130) / 10 - 0.5, y: any(110) / 10 - 0.5 };
    const size: [number, number] = [own.at[2], own.at[3]];
    const count = ground.cards.length;
    let found: Lands | Pulled;
    let come = 0;
    const way = any(10);
    if (way < 3) {
      const over: At = [Math.round(point.x) - 1, Math.round(point.y) - 1, ...size];
      found = drop(ground, point, { card: own.id, size, over: any(2) ? over : undefined });
    } else if (way < 4) {
      let held: Held | undefined;
      for (let step = any(9); step >= 0; step--) {
        const there = seek(ground, own, SIDES[any(4)] as Side, held);
        if (typeof there === "object") held = there;
      }
      found = held?.lands ?? drop(ground, point, { card: own.id, size });
    } else if (way < 7) found = resize(ground, own, SIDES[any(4)] as Side, any(13) - 6);
    else found = drop(ground, point, { size: [1 + any(5), 1 + any(5)] });

    const kind = "kind" in found ? found.kind : "size";
    kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
    if (kind !== "no" && way < 7)
      doc.change(placeCards("one", [{ id: own.id, at: found.at }, ...("others" in found ? found.others : [])]));
    if (kind !== "no" && way >= 7) {
      const { at, others, on } = found as Extract<Lands, { on: string }>;
      const instead = kind === "replace" ? on : undefined;
      doc.change(addCard("one", { widget: "sidegrid/new", at, others, instead }));
      come = instead ? 0 : 1;
    }

    const after = doc.state().doc as Screen;
    // What was asked for is what is there now: a change that isn't tidy isn't done at all.
    if (kind !== "no" && way < 7) expect(cardsOf(after).find(({ id }) => id === own.id)?.at).toEqual(found.at);
    const all = cardsOf(after);
    expect(new Set(all.map(({ id }) => id)).size).toBe(count + come);
    expect(Math.max(...cellsOf([...all.map(({ at }) => at), PINNED]))).toBe(1);
    for (const { id, at } of all) expect(works(id, at)).toBe(true);
    const others = ({ at: _, ...rest }: Screen["pages"][0]["cards"][0]) => rest;
    for (const one of cardsOf(before).filter(({ id }) => all.some((now) => now.id === id)))
      expect(others(all.find(({ id }) => id === one.id) as typeof one)).toEqual(others(one));
    if (after !== before) was.push(after);

    if (was.length < 60) continue;
    for (const one of was.toReversed().slice(1)) {
      doc.undo();
      expect(doc.state().doc).toEqual(one);
    }
    for (const one of was.slice(1)) {
      doc.redo();
      expect(doc.state().doc).toEqual(one);
    }
    // From the start again, or the page would only become fuller.
    ({ doc } = await opened());
    was = [doc.state().doc as Screen];
  }
  // It was about all of them.
  for (const kind of ["free", "swap", "share", "replace", "size", "no"])
    expect(kinds.get(kind) ?? 0).toBeGreaterThan(10);
});

it("takes the neighbours of an edge along, and stops where one of them can't any more", () => {
  const ground = groundOf(screen);
  const [a] = ground.cards as [Lying];
  expect(resize(ground, a, "right", 1)).toEqual({ at: [0, 0, 5, 5], others: [{ id: "b", at: [5, 0, 3, 5] }] });
  expect(resize(ground, a, "right", 9)).toMatchObject({ at: [0, 0, 6, 5], others: [{ id: "b", at: [6, 0, 2, 5] }] });
  // What lies under both of them stays when only one becomes lower.
  expect(resize(ground, a, "below", -2)).toEqual({ at: [0, 0, 4, 3], others: [] });
});

const lying = (...places: At[]): Lying[] => places.map((at, i) => ({ id: "abcdefgh"[i] as string, at }));

it("comes to an end with the keys where cards lie on each other or stick out", () => {
  const ground = { ...groundOf(), rows: 6, pinned: [], works: () => true };
  const [a, ...others] = lying([8, 1, 3, 5], [7, 0, 1, 6], [5, 1, 3, 3]) as [Lying, ...Lying[]];
  expect(seek({ ...ground, cards: [a, ...others] }, a, "left")).toBeDefined();
  const small = { ...ground, cards: [a, ...others], works: (_: unknown, [, , w, h]: At) => w >= 3 && h >= 3 };
  expect(seek(small, a, "left")).toEqual(expect.any(String));

  const any = numbers(7);
  for (let turn = 0; turn < 3000; turn++) {
    const places = Array.from({ length: 2 + any(6) }, (): At => [any(13), any(7), 1 + any(14), 1 + any(8)]);
    const page: Ground = { ...ground, cards: lying(...places), works: any(2) ? works : ground.works };
    const own = page.cards[any(places.length)] as Lying;
    const size: [number, number] = [own.at[2], own.at[3]];
    const point = { x: any(130) / 10, y: any(70) / 10 };
    const found: (Lands | Pulled)[] = [
      drop(page, point, { card: own.id, size, over: [any(12), any(6), ...size] }),
      resize(page, own, SIDES[any(4)] as Side, any(21) - 10),
    ];
    let held: Held | undefined;
    for (let step = 0; step < 6; step++) {
      const there = seek(page, own, SIDES[any(4)] as Side, held);
      if (typeof there !== "object") continue;
      held = there;
      found.push(there.lands);
    }
    // And none of it brings a card further out than it was.
    for (const one of found) {
      if ("kind" in one && one.kind === "no") continue;
      for (const { id, at } of [{ id: own.id, at: one.at }, ...one.others])
        expect(goesOut(page, at, page.cards.find((card) => card.id === id)?.at)).toBe(false);
    }
  }
});

it("brings a card back that sticks out, and puts none there", async () => {
  const wide = card("a", [8, 0, 14, 2]);
  const other = card("b", [0, 4, 4, 2]);
  const first = {
    ...screen,
    pinned: [],
    pages: [{ id: "one", title: "First", cards: [wide, other] }],
  } as typeof screen;
  const ground = { ...groundOf(first), pinned: [] };
  const [a, b] = ground.cards as [Lying, Lying];
  // Free room is never more than the page has.
  expect(drop(ground, { x: 5, y: 8 }, { card: "a", size: [14, 2], over: [0, 7, 14, 2] })).toMatchObject({
    kind: "free",
    at: [0, 7, 12, 2],
  });
  expect(drop(ground, { x: 2, y: 5 }, { card: "a", size: [14, 2] }).kind).toBe("no");
  expect(resize(ground, a, "right", -3)).toEqual({ at: [8, 0, 11, 2], others: [] });
  expect(resize(ground, a, "right", 1)).toEqual({ at: a.at, others: [], why: "The page ends here" });
  expect(resize(ground, b, "left", -1).why).toBe("The page ends here");

  const { doc } = await opened(first);
  const placeOf = (id: string) => cardsOf(doc.state().doc).find((one) => one.id === id)?.at;
  // One step at a time, also when that isn't enough yet.
  doc.change(placeCards("one", [{ id: "a", at: [7, 0, 14, 2] }]));
  expect(placeOf("a")).toEqual([7, 0, 14, 2]);
  doc.change(placeCards("one", [{ id: "a", at: [8, 0, 14, 2] }]));
  expect(placeOf("a")).toEqual([7, 0, 14, 2]);
  doc.change(placeCards("one", [{ id: "b", at: [9, 4, 4, 2] }]));
  expect(placeOf("b")).toEqual([0, 4, 4, 2]);
  doc.change(addCard("one", { widget: "sidegrid/new", at: [0, 9, 2, 2] }));
  expect(cardsOf(doc.state().doc)).toHaveLength(2);
});

it("undoes and puts back nothing on a card that somebody else put there, and stops at no overlap of before", async () => {
  const { doc, server, files } = await opened();
  const placeOf = (id: string) => cardsOf(doc.state().doc).find((one) => one.id === id)?.at;
  const theirs = async (id: string, at: At) => {
    server.put((now) => placeCards("one", [{ id, at }])(now) as Screen);
    files.told("screens", "desk", server.version());
    await vi.waitFor(() => expect(placeOf(id)).toEqual(at), { interval: 1 });
  };
  const saved = () => vi.waitFor(() => expect(doc.state().is).toBe("saved"), { interval: 1 });
  doc.change(placeCards("one", [{ id: "d", at: [8, 6, 4, 4] }]));
  doc.change(placeCards("one", [{ id: "d", at: [8, 7, 4, 3] }]));
  await saved();
  await theirs("a", [8, 6, 4, 1]);
  doc.undo();
  expect(placeOf("d")).toEqual([8, 7, 4, 3]);
  expect(doc.state().said?.about).toBe("left");
  await saved();
  // What the file had already is still there, on the other page.
  expect(overlapsOf(server.doc as Screen)).toEqual(overlapsOf(screen));

  // Where the way is free it goes, and what was undone isn't put back on somebody either.
  doc.change(placeCards("one", [{ id: "b", at: [4, 0, 4, 3] }]));
  doc.undo();
  expect(placeOf("b")).toEqual([4, 0, 4, 5]);
  doc.change(placeCards("one", [{ id: "b", at: [0, 0, 4, 5] }]));
  doc.undo();
  await saved();
  await theirs("a", [0, 0, 4, 5]);
  doc.redo();
  expect(placeOf("b")).toEqual([4, 0, 4, 5]);

  // One that was taken away comes back, also onto somebody: it would be lost otherwise.
  doc.change(placeCards("one", [{ id: "d", at: [8, 8, 4, 2] }]));
  doc.change(
    (now) =>
      ({ ...now, pages: now.pages.map((p) => ({ ...p, cards: p.cards.filter(({ id }) => id !== "d") })) }) as Screen,
  );
  await saved();
  await theirs("a", [8, 8, 4, 2]);
  doc.undo();
  expect(placeOf("d")).toEqual([8, 8, 4, 2]);

  // A file that somebody changed by hand: what lay on each other in it can be taken apart, and that undone.
  const cards = [card("a", [0, 0, 4, 4]), card("b", [2, 2, 4, 4]), card("c", [8, 4, 2, 2])];
  const by = await opened({ ...screen, pages: [{ id: "one", title: "First", cards }] } as typeof screen);
  const were = by.doc.state().doc;
  by.doc.change(placeCards("one", [{ id: "c", at: [8, 5, 2, 2] }]));
  by.doc.undo();
  expect(by.doc.state().doc).toEqual(were);
  by.doc.change(placeCards("one", [{ id: "b", at: [4, 4, 4, 4] }]));
  by.doc.undo();
  expect(by.doc.state().doc).toEqual(were);
});

it("moves and changes nothing that is locked", () => {
  const cards = lying([0, 0, 4, 4], [4, 0, 4, 4], [0, 4, 4, 4]).map((one) =>
    one.id === "b" ? { ...one, isLocked: true } : one,
  );
  const ground: Ground = { ...groundOf(), cards, pinned: [], works: () => true };
  const [a] = cards as [Lying];
  const size: [number, number] = [4, 4];
  for (const x of [4.1, 6, 7.9]) expect(drop(ground, { x, y: 2 }, { card: "a", size }).kind).toBe("no");
  expect(drop(ground, { x: 6, y: 2 }, { size }).kind).toBe("no");
  expect(resize(ground, a, "right", 1)).toMatchObject({ at: a.at, others: [] });
  // Its edge goes away from the locked one, which stays as it is.
  expect(resize(ground, a, "right", -1)).toEqual({ at: [0, 0, 3, 4], others: [] });
});
