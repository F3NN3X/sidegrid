// Nothing on a rail is lost in its editor: each thing on the rails there are, opened, changed and put back, is the same file.
import { expect, it } from "vitest";
import type { Pinned, RailItem, Screen } from "../../../../formats/types.ts";
import type { Change } from "../../../files/document.ts";
import { back, diff, put } from "../../../files/parts.ts";
import { changeItem, moveItem, removeItem } from "../../../form/settings.ts";
import { movePage, orderPage, removePage, setUnder } from "../../pages/changes.ts";
import { ALL_PAGES, addTo, inOrder, knownBy, markPage, onOne, onRail, pagePart, partOf } from "./changes.ts";
import { readyFor } from "./ready.ts";

const FILES = import.meta.glob<string>(
  [
    "../../../../../builtin/screens/*/screen.json",
    "../../../../../crates/*/tests/fixtures/packages/*/screens/*/screen.json",
  ],
  { eager: true, import: "default", query: "?raw" },
);
const rails = Object.values(FILES).flatMap((text) => {
  const { title, pinned = [] } = JSON.parse(text) as Screen;
  return pinned.flatMap(({ id, rail }): [string, string, string][] => (rail ? [[title, id, text]] : []));
});
const written = (doc: unknown) => JSON.stringify(doc);
const railOf = (doc: Screen, id: string) =>
  doc.pinned?.find((one) => one.id === id)?.rail as NonNullable<Pinned["rail"]>;

it.each(rails)("%s: what is on %s is the same after its editor", (_, id, text) => {
  const screen = JSON.parse(text) as Screen;
  const was = written(screen);
  const rail = railOf(screen, id);
  const page = screen.pages[0].id;
  for (const [at, item] of rail.entries()) {
    for (const change of [onOne(id, knownBy(item), (now) => now), onRail(id, changeItem(item, at, item))])
      expect(written(change(screen))).toBe(was);
    const changes: Change<Screen>[] = [
      onRail(id, moveItem(item, at, 1)),
      onRail(id, removeItem(item, at)),
      onOne(id, knownBy(item), (now) => ({ ...now, labels: "labels" in now ? undefined : true }) as RailItem),
      addTo(id, item),
      markPage(page, () => "screen.locked"),
    ];
    for (const change of changes) {
      const next = change(screen);
      if (next) expect(written(put(back(diff(screen, next)), next, true).doc)).toBe(was);
    }
  }
});

it("gives each thing on a rail an id that nobody has, and never leaves a rail with nothing on it", () => {
  const screen = JSON.parse(rails[0]?.[2] as string) as Screen;
  const id = rails[0]?.[1] as string;
  const own = { value: "input:{0.0.1.00000000}.{ab-1}", title: "A {time}" };
  const ready = readyFor({ screen, page: screen.pages[0].id, inputs: [own], screens: [own, own] });
  let now = screen;
  for (const { item } of [...ready, ...ready]) now = addTo(id, item)(now) as Screen;
  const names = railOf(now, id).map(knownBy);
  expect(new Set(names).size).toBe(names.length);
  expect(addTo(id, { pages: true })(now)).toBeUndefined();
  const [only] = railOf(screen, id);
  expect(onRail(id, removeItem(only, 0))(screen)).toBeUndefined();
});

it("takes away what opens a page with that page, and leaves everything else", () => {
  const to = (page: string) => ({ page });
  const keys = [
    { title: "Out", tap: to("gone") },
    { title: "In", tap: [to("gone"), to("here")] },
  ];
  // A list of keys, and what only looks like one.
  const buttons = [
    { title: "Out", do: to("gone"), hold: to("here") },
    { title: "In", do: to("here") },
  ];
  const settings = {
    list: [],
    rows: [[1], []],
    own: [{ page: "gone", keys: "ctrl" }, { remember: to("gone") }],
    buttons,
  };
  const left = { ...settings, buttons: [{ title: "Out", hold: to("here") }, buttons[1]] };
  const rail = [{ pages: true }, { id: "a", title: "A", tap: to("gone") }, { id: "b", title: "B", tap: { keys } }];
  const card = { id: "c", widget: "sidegrid/clock", at: [0, 0, 1, 1], settings };
  const more = { tap: to("gone"), hold: to("here"), swipe: { left: to("gone"), right: to("here") } };
  const screen = {
    pages: [
      { id: "here", title: "Here", cards: [{ ...card, ...more }, card] },
      { id: "gone", title: "Gone", cards: [] },
    ],
    pinned: [{ id: "rail", edge: "left", size: 80, rail }],
  } as unknown as Screen;
  const next = removePage("gone")(screen) as Screen;
  expect(next.pages[0].cards).toEqual([
    { ...card, settings: left, hold: to("here"), swipe: { right: to("here") } },
    { ...card, settings: left },
  ]);
  expect(railOf(next, "rail")).toEqual([rail[0], { ...rail[2], tap: { keys: [{ title: "In", tap: [to("here")] }] } }]);
});

it("takes a rail away with the page that all on it opened, but not the last one with the pages", () => {
  const page = (id: string) => ({ id, title: id, cards: [] });
  const only = (id: string) => ({
    id,
    edge: "right",
    size: 80,
    rail: [{ id: "a", title: "A", tap: { page: "gone" } }],
  });
  const first = { id: "rail", edge: "left", size: 80, rail: [{ pages: true }] };
  const screen = (...pinned: object[]) => ({ pages: [page("here"), page("gone")], pinned }) as unknown as Screen;
  const both = screen(only("second"), first);
  const next = removePage("gone")(both) as Screen;
  expect(next.pinned).toEqual([first]);
  expect(written(put(back(diff(both, next)), next, true).doc)).toBe(written(both));
  const pages = { ...only("second"), rail: [{ pages: true }] };
  expect(removePage("gone")(screen(only("second"), only("third")))?.pinned).toEqual([pages]);
  // The other one goes with its page.
  expect(removePage("gone")(screen(only("second"), { ...first, pages: ["gone"] }))?.pinned).toEqual([pages]);
});

it("a page can be moved on the rail and not lost, and what isn't there any more is no part of it", () => {
  const page = (id: string) => ({ id, title: id, cards: [] });
  const rail = [
    { pages: true },
    { space: true },
    { id: "lock", title: "Lock", icon: "lock", tap: { do: "screen.lock" } },
  ];
  const screen = { pages: [page("main"), page("game")], pinned: [{ id: "rail", rail }] } as unknown as Screen;
  const [main] = screen.pages;
  expect(inOrder(moveItem(main, 0, 1))(screen)?.pages.map(({ id }) => id)).toEqual(["game", "main"]);
  expect(inOrder(removeItem(main, 0))(screen)).toBeUndefined();
  const part = (id: string | undefined) => partOf(screen, rail as RailItem[], id);
  expect(part(pagePart("main"))).toEqual({ page: main });
  expect(part(ALL_PAGES)).toEqual({ item: rail[0] });
  expect(part("lock")).toEqual({ item: rail[2] });
  for (const gone of [undefined, "lock-2", pagePart("music")]) expect(part(gone)).toBeUndefined();
});

it("keeps the pages under one that is taken away, and puts them back under it with an undo", () => {
  const page = (id: string, under?: string) => ({ id, title: id, cards: [], ...(under && { under }) });
  const screen = {
    title: "One",
    pages: [page("home"), page("sound"), page("mixer", "sound"), page("mics", "sound"), page("last")],
  } as unknown as Screen;
  const was = written(screen);
  const next = removePage("sound")(screen) as Screen;
  expect(next.pages).toEqual([page("home"), page("mixer"), page("mics"), page("last")]);
  expect(written(put(back(diff(screen, next)), next, true).doc)).toBe(was);

  const ids = (doc: Screen | undefined) => doc?.pages.map(({ id }) => id).join(" ");
  // A page takes those under it along, and they stay with it.
  expect(ids(movePage("sound", 1)(screen))).toBe("home last sound mixer mics");
  expect(ids(movePage("mixer", 1)(screen))).toBe("home sound mics mixer last");
  expect(movePage("mics", 1)(screen)).toBeUndefined();
  expect(ids(orderPage("home", "mics")(screen))).toBe("sound mixer mics home last");
  expect(orderPage("mics", "home")(screen)?.pages.map(({ id }) => id)).toEqual([
    "home",
    "sound",
    "mics",
    "mixer",
    "last",
  ]);
  // One level, and never a ring.
  expect(setUnder("home", "mixer")(screen)).toBeUndefined();
  expect(setUnder("sound", "home")(screen)).toBeUndefined();
  const under = setUnder("home", "sound")(screen) as Screen;
  expect(ids(under)).toBe("sound mixer mics home last");
  expect(under.pages[3]).toEqual(page("home", "sound"));
  expect(ids(inOrder(moveItem(under.pages[3], 2, -1), "sound")(under))).toBe("sound mixer home mics last");
});
