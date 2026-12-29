// What the form writes: a file that is opened in it and written back says the same, and nothing it doesn't know or show is lost.
import { expect, it } from "vitest";
import type { ListSetting, Setting, Widget } from "../../formats/types.ts";
import {
  type Chosen,
  changeItem,
  defaultOf,
  fits,
  follow,
  GONE,
  isDefault,
  isEditedIn,
  moveItem,
  nowOf,
  put,
  putField,
  unknownIn,
  usedBy,
  wear,
  wornOf,
} from "./settings.ts";

const FILES = import.meta.glob<Widget>("../../../builtin/widgets/*/widget.json", { eager: true, import: "default" });
const widgets = Object.entries(FILES).map(([path, widget]): [string, Widget] => [path.split("/").at(-2) ?? "", widget]);

/** Of a newer version, and of a package that is gone. */
const NEWER = { "from-tomorrow": { deep: [1, { two: null }] }, colour: "blue" };

/** Something else than its default. */
function other(setting: Setting): unknown {
  const usual = defaultOf(setting);
  if (setting.type === "switch") return !usual;
  if (setting.type === "number") return usual === setting.max ? setting.min : (setting.max ?? Number(usual) + 1);
  if (setting.type === "choice") {
    const free = setting.options?.find(({ value }) => value !== usual)?.value ?? "another one";
    return setting.many ? [free] : free;
  }
  if (setting.type === "values") return ["cpu.load"];
  if (setting.type === "list") return [{ made: "up" }];
  return setting.type === "action" ? { page: "one" } : "something else";
}

it.each(widgets)("%s is the same after it was opened, changed and put back", (_, { settings = [], presets = [] }) => {
  for (const set of [{}, ...presets.map((preset) => preset.settings)]) {
    const said = settings.reduce<Chosen | undefined>((now, one) => put(now, one, nowOf(one, set)), undefined);
    const file: Chosen = { ...said, ...NEWER };
    expect(unknownIn(settings, file)).toEqual(Object.keys(NEWER));
    for (const setting of settings) {
      expect(nowOf(setting, file)).toEqual(nowOf(setting, set));
      expect(put(file, setting, nowOf(setting, file))).toEqual(file);
      // The others stay, also those that this one hides.
      const changed = put(file, setting, other(setting));
      expect(nowOf(setting, changed)).toEqual(other(setting));
      expect(put(changed, setting, nowOf(setting, file))).toEqual(file);
      const { [setting.id]: _, ...rest } = file;
      expect(put(changed, setting, defaultOf(setting))).toEqual(rest);
    }
  }
});

it.each(widgets)("%s wears each of its presets, and none again", (_, { settings = [], presets = [] }) => {
  for (const preset of presets) {
    const worn = wear(settings, presets, preset, NEWER);
    expect(worn).toMatchObject(NEWER);
    expect(wornOf(settings, presets, worn)?.id).toBe(preset.id);
    expect(wear(settings, presets, undefined, worn)).toEqual(NEWER);
    // What the user filled in stays with a preset that says nothing of it.
    for (const setting of settings) {
      if (setting.type !== "list" && setting.type !== "values" && setting.type !== "text") continue;
      if (Object.hasOwn(preset.settings, setting.id)) continue;
      const own = { [setting.id]: other(setting) };
      expect(wear(settings, presets, preset, own)).toMatchObject(own);
    }
  }
});

it("leaves the file without settings when the last one is as it comes", () => {
  const setting: Setting = { type: "switch", id: "on", title: "On", default: true };
  expect(put({ on: false }, setting, true)).toBeUndefined();
});

it("finds an item of a list that somebody else moved, and leaves one that is gone", () => {
  const [a, b, c] = [{ id: 1 }, { id: 2 }, { id: 3 }];
  expect(changeItem(a, 0, { id: 9 })([c, b, a])).toEqual([c, b, { id: 9 }]);
  expect(changeItem(a, 0, { id: 9 })([b, c])).toBe(GONE);
  expect(moveItem(c, 2, -1)([a, b, c])).toEqual([a, c, b]);
  expect(moveItem(a, 0, -1)([a, b])).toEqual([a, b]);
});

it("takes a list that differs only in empty fields for its default", () => {
  const field: Setting = { type: "text", id: "name", title: "Name", default: "" };
  const list: ListSetting = { type: "list", id: "l", title: "L", fields: [field], default: [{ value: "a", name: "" }] };
  const back = putField({ value: "a", name: "typed" }, field, "");
  expect(isDefault(list, [back])).toBe(true);
  expect(isDefault(list, [{ value: "b" }])).toBe(false);
});

it("follows each item of a list to where it is after a change, and takes no other one for it", () => {
  const [a, b, c, z] = ["a", "b", "c", "z"].map((name) => ({ name, value: `${name}.load` }));
  // Another window put one in front, took one away, or turned them round.
  expect(follow([a, b, c], [z, a, b, c])).toEqual([undefined, 0, 1, 2]);
  expect(follow([a, b, c], [a, c])).toEqual([0, 2]);
  expect(follow([a, b, c], [c, a, b])).toEqual([2, 0, 1]);
  // Typed in, also with the undo of it.
  expect(follow([a, b, c], [a, { ...b, name: "bee" }, c])).toEqual([0, 1, 2]);
  expect(follow([a, b], [a, { value: b.value }])).toEqual([0, 1]);
  // Another one lies where it was.
  expect(follow([a, b, c], [a, z, c])).toEqual([0, undefined, 2]);
  expect(follow([a, b], [{ ...a, name: "ay" }])).toEqual([undefined]);
  expect(follow([a, b], [b, { ...a, name: "ay" }])).toEqual([1, undefined]);
  expect(follow([a, a, b], [a, b])).toEqual([0, 2]);
});

it("keeps an item of a list the same one when its value is another, though its number went with that", () => {
  const fields: ListSetting["fields"] = [
    { type: "value", id: "value", title: "Value", default: "" },
    { type: "number", id: "most", title: "Most", of: "value", default: 0 },
  ];
  const setting: ListSetting = { type: "list", id: "all", title: "All", key: "value", fields, default: [] };
  const [a, b] = [
    { value: "cpu.load", most: 80 },
    { value: "cpu.temp", most: 70 },
  ];
  const isChanged = isEditedIn(setting);
  expect(follow([a, b], [{ value: "mem.used" }, b], isChanged)).toEqual([0, 1]);
  expect(follow([a, b], [{ value: "mem.used", most: 80 }, b], isChanged)).toEqual([0, 1]);
  const [value, most] = fields as [Setting, Setting];
  // What another item is found by can't be chosen again, and only that.
  const all = [a, b, {}];
  expect([...(usedBy(setting, all, 1, value) ?? [])]).toEqual(["cpu.load"]);
  expect(usedBy(setting, all, 1, most)).toBeUndefined();
});

it.each(widgets)("%s has room for each of its defaults and presets", (_, { settings = [], presets = [] }) => {
  for (const setting of settings) {
    expect(fits(setting, defaultOf(setting))).toBe(true);
    for (const { settings: set } of presets) expect(fits(setting, (set as Chosen)[setting.id])).toBe(true);
  }
});

it("knows what is of the kind a setting had in another version", () => {
  const base = { id: "one", title: "One" };
  const one: Setting = { ...base, type: "choice", default: "a" };
  const many: Setting = { ...base, type: "choice", many: true, default: [] };
  const field: Setting = { ...base, type: "text", default: "" };
  const list: Setting = { ...base, type: "list", fields: [field], default: [] };
  const action: Setting = { ...base, type: "action" };
  expect([one, many, list].map((setting) => fits(setting, "a"))).toEqual([true, false, false]);
  expect([one, many, list].map((setting) => fits(setting, ["a"]))).toEqual([false, true, true]);
  expect([{ page: "a" }, [{ do: "a.b" }], [], [3], { keys: 3 }].map((value) => fits(action, value))).toEqual([
    true,
    true,
    false,
    false,
    false,
  ]);
});
