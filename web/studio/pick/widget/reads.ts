// Which values a widget reads, from its own file as it comes. Pure.
import type { Widget, WireValue } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { connectionFor, sourceOf } from "./thing.ts";

/** What is written in these is for people, or names something else, such as an icon: only what is in its braces is a value. */
const TEXTS = new Set(
  "about align apps drawing font format has heading hint icon id idle is kind label layout not note page screen severity source style text title type unit".split(
    " ",
  ),
);
/** A choice is no value, whatever it is called. */
const CHOICES = "options";
/** The settings whose default is a value, or has some. */
const OF_VALUES = ["value", "values", "list", "picture"];
/** What is in this has the names of values as its keys. */
const BY_NAME = "values";

const NAME = /[a-z][\w-]*(?:\.[\w-]+)*/g;
const BRACES = /\{((?:[^{}]|\{[^{}]*\})*)\}/g;

function* namesAt(at: string, node: unknown): Generator<string> {
  if (typeof node === "string") {
    const isName = !TEXTS.has(at) && !node.includes(" ") && !node.startsWith("{");
    const texts = isName ? [node] : [...node.matchAll(BRACES)].map(([, inside]) => inside ?? "");
    for (const text of texts) for (const [name] of text.matchAll(NAME)) yield name;
  } else if (Array.isArray(node)) for (const one of node) yield* namesAt(at, one);
  else if (node && typeof node === "object") {
    const { type } = node as { type?: unknown };
    const isSetting = at === "settings" && typeof type === "string";
    for (const [key, one] of Object.entries(node)) {
      if (key === CHOICES || (isSetting && key === "default" && !OF_VALUES.includes(type))) continue;
      if (at === BY_NAME) yield key;
      yield* namesAt(key, one);
    }
  }
}

/** Each once, in the order of the file: first what it can't do without, and then what it shows. */
export function readsOf(around: Pick<Around, "widgets" | "connections" | "known">, name: string): WireValue[] {
  const doc: Widget | undefined = around.widgets.get(name)?.doc;
  if (!doc) return [];
  const known = new Map(around.known.map((value) => [value.id, value]));
  const own = sourceOf(around, name);
  const connection = connectionFor(around, name);
  const whole = (said: string) =>
    said.startsWith("this.") ? [own, ...(connection ? [connection] : []), said.slice(5)].join(".") : said;
  const found = new Set<WireValue>();
  const { needs, view, layouts, reads, settings } = doc;
  for (const said of namesAt("", { needs, view, layouts, reads, settings })) {
    // Of a field, or of one in a list, it is the list that is read.
    for (let id = whole(said); id; id = id.slice(0, Math.max(id.lastIndexOf("."), 0))) {
      const value = known.get(id);
      if (value) found.add(value);
      if (value) break;
    }
  }
  return [...found];
}
