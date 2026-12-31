// The parts of a widget: what is in what, where each stands in the file, and a change to one of them that leaves the others as they are.
import { marks } from "../../../engine/elements/common.ts";
import { own } from "../../../engine/own.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Element, Widget } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { inWords } from "../../form/words.ts";

/** An element as its file has it, with whatever is in it. */
export type Spec = Element & Record<string, unknown>;

/** What each kind of part is called. */
export const KINDS: Readonly<Record<string, string>> = {
  col: "Column",
  row: "Row",
  heading: "Title line",
  text: "Text",
  number: "Value",
  stat: "Value with its name",
  symbol: "Icon",
  lamp: "Light",
  gauge: "Gauge",
  rings: "Rings",
  bar: "Bar",
  range: "Range",
  meter: "Loudness",
  spectrum: "Audio spectrum",
  trend: "Graph",
  chart: "List chart",
  heat: "Colour grid",
  blocks: "History blocks",
  share: "Shares",
  swatch: "Colour dot",
  repeat: "Repeat for each item",
  table: "Table",
  timeline: "Timeline",
  clock: "Clock face",
  compass: "Compass",
  sunpath: "Path of the sun",
  image: "Picture",
  video: "Video",
  art: "Weather picture",
  web: "Web page",
  button: "Button",
  fader: "Slider",
  toggle: "Switch",
  divider: "Divider",
  draw: "Drawing",
  piece: "Shared part",
};

/** The first word that is one, as the engine has it. Undefined: a newer version knows what it is. */
export const kindOf = (spec: object): string | undefined => Object.keys(spec).find((key) => Object.hasOwn(KINDS, key));
export const nameOf = (spec: object): string => KINDS[kindOf(spec) ?? ""] ?? "Unsupported part";

const isSpec = (value: unknown): value is Spec => typeof value === "object" && value !== null && !Array.isArray(value);

/** What stands in it, each with the way there from it. */
function insideOf(spec: Spec): [at: string, spec: Spec][] {
  const kind = kindOf(spec);
  const all: [string, unknown][] = [];
  const list = kind === "col" || kind === "row" ? spec[kind] : undefined;
  if (Array.isArray(list)) all.push(...list.map((one, i): [string, unknown] => [`${kind}/${i}`, one]));
  if (kind === "table" && Array.isArray(spec.columns))
    all.push(
      ...spec.columns.map((column, i): [string, unknown] => [`columns/${i}/cell`, isSpec(column) && column.cell]),
    );
  all.push(["as", spec.as], ["middle", spec.middle]);
  return all.filter((one): one is [string, Spec] => isSpec(one[1]));
}

export interface Part {
  /** Where it stands in the file: `view/col/0`. */
  at: string;
  spec: Spec;
  /** In so many others. */
  depth: number;
  /** Which arrangement of the widget it is all of. Only the outermost ones have it. */
  of?: string;
}

/** The arrangements a widget has, and what it says of one of a list. */
function rootsOf({ view, layouts, details }: Widget): Part[] {
  const all: [string, unknown, string][] = [
    ["view", view, "Default layout"],
    ...Object.entries(layouts ?? {}).map(([id, spec]): [string, unknown, string] => [
      `layouts/${id}`,
      spec,
      `Layout “${inWords(id)}”`,
    ]),
    ["details/view", details?.view, "What opens about one"],
  ];
  return all.flatMap(([at, spec, of]) => (isSpec(spec) ? [{ at, spec, depth: 0, of }] : []));
}

const known = new WeakMap<Widget, readonly Part[]>();
/** Every part there is, in the order of the file. */
export function partsOf(widget: Widget): readonly Part[] {
  const had = known.get(widget);
  if (had) return had;
  const all: Part[] = [];
  const add = (part: Part) => {
    all.push(part);
    for (const [at, spec] of insideOf(part.spec)) add({ at: `${part.at}/${at}`, spec, depth: part.depth + 1 });
  };
  rootsOf(widget).forEach(add);
  known.set(widget, all);
  return all;
}

export const partAt = (widget: Widget, at: string | undefined): Part | undefined =>
  at === undefined ? undefined : partsOf(widget).find((part) => part.at === at);

const isIn = (at: string, outer: string) => at === outer || at.startsWith(`${outer}/`);
/** What a part lies in, the outermost first, and it itself. */
export const lineOf = (widget: Widget, at: string): readonly Part[] =>
  partsOf(widget).filter((part) => isIn(at, part.at));

/**
 * What a press chooses. `found` is the smallest part under it, and `last` the one that was there at the press before: the same place once
 * more goes on to what the chosen one lies in, and from the outermost back to the start.
 */
export function pressed(widget: Widget, found: string, last: string | undefined, chosen: string | undefined): string {
  if (found !== last || chosen === undefined || !isIn(found, chosen)) return found;
  return lineOf(widget, chosen).at(-2)?.at ?? found;
}

/** What draws a part for each item of a list. */
export const LISTS = ["repeat", "table", "timeline"];
/** Where a part has others in it. */
export const HOLDS = ["col", "row", "as", "middle", "columns", "cell"];

/** The list whose items a part is about, by its name. Undefined: it is in none. */
export function listOf(widget: Widget, at: string): string | undefined {
  const outer = lineOf(widget, at).slice(0, -1);
  const within = outer.findLast(({ spec }) => LISTS.some((kind) => kind in spec));
  const list = within?.spec[kindOf(within.spec) ?? ""];
  if (typeof list === "string") return list;
  return at.startsWith("details/") ? widget.details?.from : undefined;
}

const NO_FIELDS = {};
/** Of one in a list, `item.from` is the connection it is from and `item.key` what it is known by, whatever its list calls so. */
const TAKEN = ["from", "key"];
/** What each one of a list has that a part can say something by. */
export const fieldsIn = (all: Readonly<Record<string, Info>> = NO_FIELDS): Readonly<Record<string, Info>> =>
  TAKEN.some((id) => own(all, id))
    ? Object.fromEntries(Object.entries(all).filter(([id]) => !TAKEN.includes(id)))
    : all;

function replaced(here: unknown, [step, ...rest]: string[], to: (spec: Spec) => Spec | undefined): unknown {
  if (step === undefined) return isSpec(here) ? to(here) : undefined;
  if (typeof here !== "object" || here === null) return undefined;
  const next = replaced((here as Record<string, unknown>)[step], rest, to);
  if (next === undefined) return undefined;
  return Array.isArray(here) ? here.with(Number(step), next) : { ...here, [step]: next };
}

/** Changes the part that stands there, as long as it is still one of its kind. */
export const onPart =
  (at: string, kind: string | undefined, to: (spec: Spec) => Spec | undefined): Change<Widget> =>
  (widget) =>
    replaced(widget, at.split("/"), (spec) => (kindOf(spec) === kind ? to(spec) : undefined)) as Widget | undefined;

/** A part as its file has it, without those that stand in it: each of them is a part of its own. */
export function ownText(value: unknown): string {
  const inside = isSpec(value) ? new Set(insideOf(value).map(([, spec]) => spec)) : new Set();
  return JSON.stringify(value, (_, one) => (inside.has(one) ? undefined : one)) ?? "";
}

/** The settings of the widget that a text or a part says something by, each once. */
export function settingsIn(value: unknown): string[] {
  return [...new Set([...ownText(value).matchAll(/\bset\.([a-z0-9][a-z0-9-]*)/g)].map(([, id]) => id as string))];
}

/** Those that the engine draws say where they stand. What comes from a script stands nowhere, and says only what it is. */
const places = new WeakMap<object, string>();
/** `drawn`: the widget with its shared parts filled in. All that comes from one of those stands where that one does. */
export function register(widget: Widget, drawn = widget) {
  const shared = drawn === widget ? [] : partsOf(widget).filter(({ spec }) => "piece" in spec);
  for (const { at, spec } of partsOf(drawn)) places.set(spec, shared.find((one) => isIn(at, one.at))?.at ?? at);
}
export const FROM_SCRIPT = "script ";
marks.of = (spec) => places.get(spec) ?? `${FROM_SCRIPT}${kindOf(spec)}`;
