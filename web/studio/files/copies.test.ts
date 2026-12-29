// A shared part that goes leaves a copy in every widget that has it, or in none.
import { beforeEach, expect, it } from "vitest";
import type { Pieces } from "../../engine/piece.ts";
import type { Screen, Widget } from "../../formats/types.ts";
import { giveCopies, leaveCopies } from "./copies.ts";
import { Files } from "./files.ts";
import { answer, madeServer, madeStorage } from "./made-up.ts";
import { Unsaved } from "./unsaved.ts";

const takes = [{ id: "value", title: "Value", type: "value" }];
const pieces = {
  tile: { format: 1, title: "Tile", takes, view: { gauge: "take.value" } },
  plain: { format: 1, title: "Plain", view: { text: "Plain" } },
} as unknown as Pieces;
const widget = (title: string, view: object) => ({ format: 1, title, icon: "cpu", view }) as unknown as Widget;
const shared = (title: string) => widget(title, { col: [{ piece: "tile", with: { value: "gpu.load" } }] });
const copied = (title: string) => widget(title, { col: [{ gauge: "gpu.load" }] });

const names = ["one", "two"] as const;
let servers: Record<string, ReturnType<typeof madeServer>>;
let files: Files;
const put = (name: string, doc: Widget) => {
  servers[name].doc = doc as unknown as Screen;
};
const docs = () => names.map((name) => servers[name].doc);
beforeEach(() => {
  servers = Object.fromEntries(names.map((name) => [name, madeServer()]));
  put("one", shared("One"));
  put("two", shared("Two"));
  const way = {
    ask: (path: string, how?: RequestInit) => servers[path.split("/").at(-1) ?? ""].ask(path, how),
    onServer(call: () => void) {
      const ends = names.map((name) => servers[name].onServer(call));
      return () => {
        for (const end of ends) end();
      };
    },
  };
  files = new Files(way, new Unsaved(madeStorage(), undefined));
});

const leave = (used: readonly string[] = names) =>
  leaveCopies({ files, id: "tile", title: "Tile", pieces, used, calledOf: (name) => name });

it("leaves each a copy, and gives them the shared one again", async () => {
  const copies = await leave();
  expect(docs()).toEqual([copied("One"), copied("Two")]);
  expect("takeBack" in copies && (await copies.takeBack())).toEqual([]);
  expect(docs()).toEqual([shared("One"), shared("Two")]);
});

it("names the widget that keeps its copy, as somebody changed it meanwhile", async () => {
  const copies = await leave();
  servers.two.put(() => widget("Two", { text: "Another" }) as unknown as Screen);
  files.told("widgets", "two", servers.two.version());
  expect("takeBack" in copies && (await copies.takeBack())).toEqual(["Two"]);
  expect(docs()[0]).toEqual(shared("One"));
});

/** Changed in this window, and nobody looks at it any more. It keeps its steps back, and hears of nothing until somebody asks. */
async function idle(name: string) {
  const file = files.open("widgets", name);
  const stop = file.listen(() => {});
  await file.flush();
  const made = file.change((doc) => ({ ...doc, title: "Changed" }));
  await made.save();
  stop();
  await undefined;
  return file;
}

it("leaves a copy in a widget that got the part in another window", async () => {
  put("two", widget("Two", { text: "Nothing" }));
  await idle("two");
  servers.two.put(() => shared("Changed") as unknown as Screen);
  files.told("widgets", "two", servers.two.version());
  expect(await leave()).toHaveProperty("takeBack");
  expect(docs()).toEqual([copied("One"), copied("Changed")]);
});

it("gives its copy to a widget that was changed here, deleted, and is there again", async () => {
  await idle("one");
  const { doc } = servers.one;
  servers.one.doc = undefined;
  files.told("widgets", "one");
  await undefined;
  servers.one.doc = doc;
  files.told("widgets", "one", servers.one.version());
  expect(await giveCopies(files, "one", { tile: pieces.tile })).toBe(true);
  expect(docs()[0]).toEqual(copied("Changed"));
});

it("passes over a widget that was deleted just now", async () => {
  servers.two.doc = undefined;
  expect(await leave()).toHaveProperty("takeBack");
  expect(docs()).toEqual([copied("One"), undefined]);
});

it("changes none when the second can't be saved", async () => {
  servers.two.refuses = () => true;
  expect(await leave()).toEqual({ why: "Couldn't delete Tile, because Two uses it and can't be saved now." });
  expect(docs()).toEqual([shared("One"), shared("Two")]);
  servers.two.refuses = () => false;
  await files.open("widgets", "two").flush();
  expect(docs()).toEqual([shared("One"), shared("Two")]);
});

it("changes none when one can't be read, or lacks what the shared part needs", async () => {
  const { ask } = servers.two;
  servers.two.ask = async () => answer(422, { error: { code: "broken", say: "It can't be read." } });
  expect(await leave()).toHaveProperty("why");
  expect(docs()[0]).toEqual(shared("One"));
  servers.two.ask = ask;
  const lacking = widget("Two", { piece: "tile" });
  put("two", lacking);
  files.told("widgets", "two", servers.two.version());
  expect(await leave()).toMatchObject({ why: expect.stringContaining("Two doesn't say everything") });
  expect(docs()).toEqual([shared("One"), lacking]);
});

it("gives a widget that comes back its copies too", async () => {
  put("one", widget("One", { col: [{ piece: "tile", with: { value: "gpu.load" } }, { piece: "plain" }] }));
  expect(await giveCopies(files, "one", { tile: pieces.tile })).toBe(true);
  expect(docs()[0]).toEqual(widget("One", { col: [{ gauge: "gpu.load" }, { piece: "plain" }] }));
  put("two", widget("Two", { piece: "tile" }));
  expect(await giveCopies(files, "two", { tile: pieces.tile })).toBe(false);
});
