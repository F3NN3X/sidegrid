// A change that takes something from cards on two screens: all of it is done, or none of it, whatever goes wrong on the way.
import { beforeEach, expect, it, vi } from "vitest";
import type { Screen, Widget } from "../../formats/types.ts";
import { Files } from "../files/files.ts";
import { madeServer, madeStorage } from "../files/made-up.ts";
import { Unsaved } from "../files/unsaved.ts";
import { type Asked, together } from "./together.ts";

const setting = { type: "choice", id: "way", title: "Way", default: "a", options: [{ value: "b", title: "B" }] };
const widget = { format: 1, title: "One", icon: "cpu", settings: [setting], view: { text: "A" } } as unknown as Widget;
const without = ({ settings: _, ...rest }: Widget) => rest as Widget;
const screen = (title: string) =>
  ({
    title,
    pages: [
      { id: "p", title: "Main", cards: [{ id: "c", widget: "mine/one", at: [0, 0, 1, 1], settings: { way: "b" } }] },
    ],
  }) as unknown as Screen;
const chosen = (doc: unknown) => (doc as Screen).pages[0].cards[0].settings;

const paths = ["widgets/one", "screens/desk", "screens/shelf"] as const;
let servers: Record<(typeof paths)[number], ReturnType<typeof madeServer>>;
let files: Files;
beforeEach(() => {
  const [one, desk, shelf] = paths.map(() => madeServer());
  one.doc = widget as unknown as Screen;
  desk.doc = screen("Desk");
  shelf.doc = screen("Shelf");
  servers = { "widgets/one": one, "screens/desk": desk, "screens/shelf": shelf };
  const of = (path: string) => servers[path.replace("/api/files/", "") as keyof typeof servers];
  const way = {
    ask: (path: string, how?: RequestInit) => of(path).ask(path, how),
    onServer(call: () => void) {
      const ends = Object.values(servers).map((server) => server.onServer(call));
      return () => {
        for (const end of ends) end();
      };
    },
  };
  files = new Files(way, new Unsaved(madeStorage(), undefined));
});

function done(more: Partial<Asked> = {}) {
  const stop = new AbortController();
  const tell = vi.fn();
  const onAway = vi.fn();
  const answer = together({
    files,
    name: "mine/one",
    screens: ["desk", "shelf"].map((id) => ({ id, title: id })),
    told: ["desk", "shelf"],
    to: without,
    does: () => files.open("widgets", "one").change(without).takeBack,
    check: async () => undefined,
    signal: stop.signal,
    ...{ onAway, tell, ...more },
  });
  return { answer, stop, tell, onAway };
}
const saved = () => paths.map((path) => servers[path].doc);
const AS_IT_WAS = [widget, screen("Desk"), screen("Shelf")];
const soon = (check: () => void) => vi.waitFor(check, { interval: 1 });

it("changes the cards and the widget", async () => {
  expect(await done().answer).toBeUndefined();
  const [one, ...screens] = saved();
  expect(one).toEqual(without(widget));
  expect(screens.map(chosen)).toEqual([undefined, undefined]);
});

it("does nothing when the checker finds a mistake, or a card nobody was told of", async () => {
  const { answer } = done({ check: async () => "there is no item.name (view)." });
  expect(await answer).toContain("there is no item.name (view).");
  expect(await done({ told: ["desk"] }).answer).toMatch(/chosen on Shelf a moment ago/);
  expect(paths.map((path) => servers[path].sent)).toEqual([0, 0, 0]);
});

it("gives the first screen its choice back when the second can't be saved", async () => {
  servers["screens/shelf"].refuses = () => true;
  expect(await done().answer).toMatch(/^shelf can't be changed, so nothing is done\. /);
  expect(saved()).toEqual(AS_IT_WAS);
  // What was refused isn't done later either.
  servers["screens/shelf"].refuses = () => false;
  await files.open("screens", "shelf").flush();
  expect(saved()).toEqual(AS_IT_WAS);
});

it("gives both back when the widget can't be saved", async () => {
  servers["widgets/one"].refuses = () => true;
  expect(await done().answer).toMatch(/^Couldn't save widget\. No changes applied\. /);
  expect(saved()).toEqual(AS_IT_WAS);
});

it("leaves what the user has open and not saved, and doesn't begin with it", async () => {
  const shelf = files.open("screens", "shelf");
  await soon(() => expect(shelf.state().is).toBe("saved"));
  servers["screens/shelf"].refuses = ({ title }) => title === "Wrong";
  shelf.change((doc) => ({ ...doc, title: "Wrong" }));
  await soon(() => expect(shelf.state().is).toBe("refused"));
  expect(await done().answer).toMatch(/^shelf can't be changed/);
  expect(saved()).toEqual(AS_IT_WAS);
  expect(shelf.state().doc).toEqual({ ...screen("Shelf"), title: "Wrong" });
});

it("says so when a card can't get its choice back, as somebody else changed it meanwhile", async () => {
  const shelf = servers["screens/shelf"];
  shelf.refuses = () => {
    // The first is saved by now, and changed again before the second is refused.
    servers["screens/desk"].put((doc) => {
      const next = structuredClone(doc);
      next.pages[0].cards[0].settings = { way: "c" } as never;
      return next;
    });
    void files.open("screens", "desk").told(servers["screens/desk"].version());
    return true;
  };
  expect(await done().answer).toMatch(
    /desk was changed somewhere else at the same time, so some cards there couldn't get their choices back/,
  );
  expect(chosen(servers["screens/desk"].doc)).toEqual({ way: "c" });
  expect(servers["screens/shelf"].doc).toEqual(screen("Shelf"));
});

it.each(["screens/shelf", "widgets/one"] as const)(
  "does nothing of it later when it is closed while %s is away",
  async (path) => {
    const server = servers[path];
    server.next = () => {
      server.isGone = true;
      throw new TypeError("Failed to fetch");
    };
    const { answer, stop, onAway, tell } = done();
    await soon(() => expect(onAway).toHaveBeenCalled());
    stop.abort();
    await answer;
    server.back();
    await soon(() => expect(saved()).toEqual(AS_IT_WAS));
    await Promise.all([files.flush()]);
    expect(saved()).toEqual(AS_IT_WAS);
    expect(tell).not.toHaveBeenCalled();
  },
);

it("goes on when the server is back", async () => {
  const server = servers["screens/shelf"];
  server.next = () => {
    server.isGone = true;
    throw new TypeError("Failed to fetch");
  };
  const { answer, onAway } = done();
  await soon(() => expect(onAway).toHaveBeenCalled());
  server.back();
  expect(await answer).toBeUndefined();
  expect(saved().slice(1).map(chosen)).toEqual([undefined, undefined]);
});

it("undoes a step like any other change, and puts it back when it can't be", async () => {
  const one = files.open("widgets", "one");
  const more = { settings: [setting, { ...setting, id: "new" }] } as unknown as Partial<Widget>;
  await soon(() => expect(one.state().is).toBe("saved"));
  one.change((now) => ({ ...now, ...more }));
  await one.flush();
  servers["screens/desk"].put((doc) => {
    const next = structuredClone(doc);
    next.pages[0].cards[0].settings = { new: "b" } as never;
    return next;
  });
  const undo = {
    told: ["desk"],
    to: () => one.wouldBe("undo"),
    does: () => {
      one.undo();
      return () => one.redo();
    },
  };
  servers["widgets/one"].refuses = () => true;
  expect(await done(undo).answer).toMatch(/^Couldn't save widget/);
  expect(one.state().doc).toEqual({ ...widget, ...more });
  expect(chosen(servers["screens/desk"].doc)).toEqual({ new: "b" });
  servers["widgets/one"].refuses = () => false;
  expect(await done(undo).answer).toBeUndefined();
  expect(servers["widgets/one"].doc).toEqual(widget);
  expect(chosen(servers["screens/desk"].doc)).toBeUndefined();
});
