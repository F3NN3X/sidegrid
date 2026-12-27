// Pages come into a group and out of it without losing anything, and the keys to switch between them come once.
import { expect, it } from "vitest";
import { keysOf } from "../../../engine/grid/together.ts";
import type { Page, Pinned, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { back, diff, put } from "../../files/parts.ts";
import { removePage } from "./changes.ts";
import { addToGroup, dropPage, keysAt, putInGroup, seenIn, setGroup, setKeysAt, spotAt, takeOut } from "./groups.ts";

const page = (id: string, more: Partial<Page> = {}): Page => ({ id, title: id, cards: [], ...more });
const rail: Pinned = { id: "rail", edge: "left", size: 90, rail: [{ pages: true }] };
const screen = (pages: Page[], pinned: Pinned[] = [rail], more: Partial<Screen> = {}) =>
  ({
    format: 1,
    title: "One",
    size: { width: 1200, height: 480 },
    grid: { columns: 6, rows: 4 },
    theme: "sidegrid/classic",
    pages,
    pinned,
    ...more,
  }) as Screen;
const five = screen([page("home"), page("lab"), page("nas"), page("vms", { rail: false }), page("last")]);

/** Does it, and holds that one undo has the file as it was. */
function done(doc: Screen, change: Change<Screen>): Screen {
  const next = change(doc) as Screen;
  expect(next).toBeDefined();
  expect(put(back(diff(doc, next)), next, true).doc).toEqual(doc);
  return next;
}
const said = ({ pages }: Screen) => pages.map(({ id, under }) => (under ? `${under}/${id}` : id)).join(" ");

it("makes a group with its keys opposite the rail, and only once", () => {
  const one = done(five, putInGroup(["vms", "nas"], "lab"));
  expect(said(one)).toBe("home lab lab/vms lab/nas last");
  // Hidden before, it has its key there.
  expect(one.pages.every((one) => one.rail === undefined)).toBe(true);
  expect(one.pinned?.[1]).toMatchObject({
    edge: "right",
    size: 90,
    mode: "room",
    rail: [{ pages: true, which: "together" }],
  });
  const keys = keysOf({ pages: true, which: "together" }, one.pages, one.pages[2] as Page);
  expect(keys.map(({ id }) => id)).toEqual(["lab", "vms", "nas"]);
  const two = done(one, putInGroup(["last"], "home"));
  expect(two.pinned).toEqual(one.pinned);
  expect(done(two, setKeysAt("bottom")).pinned?.[1]).toMatchObject({ edge: "bottom", size: 90 });
  // Who wants none has none, and they don't come again with the next page.
  const none = done(one, setKeysAt("none"));
  expect(keysAt(none)).toBe("none");
  expect(keysAt(done(none, putInGroup(["last"], "home")))).toBe("none");
  expect(done(none, setKeysAt("right")).pinned).toEqual(one.pinned);
});

it("leaves what else is on the rail of the keys alone", () => {
  const lock = { id: "lock", title: "Lock", icon: "lock", tap: { do: "screen.lock" } } as const;
  const keys = { pages: true, which: "together", labels: true } as const;
  const own: Pinned = { id: "own", name: "Mine", edge: "right", size: 70, rail: [keys, { space: true }, lock] };
  const lab = putInGroup(["nas"], "lab")(screen(five.pages, [rail, own])) as Screen;
  expect(lab.pinned).toEqual([rail, own]);
  // The whole rail is moved where it is changed, and not here.
  expect(setKeysAt("top")(lab)).toBe(lab);
  const none = done(lab, setKeysAt("none"));
  expect(none.pinned?.[1]).toEqual({ ...own, rail: [{ space: true }, lock] });
  expect(none.pinned?.[2]).toEqual({ id: "second-rail", edge: "right", size: 70, rail: [keys], off: true });
  expect(keysAt(none)).toBe("none");
  // They don't come again by themselves, and come alone when they are asked for.
  expect(done(none, putInGroup(["vms"], "lab")).pinned).toEqual(none.pinned);
  const top = done(none, setKeysAt("top"));
  expect(top.pinned?.[1]).toEqual(none.pinned?.[1]);
  expect(top.pinned?.[2]).toMatchObject({ edge: "top", rail: [keys] });
  expect(top.pinned?.[2]?.off).toBeUndefined();
  // Hidden by the user, the lock stays hidden.
  const hidden = { ...lab, pinned: [rail, { ...own, off: true }] } as Screen;
  const again = done(hidden, setKeysAt("right"));
  expect(again.pinned?.[1]).toEqual({ ...own, off: true, rail: [{ space: true }, lock] });
  expect(keysAt(again)).toBe("right");
  // With two rails for them, both are without.
  const two = { ...lab, pinned: [rail, own, { ...own, id: "more", rail: [keys] }] } as Screen;
  expect(keysAt(done(two, setKeysAt("none")))).toBe("none");
});

it("gives a page its key back however it leaves its group", () => {
  const lab = putInGroup(["nas", "vms"], "lab")(five) as Screen;
  const hidden = {
    ...lab,
    pages: lab.pages.map((one) => (one.id === "nas" ? { ...one, rail: false } : one)),
  } as Screen;
  const ways = [
    removePage("lab"),
    takeOut(["nas"]),
    setGroup("lab", ["vms"]),
    dropPage("nas", { before: "home" }),
    dropPage("nas", { into: "last" }),
  ];
  for (const way of ways) {
    const nas = done(hidden, way).pages.find(({ id }) => id === "nas");
    expect(nas?.under).not.toBe("lab");
    expect(nas?.rail).toBeUndefined();
  }
});

it("lays the keys where nothing is pinned yet", () => {
  const item = (edge: Pinned["edge"], more = {}): Pinned => ({
    id: `on-${edge}`,
    widget: "sidegrid/value",
    edge,
    ...more,
  });
  const at = (pinned: Pinned[], more?: Partial<Screen>) =>
    keysAt(putInGroup(["nas"], "lab")(screen(five.pages, pinned, more)) as Screen);
  expect(at([])).toBe("right");
  expect(at([rail, item("right")])).toBe("bottom");
  expect(at([rail, item("right", { off: true })])).toBe("right");
  expect(at([rail, item("right"), item("bottom")])).toBe("top");
  expect(at([rail, item("right"), item("bottom"), item("top")])).toBe("right");
  expect(at([{ ...rail, edge: "bottom" }], { island: { edge: "top" } })).toBe("right");
});

it("takes the pages of a group along into another one, and never makes a second level", () => {
  const lab = putInGroup(["nas", "vms"], "lab")(five) as Screen;
  expect(said(done(lab, putInGroup(["lab"], "home")))).toBe("home home/lab home/nas home/vms last");
  expect(said(done(lab, putInGroup(["lab", "nas"], "last")))).toBe("home last last/lab last/nas last/vms");
  expect(putInGroup(["home"], "nas")(lab)).toBeUndefined();
  expect(putInGroup(["gone"], "lab")(lab)).toBeUndefined();
  // One that is hidden in its group stays so while it only comes along.
  const hidden = {
    ...lab,
    pages: lab.pages.map((one) => (one.id === "nas" ? { ...one, rail: false } : one)),
  } as Screen;
  expect(putInGroup(["lab"], "home")(hidden)?.pages.find(({ id }) => id === "nas")?.rail).toBe(false);
});

it("takes pages out, and changes who is in a group in one go", () => {
  const lab = putInGroup(["nas", "vms"], "lab")(five) as Screen;
  const hidden = {
    ...lab,
    pages: lab.pages.map((one) => (one.id === "nas" ? { ...one, rail: false } : one)),
  } as Screen;
  const out = done(hidden, takeOut(["nas"]));
  expect(said(out)).toBe("home lab lab/vms nas last");
  expect(out.pages.find(({ id }) => id === "nas")).toEqual(page("nas"));
  expect(said(done(lab, setGroup("lab", ["vms", "last"])))).toBe("home lab lab/vms lab/last nas");
  expect(setGroup("lab", ["nas", "vms"])(lab)).toBe(lab);
  const more = done(lab, addToGroup("lab"));
  expect(said(more)).toBe("home lab lab/nas lab/vms lab/page-6 last");
});

it("knows a drop on a page from one between pages", () => {
  const lab = putInGroup(["nas", "vms"], "lab")(five) as Screen;
  const tiles = lab.pages.map(({ id }, i) => ({ id, left: i * 100, right: i * 100 + 98, top: 0, bottom: 30 }));
  const dropped = (id: string, x: number) => {
    const next = dropPage(id, spotAt(lab.pages, id, tiles, x, 15))(lab);
    return next && said(next);
  };
  // home, lab, nas, vms, last: the middle of a page is that page, and its sides are beside it.
  expect(dropped("last", 50)).toBe("home home/last lab lab/nas lab/vms");
  expect(dropped("last", 10)).toBe("last home lab lab/nas lab/vms");
  expect(dropped("last", 90)).toBe("home last lab lab/nas lab/vms");
  expect(dropped("last", 105)).toBe("home last lab lab/nas lab/vms");
  // Everywhere else in a group is in it.
  expect(dropped("last", 150)).toBe("home lab lab/nas lab/vms lab/last");
  expect(dropped("last", 290)).toBe("home lab lab/nas lab/last lab/vms");
  expect(dropped("vms", 150)).toBe("home lab lab/vms lab/nas last");
  expect(dropped("nas", 390)).toBe("home lab lab/vms lab/nas last");
  expect(dropped("nas", 900)).toBe("home lab lab/vms last nas");
  expect(dropped("nas", 10)).toBe("nas home lab lab/vms last");
  // A group goes as one, and onto a page all of it comes along.
  expect(dropped("lab", 900)).toBe("home last lab lab/nas lab/vms");
  expect(dropped("lab", 50)).toBe("home home/lab home/nas home/vms last");
  expect(dropped("lab", 250)).toBeUndefined();
});

it("comes to no page that is out of sight", () => {
  const tiles = five.pages.map(({ id }, i) => ({ id, left: i * 100, right: i * 100 + 98, top: 0, bottom: 30 }));
  const box = { left: 150, right: 330, top: 0, bottom: 30 };
  const over = (x: number) => {
    const seen = seenIn(tiles, box, x, 15);
    return spotAt(five.pages, "home", seen.tiles, seen.x, seen.y);
  };
  expect(seenIn(tiles, box, 0, 15).tiles.map(({ id }) => id)).toEqual(["lab", "nas", "vms"]);
  expect(over(20)).toEqual({ before: "lab" });
  expect(over(900)).toEqual({ before: "last" });
  // Where all are seen, behind them is the end.
  const all = seenIn(tiles, { ...box, left: 0, right: 600 }, 700, 15);
  expect(spotAt(five.pages, "home", all.tiles, all.x, all.y)).toEqual({});
});
