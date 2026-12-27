// Pages come into a group and out of it without losing anything, and the keys to switch between them come once.
import { expect, it } from "vitest";
import { keysOf } from "../../../engine/grid/together.ts";
import type { Page, Pinned, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { back, diff, put } from "../../files/parts.ts";
import { addToGroup, dropPage, keysAt, putInGroup, setGroup, setKeysAt, spotAt, takeOut } from "./groups.ts";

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
