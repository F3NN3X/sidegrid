import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Displays, Screen } from "../../formats/types.ts";
import type { Doc } from "./document.ts";
import { Files } from "./files.ts";
import { answer, card, cardsOf, madeServer, madeStorage, start } from "./made-up.ts";
import { Unsaved } from "./unsaved.ts";

// What the real server is hard to bring to. The rest is tried with the server itself, in tests/e2e/files.spec.mjs.

let server: ReturnType<typeof madeServer>;
let storage: Storage;
beforeEach(() => {
  server = madeServer();
  storage = madeStorage();
});
afterEach(() => vi.useRealTimers());

const soon = (check: () => void) => vi.waitFor(check, { interval: 1 });

/** A window with this screen open. */
async function opened(is = "saved", locks?: LockManager) {
  const doc = new Files(server, new Unsaved(storage, locks)).open("screens", "desk");
  await stands(doc, is);
  return doc;
}
const stands = (doc: Doc<Screen>, is: string) => soon(() => expect(doc.state().is).toBe(is));

const page =
  (id: string, change: (page: Screen["pages"][0]) => object) =>
  (doc: Screen): Screen | undefined => {
    if (!doc.pages.some((one) => one.id === id)) return undefined;
    return { ...doc, pages: doc.pages.map((one) => (one.id === id ? { ...one, ...change(one) } : one)) } as Screen;
  };
const named = (id: string, title: string) => page(id, () => ({ title }));
const adds = (id: string) => page("one", ({ cards }) => ({ cards: [...cards, card(id)] }));
const titles = (doc?: Screen) => doc?.pages.map(({ title }) => title);
const cards = (doc?: Screen) => doc?.pages[0].cards.map(({ id }) => id);
const without = (id: string) => page("one", ({ cards }) => ({ cards: cards.filter((one) => one.id !== id) }));
/** What somebody else does. */
const others = (change: (doc: Screen) => Screen | undefined) => server.put(change as (doc: Screen) => Screen);
const never = () => new Promise<never>(() => {});

/** Holds the next save back until it is let go. */
function held() {
  let letGo = () => {};
  const isLetGo = new Promise<void>((done) => {
    letGo = done;
  });
  const hasCome = new Promise<void>((come) => {
    server.next = async (save) => {
      come();
      await isLetGo;
      return save();
    };
  });
  return { letGo, hasCome };
}

it("saves one at a time, and all that came meanwhile with the next", async () => {
  const doc = await opened();
  const { letGo, hasCome } = held();
  for (let i = 0; i <= 20; i += 1) doc.change(named("one", `${i}`), { as: "title" });
  await hasCome;
  doc.change(named("two", "Last"));
  letGo();
  await stands(doc, "saved");
  expect(server.saves).toBe(2);
  expect(titles(server.doc)).toEqual(["20", "Last"]);
  // The slider is one step.
  doc.undo();
  doc.undo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["First", "Second"]);
  doc.redo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["20", "Second"]);
  // After a new change there is nothing to do again.
  expect(doc.state().canRedo).toBe(true);
  doc.change(named("two", "New"));
  expect(doc.state().canRedo).toBe(false);
  doc.redo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["20", "New"]);
});

it("puts nothing of before on what a backup brought back, also when it is the same version", async () => {
  const files = new Files(server, new Unsaved(storage, undefined));
  const doc = files.open("screens", "desk");
  await stands(doc, "saved");
  server.refuses = () => true;
  doc.change(named("one", "Mine"));
  await stands(doc, "refused");
  server.refuses = () => false;
  server.restored = "1";
  files.restored();
  await soon(() => expect(doc.state().hasOld).toBe(true));
  expect(titles(doc.state().doc)).toEqual(["First", "Second"]);
  expect([doc.state().is, doc.state().canUndo, server.saves]).toEqual(["saved", false, 0]);
  doc.takeOld();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
  // Nobody told this one: it hears it with its next save.
  server.restored = "2";
  doc.change(named("one", "Late"));
  await soon(() => expect(doc.state().hasOld).toBe(true));
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
  // The page is loaded again: what was offered still is, until somebody takes it.
  const again = await opened();
  expect([again.state().hasOld, titles(again.state().doc)]).toEqual([true, ["Mine", "Second"]]);
  again.takeOld();
  await stands(again, "saved");
  expect(titles(server.doc)).toEqual(["Late", "Second"]);
  expect(Object.keys(storage)).toEqual([]);
});

it("keeps what a window didn't get saved when everything was reset before it is back", async () => {
  const doc = await opened();
  server.isGone = true;
  doc.change(named("one", "Mine"));
  await stands(doc, "gone");
  // That window is gone, and nobody told the next one.
  const { doc: before } = server;
  server.doc = undefined;
  server.restored = "1";
  server.isGone = false;
  const next = await opened("missing");
  next.told("?");
  await next.flush();
  expect(Object.keys(storage)).toHaveLength(1);
  // The backup is put back.
  server.doc = before;
  server.restored = "2";
  const again = await opened();
  expect([again.state().hasOld, titles(again.state().doc)]).toEqual([true, ["First", "Second"]]);
  again.takeOld();
  await stands(again, "saved");
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
});

it("saves what has no file after a backup is back, and doesn't go on without a pause when it is refused", async () => {
  vi.useFakeTimers();
  server.doc = undefined;
  const files = new Files(server, new Unsaved(storage, undefined));
  const doc = files.open("changes", "sidegrid/classic", start as never) as unknown as Doc<Screen>;
  await vi.advanceTimersByTimeAsync(10);
  // A read that doesn't say that a backup was put back, whatever the reason.
  const { ask } = server;
  server.ask = async (path, how) => {
    const { restored } = server;
    if (!how?.method || how.method === "GET") server.restored = "";
    const asked = ask(path, how);
    await undefined;
    server.restored = restored;
    return asked;
  };
  server.restored = "1";
  doc.change(named("one", "Mine"));
  await vi.advanceTimersByTimeAsync(5000);
  expect(server.sent).toBeLessThan(6);
  expect(doc.state().is).toBe("waiting");
  server.ask = ask;
  await vi.advanceTimersByTimeAsync(5000);
  // The file is told to be gone too.
  files.told("changes", "sidegrid/classic");
  await vi.advanceTimersByTimeAsync(10);
  expect(doc.state()).toMatchObject({ is: "saved", hasOld: true });
  doc.takeOld();
  await vi.advanceTimersByTimeAsync(10);
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
  expect(Object.keys(storage)).toEqual([]);
});

it("does what waits again when the save before it was stale", async () => {
  const doc = await opened();
  const { letGo, hasCome } = held();
  doc.change(named("one", "Mine"));
  doc.change(adds("fan"));
  await hasCome;
  doc.change(named("two", "Mine too"));
  server.put(
    (now) => ({ ...now, title: "Theirs", pages: [{ ...now.pages[0], title: "Theirs" }, now.pages[1]] }) as Screen,
  );
  letGo();
  await stands(doc, "saved");
  expect(server.doc?.title).toBe("Theirs");
  expect(titles(server.doc)).toEqual(["Mine", "Mine too"]);
  expect(cards(server.doc)).toEqual(["cpu", "gpu", "fan"]);
  // Taken back, it is what the other one made of it, and not what was there before.
  for (let i = 0; i < 3; i += 1) doc.undo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["Theirs", "Second"]);
  expect(cards(server.doc)).toEqual(["cpu", "gpu"]);
});

it("says that a change is gone when its page is, and keeps the others", async () => {
  const doc = await opened();
  const { letGo, hasCome } = held();
  doc.change(named("two", "Mine"));
  doc.change(named("one", "Mine"));
  await hasCome;
  server.put((now) => ({ ...now, pages: [now.pages[0]] }));
  letGo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["Mine"]);
  expect(doc.state().said?.about).toBe("dropped");
});

it("counts what the displays don't have yet as saved", async () => {
  const doc = await opened();
  server.next = async (save) => {
    save();
    return answer(503, { error: { code: "late", say: "Not yet.", version: server.version() } });
  };
  doc.change(named("one", "Mine"));
  await stands(doc, "late");
  expect(doc.state().why).toBe("Not yet.");
  expect(Object.keys(storage)).toEqual([]);
  doc.change(named("two", "Mine"));
  await stands(doc, "saved");
  expect(server.saves).toBe(2);
  expect(doc.state().said).toBeUndefined();
});

it("does nothing twice when the save arrived and its answer didn't", async () => {
  const doc = await opened();
  server.next = (save) => {
    save();
    server.isGone = true;
    throw new TypeError("Failed to fetch");
  };
  doc.change(adds("fan"));
  await stands(doc, "gone");
  doc.change(named("two", "Mine"));
  // Somebody else is there first.
  server.put(named("one", "Theirs") as (doc: Screen) => Screen);
  server.back();
  await stands(doc, "saved");
  expect(cards(server.doc)).toEqual(["cpu", "gpu", "fan"]);
  expect(titles(server.doc)).toEqual(["Theirs", "Mine"]);
  doc.undo();
  doc.undo();
  await stands(doc, "saved");
  expect(cards(server.doc)).toEqual(["cpu", "gpu"]);
});

it("tries again by itself when the server can't write", async () => {
  const doc = await opened();
  vi.useFakeTimers();
  server.next = () => answer(507, { error: { code: "full", say: "The disk is full." } });
  doc.change(named("one", "Mine"));
  await vi.advanceTimersByTimeAsync(10);
  expect(doc.state()).toMatchObject({ is: "waiting", why: "The disk is full." });
  await vi.advanceTimersByTimeAsync(3000);
  expect(doc.state().is).toBe("saved");
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
});

it("waits while somebody types, and not when the window closes", async () => {
  const doc = await opened();
  vi.useFakeTimers();
  for (const title of ["M", "Mi", "Min"]) {
    doc.change(named("one", title), { as: "title", isTyped: true });
    await vi.advanceTimersByTimeAsync(200);
  }
  expect(server.saves).toBe(0);
  await vi.advanceTimersByTimeAsync(200);
  expect(server.saves).toBe(1);
  doc.change(named("one", "Mine"), { as: "title", isTyped: true });
  expect(await doc.flush()).toBe(true);
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
  doc.undo();
  expect(titles(doc.state().doc)).toEqual(["First", "Second"]);
});

it("goes on when the server can't save one content, also after a lost answer", async () => {
  vi.useFakeTimers();
  for (const isLost of [false, true]) {
    server = madeServer();
    const doc = new Files(server, new Unsaved(madeStorage(), undefined)).open("screens", "desk");
    await vi.advanceTimersByTimeAsync(10);
    const { ask } = server;
    server.ask = async (path, how) =>
      `${how?.body}`.includes("Bad") ? answer(500, { error: { code: "failed", say: "No." } }) : ask(path, how);
    if (isLost) {
      const { ask } = server;
      server.ask = async () => {
        server.ask = ask;
        throw new TypeError("Failed to fetch");
      };
    }
    doc.change(named("one", "Bad"));
    await vi.advanceTimersByTimeAsync(5000);
    expect(doc.state()).toMatchObject({ is: "waiting", why: "No." });
    doc.undo();
    doc.change(named("two", "Mine"));
    await vi.advanceTimersByTimeAsync(5000);
    expect(doc.state().is).toBe("saved");
    expect(titles(server.doc)).toEqual(["First", "Mine"]);
  }
});

it("offers what wasn't saved of a deleted screen to a new one with its name, and undoes nothing in that", async () => {
  // It is told, or it finds out by itself, or there is a new one already when it hears of it.
  for (const how of ["told", "found", "remade"]) {
    server.doc = start;
    const doc = await opened();
    doc.change(named("two", "Saved"));
    await stands(doc, "saved");
    server.isGone = true;
    doc.change(named("one", "Mine"));
    await stands(doc, "gone");
    server.doc = undefined;
    if (how === "told") doc.told();
    server.isGone = false;
    if (how !== "remade") {
      server.back();
      await stands(doc, "missing");
      expect(doc.state()).toMatchObject({ hasOld: false, canUndo: false });
      doc.takeOld();
    }
    server.put(() => ({ ...start, title: how }));
    if (how === "remade") doc.told();
    doc.told(server.version());
    await stands(doc, "saved");
    expect(doc.state()).toMatchObject({ hasOld: true, canUndo: false, said: { about: "old" } });
    expect(titles(server.doc)).toEqual(["First", "Second"]);
    doc.takeOld();
    await stands(doc, "saved");
    expect(titles(server.doc)).toEqual(["Mine", "Second"]);
    expect(Object.keys(storage)).toEqual([]);
  }
});

it("offers what was changed in a deleted theme, and gives another one with its name nothing of it", async () => {
  const none = { title: "None", pages: [] } as unknown as Screen;
  const open = () => new Files(server, new Unsaved(storage, undefined)).open("screens", "desk", none);
  server.doc = undefined;
  const doc = open();
  await stands(doc, "saved");
  server.next = () => answer(409, { error: { code: "no-theme", say: "It was deleted." } });
  doc.change((now) => ({ ...now, title: "Mine" }));
  await soon(() => expect(doc.state()).toMatchObject({ is: "saved", hasOld: true, canUndo: false }));
  expect(server.sent).toBe(1);
  // Another one with its name, for this window and for the next.
  server.put(() => ({ ...none, pages: start.pages }));
  doc.told(server.version());
  const next = open();
  for (const one of [doc, next])
    await soon(() => expect(one.state()).toMatchObject({ is: "saved", hasOld: true, doc: { title: "None" } }));
  expect(server.sent).toBe(1);
  next.takeOld();
  await soon(() => expect(server.doc?.title).toBe("Mine"));
});

it("takes what a closed window left only once, whichever window does it", async () => {
  const closed = await opened();
  server.next = (save) => {
    save();
    return never();
  };
  closed.change(adds("fan"));
  await soon(() => expect(cards(server.doc)).toContain("fan"));
  others(without("fan"));
  const [a, b] = [await opened(), await opened()];
  a.takeOld();
  await stands(a, "saved");
  a.change(without("fan"));
  await stands(a, "saved");
  expect(b.state().hasOld).toBe(true);
  b.takeOld();
  await b.flush();
  expect(b.state().hasOld).toBe(false);
  expect(cards(b.state().doc)).toEqual(["cpu", "gpu"]);
  expect(cards(server.doc)).toEqual(["cpu", "gpu"]);
});

it("leaves what was changed since a window with unsaved work was closed, and keeps that work until it is dropped", async () => {
  const doc = await opened();
  server.isGone = true;
  doc.change(named("one", "Mine"));
  doc.change(named("two", "Mine"));
  await stands(doc, "gone");
  server.isGone = false;
  server.put(named("one", "Theirs") as (doc: Screen) => Screen);
  const again = await opened();
  expect(titles(server.doc)).toEqual(["Theirs", "Second"]);
  again.takeOld();
  await stands(again, "saved");
  expect(titles(server.doc)).toEqual(["Theirs", "Mine"]);
  expect(again.state()).toMatchObject({ hasOld: true, said: { about: "kept" } });
  // It is there for the next window too, and what is in the document already isn't put on twice.
  const next = await opened();
  expect(next.state().hasOld).toBe(true);
  next.takeOld();
  expect(next.state()).toMatchObject({ is: "saved", hasOld: true, canUndo: false, said: { about: "kept" } });
  next.dropOld();
  expect(next.state().hasOld).toBe(false);
  expect(Object.keys(storage)).toEqual([]);
});

it("keeps unsaved work on a field that has another name by now", async () => {
  const pinned = (fields: object) => (now: Screen) =>
    ({ ...now, pinned: [{ id: "side", edge: "left", ...fields }] }) as Screen;
  server.put(pinned({ swipe: true }));
  const doc = await opened();
  server.isGone = true;
  doc.change(pinned({ swipe: false }));
  doc.change(named("one", "Mine"));
  await stands(doc, "gone");
  server.isGone = false;
  server.put(pinned({ drawer: true }));
  const next = await opened();
  next.takeOld();
  await stands(next, "saved");
  expect(server.doc).toMatchObject({ pinned: [{ drawer: true }], pages: [{ title: "Mine" }, {}] });
  expect(next.state()).toMatchObject({ hasOld: true, said: { about: "kept" } });
  expect(Object.keys(storage)).toHaveLength(1);
});

it("adds nothing twice when the save arrived without an answer, and was changed since", async () => {
  const doc = await opened();
  server.next = (save) => {
    save();
    server.isGone = true;
    throw new TypeError("Failed to fetch");
  };
  // Both are in the save that isn't answered: it goes out once this has run.
  doc.change(adds("fan"), { isTyped: true });
  doc.change(named("one", "Mine"), { isTyped: true });
  await doc.flush();
  server.put(named("one", "Theirs") as (doc: Screen) => Screen);
  server.back();
  await stands(doc, "saved");
  expect(cards(server.doc)).toEqual(["cpu", "gpu", "fan"]);
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
});

it("goes on when an answer never comes, and adds nothing twice when that save arrives after all", async () => {
  const doc = await opened();
  vi.useFakeTimers();
  let arrive = () => {};
  server.next = (save) => {
    arrive = save;
    return never();
  };
  doc.change(adds("fan"));
  const isSaved = doc.flush();
  await vi.advanceTimersByTimeAsync(0);
  doc.change(named("two", "Mine"));
  // The file is read again without it, and then it is there before the next save.
  server.next = (save) => {
    arrive();
    return save();
  };
  await vi.advanceTimersByTimeAsync(16_000);
  expect(await isSaved).toBe(true);
  expect(cards(server.doc)).toEqual(["cpu", "gpu", "fan"]);
  expect(titles(server.doc)).toEqual(["First", "Mine"]);
});

it("doesn't put on what was perhaps saved and taken away again since, but keeps it to be asked", async () => {
  const closed = await opened();
  server.next = (save) => {
    save();
    return never();
  };
  closed.change(adds("fan"));
  await soon(() => expect(cards(server.doc)).toContain("fan"));
  others(without("fan"));
  const doc = await opened();
  expect(cards(doc.state().doc)).toEqual(["cpu", "gpu"]);
  expect(doc.state()).toMatchObject({ hasOld: true, said: { about: "old" } });
  doc.takeOld();
  await stands(doc, "saved");
  expect(cards(server.doc)).toEqual(["cpu", "gpu", "fan"]);
  expect(doc.state().hasOld).toBe(false);
  expect(Object.keys(storage)).toEqual([]);
});

it("gives a new screen nothing of a deleted one with its name", async () => {
  const leaves = async () => {
    const doc = await opened();
    server.isGone = true;
    doc.change(named("one", "Old"));
    await stands(doc, "gone");
    expect(Object.keys(storage)).toHaveLength(1);
    server.isGone = false;
    return doc;
  };
  const isNew = async (hasOld: boolean) => {
    server.put(() => ({ ...start, title: `New ${server.asked}` }));
    const doc = await opened();
    expect(doc.state()).toMatchObject({ hasOld, canUndo: false });
    expect(titles(server.doc)).toEqual(["First", "Second"]);
    doc.dropOld();
    expect(Object.keys(storage)).toEqual([]);
  };
  // The window itself sees that it is gone, or another one does, or nobody.
  const doc = await leaves();
  server.doc = undefined;
  doc.told();
  await stands(doc, "missing");
  doc.change(named("two", "Old"));
  await doc.flush();
  await isNew(false);

  await leaves();
  new Files(server, new Unsaved(storage, undefined)).told("screens", "desk");
  await isNew(false);

  await leaves();
  await isNew(true);

  // The same with what was surely not saved.
  const refused = await opened();
  server.refuses = () => true;
  refused.change(named("one", "Old"));
  await stands(refused, "refused");
  server.refuses = () => false;
  server.doc = undefined;
  await isNew(true);
});

it("leaves alone what another window that is open hasn't saved", async () => {
  const held = new Set<string>();
  const locks = {
    request: async (name: string) => void held.add(name),
    query: async () => ({ held: [...held].map((name) => ({ name })) }),
  } as unknown as LockManager;
  const other = await opened("saved", locks);
  // Refused, so it was surely not saved.
  server.refuses = () => true;
  other.change(named("one", "Mine"));
  await stands(other, "refused");
  server.refuses = () => false;
  const doc = await opened("saved", locks);
  expect(doc.state()).toMatchObject({ canUndo: false, hasOld: false });
  expect(titles(server.doc)).toEqual(["First", "Second"]);
  held.clear();
  await opened("saved", locks);
  expect(titles(server.doc)).toEqual(["Mine", "Second"]);
});

it("offers what a window left that the browser still held for open when this one began", async () => {
  // As the browser's: whoever asks for a name waits until it is let go of.
  const held = new Map<string, () => void>();
  const free = new Map<string, Promise<void>>();
  const locks = {
    request: async (name: string, ...more: unknown[]) => {
      if (more.length > 1) return free.get(name);
      free.set(name, new Promise((done) => held.set(name, done)));
    },
    // Another document waited for each of these windows too, and still has its answer in hand.
    query: async () => ({
      held: [
        ...[...held.keys()].map((name) => ({ name })),
        ...[...free.keys()].map((name) => ({ name, mode: "shared" })),
      ],
    }),
  } as unknown as LockManager;
  const closed = await opened("saved", locks);
  server.refuses = () => true;
  closed.change(named("one", "Mine"));
  await stands(closed, "refused");
  server.refuses = () => false;
  const [name = "", letGo] = [...held][0] ?? [];
  const doc = await opened("saved", locks);
  expect(doc.state().hasOld).toBe(false);
  held.delete(name);
  letGo?.();
  await soon(() => expect(doc.state()).toMatchObject({ hasOld: true, said: { about: "old" } }));
  expect(titles(server.doc)).toEqual(["First", "Second"]);
  doc.takeOld();
  await soon(() => expect(titles(server.doc)).toEqual(["Mine", "Second"]));
});

it("takes nothing of another window where the browser can't say which are open", async () => {
  const channels: BroadcastChannel[] = [];
  const open = async (is = "saved") => {
    const channel = new BroadcastChannel("unsaved-test");
    channels.push(channel);
    const doc = new Files(server, new Unsaved(storage, undefined, channel)).open("screens", "desk");
    await stands(doc, is);
    return { doc, close: () => channel.close() };
  };
  const other = await open();
  server.refuses = () => true;
  other.doc.change(named("one", "Mine"));
  await stands(other.doc, "refused");
  server.refuses = () => false;
  expect((await open()).doc.state()).toMatchObject({ canUndo: false, hasOld: false });
  // It says nothing: perhaps it is closed. What it had is for the user to take.
  other.close();
  expect((await open()).doc.state()).toMatchObject({ canUndo: false, hasOld: true });
  expect(titles(server.doc)).toEqual(["First", "Second"]);
  expect(Object.keys(storage)).toHaveLength(1);
  for (const channel of channels) channel.close();
});

it("sends what was refused once, says why also after the server was gone, and forgets it when it is undone", async () => {
  const doc = await opened();
  server.refuses = (now) => now.pages[0].title === "Bad";
  doc.change(named("one", "Bad"));
  await stands(doc, "refused");
  doc.told(server.version());
  await doc.flush();
  server.isGone = true;
  doc.told("another");
  await stands(doc, "gone");
  server.back();
  await doc.flush();
  expect(doc.state()).toMatchObject({ is: "refused", why: "It has mistakes in it." });
  expect(server.sent).toBe(1);
  // The browser has it, and the next window that opens goes on with it.
  const next = await opened("refused");
  expect(titles(next.state().doc)).toEqual(["Bad", "Second"]);
  server.isGone = true;
  next.undo();
  expect(Object.keys(storage)).toEqual([]);
});

it("puts a card that was moved to a new page back whole, or not at all", async () => {
  const moves = (now: Screen) => {
    const [one, two] = now.pages;
    const [cpu, ...cards] = one.cards;
    return { ...now, pages: [{ ...one, cards }, two, { id: "new", title: "New", cards: [cpu] }] } as Screen;
  };
  const doc = await opened();
  doc.change(moves);
  await stands(doc, "saved");
  others(named("new", "Theirs"));
  doc.told(server.version());
  await soon(() => expect(titles(doc.state().doc)).toContain("Theirs"));
  doc.undo();
  await stands(doc, "saved");
  expect(cardsOf(server.doc)).toEqual(["gpu", "cpu"]);
  expect(doc.state().said?.about).toBe("left");

  // The same when it was saved without an answer.
  server.put(() => start);
  const again = await opened();
  server.next = (save) => {
    save();
    server.isGone = true;
    throw new TypeError("Failed to fetch");
  };
  again.change(moves);
  await stands(again, "gone");
  others(named("new", "Theirs"));
  server.back();
  await stands(again, "saved");
  expect(cardsOf(server.doc)).toEqual(["gpu", "cpu"]);
  expect(titles(server.doc)).toEqual(["First", "Second", "Theirs"]);
});

it("asks again whether the displays have it, and nothing for what nobody shows", async () => {
  const files = new Files(server, new Unsaved(storage, undefined));
  const doc = files.open("screens", "desk");
  await stands(doc, "saved");
  vi.useFakeTimers();
  const leave = doc.listen(() => {});
  server.next = (save) => {
    save();
    return answer(503, { error: { code: "late", say: "Not yet.", version: server.version() } });
  };
  doc.change(named("one", "Mine"));
  await vi.advanceTimersByTimeAsync(1000);
  expect(doc.state().is).toBe("late");
  await vi.advanceTimersByTimeAsync(1500);
  expect(doc.state().is).toBe("saved");

  // With something to undo it stays, without it is let go.
  leave();
  await vi.advanceTimersByTimeAsync(0);
  expect(files.open("screens", "desk")).toBe(doc);
  const other = files.open("screens", "other");
  other.listen(() => {})();
  await vi.advanceTimersByTimeAsync(0);
  const newer = files.open("screens", "other");
  expect(newer).not.toBe(other);
  newer.listen(() => {})();
  server.isGone = true;
  server.asked = 0;
  doc.told("another");
  await vi.advanceTimersByTimeAsync(10_000);
  expect(server.asked).toBe(0);
});

it("reads nothing when it is told of its own save before that is answered", async () => {
  const doc = await opened();
  server.onChange = (version) => doc.told(version);
  server.asked = 0;
  let count = 0;
  doc.listen(() => {
    count += 1;
  });
  for (let i = 0; i < 60; i += 1) {
    doc.change(named("one", `${i}`), { as: "title" });
    await stands(doc, "saved");
  }
  expect(server.asked).toBe(server.sent);
  expect(count).toBe(120);
  expect(doc.state().said).toBeUndefined();
});

it("keeps nothing in the browser of what has keys in it", async () => {
  server.doc = { format: 1, displays: [] } as unknown as Screen;
  const doc = new Files(server, new Unsaved(storage, undefined)).open("displays");
  await soon(() => expect(doc.state().is).toBe("saved"));
  server.isGone = true;
  doc.change((now) => ({ ...now, displays: [{ id: "a", title: "Desk", kind: "page" }] }) as Displays);
  await soon(() => expect(doc.state().is).toBe("gone"));
  expect(Object.keys(storage)).toEqual([]);
});

it("tries to save the displays as long as the window waits, since the browser keeps nothing of them", async () => {
  const files = new Files(server, new Unsaved(storage, undefined));
  const doc = files.open("displays") as unknown as Doc<Screen>;
  await stands(doc, "saved");
  server.isGone = true;
  doc.change(named("one", "Late"));
  await stands(doc, "gone");
  const saving = files.lastSave();
  server.back();
  await saving;
  expect(titles(server.doc)).toEqual(["Late", "Second"]);
  expect(Object.keys(storage)).toEqual([]);
});

it("takes one change back alone, and none when it made no difference", async () => {
  const doc = await opened();
  doc.change(named("two", "Before"));
  const made = doc.change(named("one", "Refused"));
  expect(await made.save()).toBe(true);
  doc.change(named("two", "After"));
  made.takeBack();
  made.takeBack();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["First", "After"]);
  // It is as if it had never been.
  doc.undo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["First", "Before"]);
  doc.redo();
  doc.change(named("two", "After")).takeBack();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["First", "After"]);
});

it("takes a change back that was done again on somebody else's file, and leaves what they made of it", async () => {
  const doc = await opened();
  const { letGo, hasCome } = held();
  const made = doc.change(named("one", "Refused"));
  await hasCome;
  others((now) => ({ ...named("one", "Theirs")(now), title: "Wall" }) as Screen);
  letGo();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["Refused", "Second"]);
  made.takeBack();
  await stands(doc, "saved");
  expect(titles(server.doc)).toEqual(["Theirs", "Second"]);

  const again = doc.change(named("one", "Refused"));
  await stands(doc, "saved");
  others(named("one", "Chosen there"));
  doc.told(server.version());
  await soon(() => expect(titles(doc.state().doc)).toEqual(["Chosen there", "Second"]));
  again.takeBack();
  expect(await again.save()).toBe(true);
  expect(titles(server.doc)).toEqual(["Chosen there", "Second"]);
});

it("goes on with the names of now when it had some from before an update, and says nothing of it", async () => {
  const doc = await opened();
  type Old = Screen & { island?: { turn?: number; every?: number } };
  server.next = (save) => {
    save();
    const now = server.doc as Old;
    server.doc = { ...now, island: { every: now.island?.turn } } as Screen;
    return answer(200, { version: server.version(), findings: [], doc: server.doc });
  };
  doc.change((now) => ({ ...now, island: { turn: 9 } }) as unknown as Screen);
  await stands(doc, "saved");
  expect(doc.state().doc?.island).toEqual({ every: 9 });
  expect(doc.state().said).toBeUndefined();
  doc.change((now) => ({ ...now, island: { ...now.island, every: 4 } }));
  await stands(doc, "saved");
  expect(server.doc?.island).toEqual({ every: 4 });
});
