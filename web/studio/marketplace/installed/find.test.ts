import { expect, test } from "vitest";
import type { WireMarketPackage, WireMarketUpdate, WirePackage } from "../../../formats/types.ts";
import { found, grouped, type Item, insideOf, kindsOf, wordOf } from "./find.ts";

const named = (...titles: string[]) => titles.map((title) => ({ id: title.toLowerCase(), title }));
const inside = (more: Partial<NonNullable<WirePackage["inside"]>> = {}) => ({
  plugin: false,
  widgets: [],
  themes: [],
  screens: [],
  ...more,
});
const item = (title: string, more: Partial<WirePackage> = {}, rest: Omit<Item, "own"> = {}): Item => ({
  own: {
    id: `acme.${title.toLowerCase()}`,
    title,
    version: "1.2.0",
    author: "acme",
    state: "ok",
    kept: false,
    may: [],
    shared: false,
    needs: [],
    inside: inside(),
    ...more,
  },
  ...rest,
});
const update = (state: WireMarketUpdate["state"]): Omit<Item, "own"> => ({ update: { id: "acme.one", state } });
const titles = (items: readonly Item[]) => items.map(({ own }) => own.title);

const box = item("Box", { inside: inside({ plugin: true, widgets: named("Shelf", "Lamp") }) });
const steel = item("Steel", { inside: inside({ themes: named("Night") }), author: "Somebody" });
const all = [item("Zoo 10"), steel, item("Zoo 9"), box];

test("names, publishers and what is in it are looked through, and all words have to be there", () => {
  expect(titles(found(all, "lamp", undefined, "name"))).toEqual(["Box"]);
  expect(titles(found(all, "NIGHT some", undefined, "name"))).toEqual(["Steel"]);
  expect(found(all, "night acme.box", undefined, "name")).toEqual([]);
});

test("they are by name as people count, or by the first kind that is in them", () => {
  expect(titles(found(all, "", undefined, "name"))).toEqual(["Box", "Steel", "Zoo 9", "Zoo 10"]);
  const some = [steel, item("Art", { inside: inside({ screens: named("Art") }) }), box, item("Any")];
  expect(titles(found(some, "", undefined, "kind"))).toEqual(["Box", "Steel", "Art", "Any"]);
  expect(titles(found(some, "", "widgets", "kind"))).toEqual(["Box"]);
});

test("what is in one whose files are gone is what Themely says", () => {
  expect(kindsOf(box)).toEqual(["plugin", "widgets"]);
  expect(insideOf(box.own)).toBe("Data source, 2 widgets");
  const gone = item("Gone", { state: "missing", inside: undefined });
  expect(kindsOf(gone)).toEqual([]);
  expect(insideOf(gone.own)).toBe("");
  expect(kindsOf({ ...gone, listed: { kinds: ["themes"] } as WireMarketPackage })).toEqual(["themes"]);
});

test("one that is off or lacks something says so before anything of an update", () => {
  expect(wordOf(item("One", { state: "pulled" }, update("newer")))).toMatchObject({ word: "Disabled · withdrawn" });
  const needs: WirePackage["needs"] = [{ id: "acme.nas", title: "Nas", version: "1.0.0", state: "missing" }];
  expect(wordOf(item("One", { needs }, update("asks")))).toMatchObject({ word: "Missing dependency" });
  expect(wordOf(item("One", {}, update("asks")))).toEqual({ word: "Approval required", waits: true });
  expect(wordOf(item("One", {}, update("newest")))).toBeUndefined();
  // Nobody has said how it stands, and the list has a newer one.
  expect(wordOf(item("One", {}, { isBehind: true }))?.word).toBe("Update available");
  expect(wordOf(item("One"))).toBeUndefined();
});

test("what waits for the user is first, and shared files are by themselves", () => {
  const groups = grouped([
    item("Fine"),
    item("Garden", { shared: true }),
    item("Changed", { shared: true, state: "changed" }),
    item("Newer", {}, update("newer")),
    item("Asks", {}, update("asks")),
  ]);
  expect(groups.map(({ title, items }) => [title, titles(items)])).toEqual([
    ["Needs attention", ["Changed", "Asks"]],
    ["Installed packages", ["Fine", "Newer"]],
    ["Shared files", ["Garden"]],
  ]);
  expect(grouped([])).toEqual([]);
  // One that is in use stays where it is.
  const held = new Map([["acme.asks", "Installed packages"]]);
  expect(grouped([item("Asks", {}, update("asks"))], held).map(({ title }) => title)).toEqual(["Installed packages"]);
});
