// The widget's own settings and presets: what each kind needs, where one is used, a part's field that follows one, and what becomes of it all
// when one goes. Pure.
import { type Get, holds, namesIn } from "../../../engine/logic/condition.ts";
import { safe } from "../../../engine/values/names.ts";
import type { Condition, Preset, Setting, Widget } from "../../../formats/types.ts";
import { put as putField } from "../../files/fields.ts";
import { idFor, nextId } from "../../files/names.ts";
import { same } from "../../files/parts.ts";
import type { Chosen, Item } from "../../form/settings.ts";
import type { Field } from "./fields.ts";
import { LONGEST, MOST } from "./limits.ts";
import { fitting } from "./lost.ts";
import { GOES, isBox, type Not, saysOfItem } from "./move.ts";
import { kindOf, lineOf, nameOf, ownText, partsOf, type Spec, settingsIn } from "./parts.ts";

type Kind = Setting["type"];
/** What each kind is called, and what it starts as. */
export const KINDS: readonly { type: Kind; title: string; start: object }[] = [
  { type: "switch", title: "On or off", start: { default: true } },
  {
    type: "choice",
    title: "One of several",
    start: {
      default: "one",
      options: [
        { value: "one", title: "One" },
        { value: "two", title: "Two" },
      ],
    },
  },
  { type: "number", title: "Number", start: { default: 0 } },
  { type: "text", title: "Text", start: { default: "" } },
  { type: "value", title: "Value", start: { default: "" } },
  { type: "values", title: "Several values", start: { default: [] } },
  { type: "icon", title: "Icon", start: { default: "" } },
  { type: "picture", title: "Picture", start: {} },
  { type: "time", title: "Date and time", start: { default: "" } },
  { type: "action", title: "Touch action", start: {} },
  {
    type: "list",
    title: "List to fill in",
    start: { default: [], fields: [{ type: "text", id: "name", title: "Name", default: "" }] },
  },
];
export const titleOfKind = (type: Kind) => KINDS.find((one) => one.type === type)?.title ?? "Unsupported version";

const idsOf = (all: readonly { id: string }[]) => new Set(all.map(({ id }) => id));
/** One of this kind, with a name that no other has. */
export function newSetting(
  type: Kind,
  all: readonly Setting[],
  more: object = {},
  called = titleOfKind(type),
): Setting {
  const titles = new Set(all.map(({ title }) => title));
  let title = called.slice(0, LONGEST.setting);
  for (let n = 2; titles.has(title); n++) title = `${called.slice(0, LONGEST.setting - 4)} ${n}`;
  const { start } = KINDS.find((one) => one.type === type) ?? { start: {} };
  return { type, id: idFor(title, idsOf(all), "setting"), title, ...start, ...more } as unknown as Setting;
}

/** With a default it can have: another end of its scale, or an option that went, can leave none. */
export function whole(setting: Setting): Setting {
  if (!("default" in setting)) return setting;
  const { default: now } = setting;
  if (setting.type === "number") {
    const [min, max] = [setting.min ?? -Infinity, setting.max ?? Infinity];
    const ends = min > max ? { min: max, max: min } : {};
    return {
      ...setting,
      ...ends,
      default: Math.min(Math.max(setting.default, Math.min(min, max)), Math.max(min, max)),
    };
  }
  if (setting.type === "choice" && setting.options) {
    const all = [now].flat();
    const left = fitting({ ...setting, many: true } as Setting, all) as (string | number)[];
    const next = setting.many ? left : (left[0] ?? setting.options[0]?.value);
    return same(next, now) ? setting : ({ ...setting, default: next } as Setting);
  }
  const next = fitting(setting, now);
  return next === undefined || same(next, now) ? setting : ({ ...setting, default: next } as Setting);
}

const listed = <K extends "settings" | "presets">(widget: Widget, key: K, all: readonly object[]) =>
  putField(widget, key, all.length > 0 ? (all as Widget[K]) : undefined);
export const withSettings = (widget: Widget, all: readonly Setting[]) => listed(widget, "settings", all);
export const withPresets = (widget: Widget, all: readonly Preset[]) => listed(widget, "presets", all);

/** The widget with this setting changed, and its presets with what it can still be. */
export function changeSetting(widget: Widget, id: string, to: (now: Setting) => Setting): Widget | undefined {
  const before = widget.settings?.find((one) => one.id === id);
  if (!before) return undefined;
  const next = whole(to(before));
  const settings = (widget.settings ?? []).map((one) => (one === before ? next : one));
  const presets = (widget.presets ?? []).map((preset): Preset => {
    const set = preset.settings as Record<string, unknown>;
    if (!Object.hasOwn(set, id)) return preset;
    const value = fitting(next, set[id]);
    return same(value, set[id]) ? preset : ({ ...preset, settings: putField(set, id, value) } as Preset);
  });
  return withPresets(withSettings(widget, settings), presets);
}

// Where one is used

/** What else of a widget can say something by a setting, beside its parts. */
const PLACES: readonly [keyof Widget, string][] = [
  ["needs", "whether there is something to show"],
  ["idle", "the text when there is nothing"],
  ["hint", "the text when there is nothing"],
  ["backdrop", "the picture behind it"],
  ["sky", "the sky behind it"],
  ["shape", "the shape of its card"],
  ["pick", "which arrangement is shown"],
  ["settings", "which settings are offered"],
  ["decides", "what it works out by itself"],
  ["counts", "what it counts"],
  ["details", "what opens about one"],
];
/** The parts that say something by it, and in words where else it is read. */
export function usesOf(widget: Widget, id: string): { parts: { at: string; name: string }[]; others: string[] } {
  const reads = (one: unknown) => settingsIn(one).includes(id);
  const parts = partsOf(widget).flatMap(({ at, spec }) => (reads(spec) ? [{ at, name: nameOf(spec) }] : []));
  const others = PLACES.flatMap(([key, words]) => {
    const { [key]: value } = widget;
    // The view in it is a part.
    const own = key === "details" && value ? { ...(value as object), view: undefined } : value;
    return JSON.stringify(own)?.includes(`set.${id}`) && reads({ own }) ? [words] : [];
  });
  return { parts, others: [...new Set(others)] };
}

/** The parts that say something by a field of a list setting, each by its name. Without that field they would name something that is gone. */
export function usesOfField(widget: Widget, id: string, field: string): string[] {
  const isIt = (list: unknown) => list === `set.${id}` || list === `{set.${id}}`;
  const ofItem = new RegExp(`\\b(?:item|up)\\.${field}(?![\\w-])`);
  const byKey = new RegExp(`\\bset\\.${id}\\.[^"]*\\.${field}(?![\\w-])`);
  const names = partsOf(widget).flatMap(({ at, spec }) => {
    const text = ownText(spec);
    // Of the list itself too: which of its items are shown, and in what order.
    const isInIt = lineOf(widget, at).some((part) => isIt(part.spec[kindOf(part.spec) ?? ""]));
    return (isInIt && ofItem.test(text)) || byKey.test(text) ? [nameOf(spec)] : [];
  });
  return [...new Set(names)];
}

// A field that follows one

/** Its value in the file for this setting, when that is all it says. */
export const settingOf = (value: unknown): string | undefined =>
  typeof value === "string"
    ? /^(?:\{set\.([a-z0-9-]+)\}|set\.([a-z0-9-]+))$/.exec(value)?.slice(1).find(Boolean)
    : undefined;

const isPlain = (value: unknown): value is string => typeof value === "string" && !/[{}]/.test(value);
const isEnd = (n: number) => Math.abs(n) < 1e9;

/** The setting that can stand for a field, and what the field says then. Undefined: a card can't choose this one. */
export function tieOf(
  { control, title, byCard }: Field,
  value: unknown,
): { type: Kind; more: object; called: string; to: (id: string) => unknown } | undefined {
  const braces = (id: string) => `{set.${id}}`;
  const name = (id: string) => `set.${id}`;
  switch (control.is) {
    case "value": {
      if (!isPlain(value) || /^(item|up|set|my|take)\.|^n$/.test(value) || control.only?.includes("list"))
        return undefined;
      return {
        type: "value",
        more: { default: value, ...(control.only && { only: control.only }) },
        called: title,
        to: braces,
      };
    }
    case "text":
      return isPlain(value) ? { type: "text", more: { default: value }, called: title, to: braces } : undefined;
    case "icon":
      return isPlain(value) ? { type: "icon", more: { default: value }, called: title, to: braces } : undefined;
    case "number": {
      if (!byCard || (value !== undefined && typeof value !== "number")) return undefined;
      const { min, max } = control;
      const ends = { ...(isEnd(min) && { min }), ...(isEnd(max) && { max }) };
      return value === undefined
        ? undefined
        : { type: "number", more: { default: value, ...ends }, called: title, to: name };
    }
    case "switch":
      if (!byCard || typeof value === "string") return undefined;
      return { type: "switch", more: { default: value === true }, called: title, to: name };
    case "action":
      return value === undefined || typeof value === "string" || saysOfItem(value)
        ? undefined
        : { type: "action", more: { default: value }, called: title, to: name };
    case "condition": {
      if (!byCard) return undefined;
      const both = (id: string): Condition => {
        if (value === undefined) return name(id);
        const parts =
          typeof value === "object" && value !== null && "all" in value ? (value.all as Condition[]) : [value];
        return { all: [name(id), ...parts] } as Condition;
      };
      return { type: "switch", more: { default: true }, called: "Show it", to: both };
    }
    default:
      return undefined;
  }
}

/** Each card chooses this field from now on, and as long as it doesn't it is what it was. */
export function tie(
  widget: Widget,
  spec: Spec,
  field: Field,
  called: string,
): { spec: Spec; settings: Setting[] } | undefined {
  const { settings = [] } = widget;
  const found = tieOf(field, spec[field.key]);
  if (!found || settings.length >= MOST.settings) return undefined;
  const made = newSetting(found.type, settings, found.more, called);
  return { spec: { ...spec, [field.key]: found.to(made.id) } as Spec, settings: [...settings, made] };
}

// One that goes

const STUCK = Symbol("nothing can stand for it there");
/** What is a condition, by its name in the file. Those of a state are one for each word. */
const CONDITIONS = ["if", "where", "needs"];
/** Texts for people, in which a value stands in braces. In any other a name is meant. */
const TEXTS = [
  "text",
  "heading",
  "note",
  "label",
  "button",
  "title",
  "idle",
  "hint",
  "empty",
  "head",
  "letters",
  "optional",
  "web",
];

/** Where there is a condition for each word. */
const BY_WORD = ["state", "held"];

/** Fields that are left out when a setting that goes was none of these words: then it is as the theme has it. */
const OF_THEME: Readonly<Record<string, readonly unknown[]>> = {
  shape: ["capsule", "flush"],
  frame: ["none", "thin", "thick"],
  gloss: ["soft", "strong"],
  press: ["dip", "glow", "none"],
};
const isOfTheme = (key: string, usual: unknown) =>
  key === "corners" ? typeof usual !== "number" && usual !== "pill" : OF_THEME[key]?.includes(usual) === false;

/** The same without the setting: where it was read there is what it was at first. GOES: it is there only with the setting on. */
function settled(node: unknown, key: string, setting: Setting): unknown {
  const { id } = setting;
  const usual = "default" in setting ? setting.default : undefined;
  const get: Get = (name) => (name === `set.${id}` ? usual : undefined);
  const reads = (one: unknown) => new RegExp(`\\bset\\.${id}(?![a-z0-9-])`).test(JSON.stringify(one) ?? "");
  const stands = (one: unknown, key: string): unknown => {
    if (!reads(one)) return one;
    if (CONDITIONS.includes(key)) {
      const next = condition(one as Condition);
      if (typeof next !== "boolean") return next;
      return next ? undefined : key === "if" ? GOES : STUCK;
    }
    if (typeof one === "string") return text(one, key);
    if (Array.isArray(one)) {
      const all = one.map((each) => stands(each, key));
      if (all.includes(STUCK)) return STUCK;
      const left = all.filter((each) => each !== GOES);
      return left.length === 0 ? GOES : left;
    }
    const isPart = kindOf(one as object) !== undefined;
    const next: Record<string, unknown> = {};
    for (const [name, value] of Object.entries(one as object)) {
      const now = BY_WORD.includes(key) ? word(value) : stands(value, name);
      if (now === STUCK) return STUCK;
      if (now === undefined && value !== undefined && name === kindOf(one as object)) return STUCK;
      if (now === undefined) continue;
      if (now !== GOES) next[name] = now;
      // The part with this condition, or one with nothing left in it.
      else if (name === "if") return key === "settings" ? { ...(one as object), if: undefined } : GOES;
      else if (isPart && (name === kindOf(one as object) || name === "as" || name === "columns")) return GOES;
      else if (name === "cell") return GOES;
      else if (name !== "middle") return STUCK;
    }
    // A colour with no word left is none, and neither is the look of a tile. Neither can stand in a file.
    return (BY_WORD.includes(key) || key === "tile") && Object.keys(next).length === 0 ? undefined : next;
  };
  const word = (one: unknown) => {
    const next = reads(one) ? condition(one as Condition) : one;
    return next === false ? undefined : next === true ? STUCK : next;
  };
  const text = (one: string, key: string): unknown => {
    if (settingOf(one) === id) {
      if (isOfTheme(key, usual)) return undefined;
      if (usual === undefined || (usual === "" && !TEXTS.includes(key))) return STUCK;
      // An option that stands for no value, and a number of them that stands for all.
      if (usual === "none" || (usual === 0 && key === "limit")) return undefined;
      // Of several values one alone can't stand there, and Auto is no name.
      return Array.isArray(usual) || "auto" in setting ? STUCK : (usual as unknown);
    }
    if (Array.isArray(usual) || typeof usual === "object" || usual === undefined || "auto" in setting) return STUCK;
    const filled = one.replaceAll(`{set.${id}}`, (_, at: number) => {
      const isInName = !TEXTS.includes(key) || one.slice(0, at).split("{").length > one.slice(0, at).split("}").length;
      return isInName ? safe(usual) : String(usual);
    });
    return reads(filled) ? STUCK : filled;
  };
  const condition = (one: Condition): Condition | boolean | typeof STUCK => {
    if (!reads(one)) return one;
    if (typeof one === "string") return one.includes("{") ? (text(one, "value") as typeof STUCK) : holds(one, get);
    if ("all" in one || "any" in one) {
      const [way, end] = "all" in one ? (["all", false] as const) : (["any", true] as const);
      const parts = ((one as unknown as Record<string, unknown>)[way] as Condition[]).map(condition);
      if (parts.includes(STUCK)) return STUCK;
      if (parts.includes(end)) return end;
      const left = parts.filter((part) => typeof part !== "boolean") as Condition[];
      return left.length === 0
        ? !end
        : left.length === 1
          ? (left[0] as Condition)
          : ({ [way]: left } as unknown as Condition);
    }
    if (one.value === `set.${id}`)
      return namesIn(one).length > 1 || /"[^"]*\{/.test(JSON.stringify([one.is, one.not])) ? STUCK : holds(one, get);
    const next = Object.entries(one).map(([name, value]) => [name, stands(value, name)]);
    return next.some(([, value]) => value === STUCK || value === GOES) ? STUCK : Object.fromEntries(next);
  };
  return stands(node, key);
}

export interface Gone {
  widget: Widget;
  /** How many parts go along, as they were only there with it on. */
  parts: number;
}

/**
 * The widget without this setting. What was read of it is from now on what it was before a card chose anything. `why`: something can't be
 * without it.
 */
export function withoutSetting(widget: Widget, id: string): Gone | Not {
  const { settings = [], presets = [] } = widget;
  const own = settings.find((one) => one.id === id);
  if (!own) return { why: "It no longer exists" };
  let next: Widget = withSettings(
    widget,
    settings.filter((one) => one !== own),
  );
  for (const key of [
    "settings",
    "needs",
    "idle",
    "hint",
    "backdrop",
    "sky",
    "shape",
    "decides",
    "counts",
    "view",
    "details",
    "pick",
  ] as const) {
    if (next[key] === undefined) continue;
    const now = settled(next[key], key, own);
    const isOptional = key === "pick" || key === "backdrop" || key === "sky" || key === "needs";
    if (now === STUCK || (now === GOES && !isOptional)) return stuck(widget, id);
    if (now !== next[key]) next = putField(next, key, (now === GOES ? undefined : now) as never);
  }
  // One with nothing said of when would be used always, which a file can't say.
  if (next.pick?.some((one) => !one.below && !one.if && !one.rail)) return stuck(widget, id);
  if (next.layouts) {
    const all = Object.entries(next.layouts).map(([name, one]) => [name, settled(one, "layouts", own)]);
    if (all.some(([, one]) => one === STUCK || one === GOES)) return stuck(widget, id);
    if (all.some(([name, one]) => one !== next.layouts?.[name as string]))
      next = { ...next, layouts: Object.fromEntries(all) };
  }
  if (presets.some(({ settings }) => Object.hasOwn(settings, id))) {
    const left = presets.map((one) => ({
      ...one,
      settings: putField(one.settings as Record<string, unknown>, id, undefined),
    }));
    next = withPresets(next, left.filter(({ settings }) => Object.keys(settings).length > 0) as Preset[]);
  }
  const count = (of: Widget) => partsOf(of).filter(({ spec }) => !isBox(spec)).length;
  return { widget: next, parts: count(widget) - count(next) };
}
function stuck(widget: Widget, id: string): Not {
  const { parts, others } = usesOf(widget, id);
  const names = [...new Set([...parts.map(({ name }) => name), ...others])];
  return { why: `This can't be without it: ${names.join(", ")}. Choose something else there first` };
}

/** All that is chosen now, as a preset. */
export function newPreset(widget: Widget, chosen: Chosen | undefined, called: string): Preset {
  const { presets = [] } = widget;
  const title = called.slice(0, LONGEST.preset);
  return { id: nextId(idFor(title, new Set(), "look"), idsOf(presets)), title, settings: ofPreset(widget, chosen) };
}
/** What of these choices a preset can have: nothing that can't be chosen any more, and no picture, as those are the user's own. */
export const ofPreset = ({ settings = [] }: Widget, chosen: Chosen = {}): Chosen => shared(settings, chosen);

const shared = (settings: readonly Setting[], chosen: Chosen): Chosen =>
  Object.fromEntries(
    settings.flatMap((setting) => {
      const value = fitting(setting, chosen[setting.id]);
      if (value === undefined || setting.type === "picture") return [];
      // An icon can be a picture too, or letters. A widget itself has only those that come with Sidegrid.
      if (setting.type === "icon" && !/^[\w-]*$/.test(String(value))) return [];
      if (setting.type !== "list") return [[setting.id, value]];
      return [[setting.id, (value as Item[]).map((item) => shared(setting.fields as readonly Setting[], item))]];
    }),
  );
