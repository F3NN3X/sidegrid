// A shared part that is deleted leaves its widgets what its file said, also when this window knows another one.
import { beforeEach, expect, it, vi } from "vitest";
import type { Piece, Screen, Widget } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import type { Files } from "./files.ts";
import { answer, madeServer } from "./made-up.ts";

const all = vi.hoisted(() => ({ servers: {} as Record<string, ReturnType<typeof madeServer>> }));
vi.mock("../live.ts", () => ({ theLive: () => ({ on: () => {} }), onAgain: () => {} }));
vi.mock("../server.ts", () => ({
  NOT_THERE: "Sidegrid isn't running.",
  onServer: (call: () => void) => all.servers.tile?.onServer(call),
  async ask(path: string, how?: RequestInit) {
    const said = await all.servers[path.split("/").at(-1) ?? ""]?.ask(path, how);
    return new Response(await said?.text(), said);
  },
}));
vi.mock("./use.ts", async () => {
  const { Files } = await import("./files.ts");
  const { Unsaved } = await import("./unsaved.ts");
  const { madeStorage } = await import("./made-up.ts");
  return { files: new Files(await import("../server.ts"), new Unsaved(madeStorage(), undefined)) };
});

const part = (text: string) => ({ format: 1, title: "Tile", view: { text } }) as unknown as Piece;
const widget = (view: object) => ({ format: 1, title: "One", icon: "cpu", view }) as unknown as Widget;
const shared = widget({ col: [{ piece: "tile" }] });
const copied = (text: string) => widget({ col: [{ text }] });
/** What the window's list says of them: the part as it was at first. */
const around = {
  pieces: new Map([["tile", { name: "mine/tile", doc: part("First") }]]),
  widgets: new Map([["mine/one", { name: "mine/one", doc: shared }]]),
  usedIn: { tile: ["mine/one"] },
} as unknown as Around;

let files: Files;
let remove: () => Promise<string | undefined>;
beforeEach(async () => {
  vi.resetModules();
  const [tile, one] = [madeServer(), madeServer()];
  all.servers = { tile, one };
  tile.doc = part("Second") as unknown as Screen;
  one.doc = shared as unknown as Screen;
  const { ask } = tile;
  tile.ask = async (path, how = {}) => {
    if (how.method !== "DELETE") return ask(path, how);
    if (new Headers(how.headers).get("if-match") !== `"${tile.version()}"`)
      return answer(409, { error: { code: "stale", say: "" } });
    tile.doc = undefined;
    return answer(200, {});
  };
  ({ files } = await import("./use.ts"));
  const { removeShared } = await import("./deleted-shared.ts");
  remove = () => removeShared("tile", "Tile", around);
});

it("leaves what was saved last, and not what the list or a draft with a mistake says", async () => {
  const { tile, one } = all.servers;
  tile.refuses = () => true;
  const draft = files.open("pieces", "tile");
  draft.listen(() => {});
  await draft.flush();
  await draft.change(() => part("Mistake")).save();
  expect(draft.state().is).toBe("refused");
  expect(await remove()).toBeUndefined();
  expect(tile.doc).toBeUndefined();
  expect(one.doc).toEqual(copied("Second"));
});

it("changes nothing when its file can't be read at first", async () => {
  const { tile, one } = all.servers;
  const { ask } = tile;
  tile.ask = async () => {
    tile.ask = ask;
    return answer(503, { error: { code: "busy", say: "Another program holds it." } });
  };
  expect(await remove()).toBe("Couldn't delete Tile. Another program holds it.");
  expect([tile.doc, one.doc]).toEqual([part("Second"), shared]);
});

it("changes nothing when another window changed it while the copies were made", async () => {
  const { tile, one } = all.servers;
  one.next = (save) => {
    tile.put(() => part("Third") as unknown as Screen);
    return save();
  };
  expect(await remove()).toBe("Couldn't delete Tile, because it was changed elsewhere just now. Try again.");
  expect([tile.doc, one.doc]).toEqual([part("Third"), shared]);
});
