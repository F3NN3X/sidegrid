// A value that is put into a part: where it goes, and what that is then. Pure.
import type { Info } from "../../../engine/values/reading.ts";
import type { Widget } from "../../../formats/types.ts";
import type { Found, Only } from "../value/found.ts";
import { fieldsOf } from "./fields.ts";
import { MOST } from "./limits.ts";
import { kindOf, type Spec } from "./parts.ts";

type Dropped = Pick<Found, "type">;
const NUMBERS = ["rings", "trend", "range"];
/** What of a text a value can stand in. */
const TEXTS: Readonly<Record<string, string>> = { text: "text", heading: "note", button: "button" };
const IN_TEXT = ["number", "text", "word", "bool", "time"] as const;
/** What is said of the value itself: its scale, from where it is worth a colour, and its unit. Another value has others. */
const OF_VALUE = ["min", "max", "levels", "unit"];
/** Ways to write any number. The others are for a time, or for what lasts so long. */
const OF_NUMBERS = ["int", "1", "2", "3", "compact", "signed"];

/** What is known of a value by its name. */
export type InfoOf = (name: string) => Pick<Info, "type" | "unit">;
const NOTHING_KNOWN: InfoOf = () => ({});

/** `this` and the rest of it, for a value of the plugin that the widget is for: then it is that of every connection. */
export function writtenAs(id: string, source: string, connection: string | undefined): string {
  const own = connection && source.startsWith("pkg.") ? `${source}.${connection}.` : undefined;
  return own && id.startsWith(own) ? `this.${id.slice(own.length)}` : id;
}

/**
 * Another value in this field. What was said of the one before goes with it: its scale, its levels, its unit and a name that was given to
 * it. How the part looks stays, and so does how its number is written, as long as the new one can be written so. The same one changes
 * nothing.
 */
export function withValue(spec: Spec, key: string, name: string, infoOf = NOTHING_KNOWN): Spec {
  const before = spec[key];
  if (before === name) return spec;
  const isMain = key === kindOf(spec);
  const isNamed = typeof spec.label === "string" && spec.label !== "" && !spec.label.includes("{");
  const [old, now] = [typeof before === "string" ? infoOf(before) : {}, infoOf(name)];
  const isOneType = (old.type ?? "number") === (now.type ?? "number");
  const isWritten = isOneType && (OF_NUMBERS.includes(String(spec.format)) || old.unit === now.unit);
  const gone = isMain ? [...OF_VALUE, ...(isNamed ? ["label"] : []), ...(isWritten ? [] : ["format"])] : [];
  const rest = Object.entries(spec).filter(([one]) => !gone.includes(one));
  return { ...Object.fromEntries(rest), [key]: name } as Spec;
}

/** The types of value a part can show. Undefined: it shows none. */
export function typesFor(spec: Spec): Only {
  const kind = kindOf(spec) ?? "";
  if (Object.hasOwn(TEXTS, kind)) return [...IN_TEXT];
  if (NUMBERS.includes(kind)) return ["number"];
  const main = fieldsOf(kind, spec)
    .flatMap(({ fields }) => fields)
    .find(({ key }) => key === kind);
  // What stands in one that goes through a list is about that list.
  if (main?.control.is !== "value" || kind === "table" || kind === "repeat") return undefined;
  return main.control.only;
}

/** The part with the value in it. `why`: it can't have it. */
export function putInto(spec: Spec, { type }: Dropped, name: string, infoOf?: InfoOf): Spec | { why: string } {
  const kind = kindOf(spec) ?? "";
  const types = typesFor(spec);
  if (!types) return { why: "Choose a part that shows a value" };
  if (!(types as readonly string[]).includes(type)) return { why: "Incompatible value type. Choose another part." };
  const text = TEXTS[kind];
  if (text) {
    const now = typeof spec[text] === "string" ? (spec[text] as string) : "";
    const isOne = /^\{[^{}]*\}$/.test(now) || now === "";
    return { ...spec, [text]: isOne ? `{${name}}` : `${now} {${name}}` };
  }
  if (!NUMBERS.includes(kind)) return withValue(spec, kind, name, infoOf);
  const now = spec[kind];
  if (typeof now === "string") return withValue(spec, kind, name, infoOf);
  if (!Array.isArray(now) || kind === "range") return { why: "Choose which of its values it is, in its details" };
  if (now.includes(name)) return { why: "It shows this value already" };
  if (now.length >= (kind === "rings" ? MOST.rings : MOST.lines))
    return { why: "Value limit reached. Remove a value first." };
  return { ...spec, [kind]: [...now, name] };
}

/** Whose values a widget calls its own: of a package's it is that package. */
export const sourceFor = (name: string, { source }: Widget) => source ?? `pkg.${name.split("/")[0]}`;
