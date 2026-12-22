// The numbers on a card, which can be told otherwise there: those its arrangement draws now, and those the user chose for it.
import { arrange } from "../../../engine/arrange.ts";
import { own } from "../../../engine/own.ts";
import { type Names, pieces } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Card, Element, Setting, Widget } from "../../../formats/types.ts";
import { type Chosen, nowOf } from "../../form/settings.ts";

export interface Shown {
  /** What the card has it under. */
  name: string;
  title: string;
  /** Whose it is, when it is of one of a list, such as a drive. */
  of?: string;
  /** What its source says of it. */
  info: Info;
  /** Its name is on the card, and can be another one. */
  isNamed: boolean;
}

type Fields = Readonly<Record<string, Info>> | undefined;

/** Those that go through a list: what is in them is about its items. */
export const LISTS = ["repeat", "table", "timeline", "chart", "heat", "share"];
/** Says when something is shown or what a touch does, and never what is read there. */
const SILENT = new Set(["if", "state", "tap", "hold", "swipe", "optional", "id", "style", "icon", "tint", ...LISTS]);
/** These have the name of their value on them, when the widget says no other. */
const NAMED = ["stat", "gauge", "fader", "toggle"];
const isNumber = (info: Info | undefined): info is Info => info !== undefined && (info.type ?? "number") === "number";

/** The names in a text: all of it, or those in braces without how they are written. */
const namesIn = (text: string): string[] =>
  pieces(text).flatMap((piece) => (typeof piece === "string" ? [] : piece.name.replace(/:\w+$/, "").split(" of ")));

/** The last word of a name, for a value that nobody gave a title: Load for `cpus.auto.load`. */
const wordOf = (name: string) => {
  const last = name.slice(name.lastIndexOf(".") + 1).replaceAll("-", " ");
  return last.charAt(0).toUpperCase() + last.slice(1);
};

/** What the one of a list is called that a value is of. */
function whose(whole: string, names: Names, look: Look): string | undefined {
  const parts = whole.split(".");
  const called = parts.length > 2 ? names.get([...parts.slice(0, -1), "name"].join("."), look) : undefined;
  return typeof called === "string" ? called : undefined;
}

/** Every number an element shows, by the name the card changes it under. */
function* numbers(node: unknown, names: Names, look: Look, fields: Fields): Generator<Shown> {
  if (Array.isArray(node)) for (const one of node) yield* numbers(one, names, look, fields);
  if (!node || typeof node !== "object" || Array.isArray(node)) return;
  const element = node as Record<string, unknown>;
  const list = LISTS.map((kind) => element[kind]).find((one) => typeof one === "string");
  const within = list ? (names.frame(names.whole(list)(look)).fields as Fields) : fields;
  const named = element.label === undefined ? NAMED.map((kind) => element[kind]) : [];
  const title = typeof element.label === "string" && !element.label.includes("{") ? element.label : undefined;
  for (const [key, value] of Object.entries(element)) {
    if (SILENT.has(key)) continue;
    if (typeof value !== "string") yield* numbers(value, names, look, within);
    else
      for (const raw of [value, ...namesIn(value)]) {
        const [name] = raw.split("@");
        const field = name.startsWith("item.") ? name.slice(5) : undefined;
        const whole = field === undefined && /^[^\s]+$/.test(name) ? names.whole(name)(look) : "";
        const info = field === undefined ? names.about(whole) : own(within, field);
        // A name of one word is of the widget itself, such as n.
        if (!name.includes(".") || !isNumber(info)) continue;
        // One that is a value of the user's choice goes by that value's own name.
        const isChosen = /^\{[^{}]+\}$/.test(name);
        // A title can be empty, for a gauge that has its name beside it.
        const called = info.label || title || wordOf(name);
        const of = whose(whole, names, look);
        yield { name: isChosen ? whole : name, title: called, of, info, isNamed: named.includes(raw) };
      }
  }
}

/** The values the user chose in the settings, also inside of a list. */
function chosenIn(settings: readonly Setting[], chosen: Chosen | undefined): string[] {
  return settings.flatMap((setting): string[] => {
    const value = nowOf(setting, chosen);
    if (setting.type === "value") return value ? [String(value)] : [];
    if (setting.type === "values") return Array.isArray(value) ? value.map(String) : [];
    if (setting.type !== "list" || !Array.isArray(value)) return [];
    return value.flatMap((item) => chosenIn(setting.fields, item as Chosen));
  });
}

/** `box` is how large the card is: that decides which arrangement it has. What was changed and isn't shown now comes last. */
export function shownOn(
  card: Card,
  widget: Widget | undefined,
  box: { width: number; height: number },
  names: Names,
  look: Look,
): Shown[] {
  const view = widget && (arrange(widget, card, box, names, look)?.spec as Element | undefined);
  const theirs = chosenIn(widget?.settings ?? [], card.settings as Chosen | undefined).flatMap((name) => {
    const info = names.about(name);
    return isNumber(info) ? [{ name, title: info.label ?? name, info, isNamed: true }] : [];
  });
  const read = [...theirs, ...numbers(view, names, look, undefined)];
  const others = Object.keys(card.values ?? {}).map((name) => {
    const info = names.about(name) ?? {};
    return { name, title: info.label ?? name, info, isNamed: false };
  });
  const all = new Map<string, Shown>();
  for (const one of [...read, ...others]) {
    const had = all.get(one.name);
    all.set(one.name, had ? { ...had, isNamed: had.isNamed || one.isNamed } : one);
  }
  return [...all.values()];
}
