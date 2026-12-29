// The widgets there are, by kind. What a widget reads says its kind: its file doesn't. Pure.
import { asItComes } from "../../../engine/values/names.ts";
import type { Setting, Widget, WireValue } from "../../../formats/types.ts";
import type { Around, Part } from "../../draw/around.ts";
import { OWN as OWN_NAMES } from "../sensors/own.ts";
import { wordsIn } from "../value/found.ts";

export interface Shown {
  /** Such as `sidegrid/cpu`. */
  name: string;
  title: string;
  about?: string;
  icon?: string;
  kind: string;
  /** The source that most of it is from, by its id. Of a plugin's widget it is its package: `pkg.f3nn3x.proxmox`. */
  from?: string;
  /** What a search looks through beside the title. */
  text: string;
}

export const OWN = "Your own";
const [ANY, REST] = ["Any value", "Buttons, pictures and pages"];
/** What is read, by the ids of the sources. A package is a kind of its own, after these. */
const KINDS: readonly [string, readonly string[]][] = [
  ["This PC", ["pc", "energy", "batteries", "heart", "sensors", "openrgb", ...Object.values(OWN_NAMES)]],
  ["Music and sound", ["media", "audio", "wavelink", "spotify", "discord"]],
  ["Games", ["game", "games", "steam"]],
  ["Time and weather", ["clock", "calendar", "timer", "weather"]],
  ["Streaming", ["onair", "obs", "meld", "twitch", "youtube", "streamerbot", "chat", "deck"]],
  ["Agents, alerts and services", ["agents", "alerts", "internet", "news", "ping", "services"]],
];

/** What the setting is for that comes first: a value of any kind, or something to do. A list is for the first of these in its rows. */
const firstOf = (setting: Setting | undefined): "value" | "action" | undefined => {
  const types = setting?.type === "list" ? setting.fields.map(({ type }) => type) : [setting?.type];
  const found = types.find((type) => type === "value" || type === "values" || type === "action");
  return found === "values" ? "value" : found;
};

/** Every name in a part of a widget's file, as often as it is there. */
function* namesIn(node: unknown, widget: Widget): Generator<string> {
  if (typeof node === "string")
    for (const [name] of asItComes(node, widget).matchAll(/[a-z][\w-]*(?:\.[\w-]+)*/g)) yield name;
  else if (node && typeof node === "object") for (const one of Object.values(node)) yield* namesIn(one, widget);
}

/** What is known of values by their names, as a widget says them. */
class Index {
  readonly #byName = new Map<string, { label: string; source: string }>();

  constructor({ known }: Pick<Around, "known">) {
    for (const value of known) this.#add(value);
  }

  #add({ id, label, source }: WireValue) {
    const [first, ...rest] = id.split(".");
    // Those of one of the user's connections stand for all of them.
    const [name, of] =
      first === "pkg" && rest.length > 3
        ? [`pkg.${rest[0]}.${rest[1]}.${rest.slice(3).join(".")}`, `pkg.${rest[0]}.${rest[1]}`]
        : [id, source];
    this.#byName.set(name, { label, source: of });
  }

  /** `own`: what stands for `this`. */
  find = (name: string, own: string) => this.#byName.get(name.startsWith("this.") ? `${own}.${name.slice(5)}` : name);
}

/** The one that is there most often. */
function most(all: Iterable<string>): string | undefined {
  const counts = new Map<string, number>();
  for (const one of all) counts.set(one, (counts.get(one) ?? 0) + 1);
  return [...counts].sort(([, a], [, b]) => b - a)[0]?.[0];
}

interface Titles {
  packages: Around["packages"];
  /** Of the sources, by id. */
  titles: ReadonlyMap<string, string>;
}

type Usable = Part<Widget> & { doc: Widget };

/** Whether enough of its file is as it should be to list it. What else is wrong with it is only on its own card. */
const isWhole = (part: Part<Widget>): part is Usable => {
  const { title, settings = [], presets = [] } = part.doc ?? {};
  return typeof title === "string" && Array.isArray(settings) && settings.every(Boolean) && Array.isArray(presets);
};

function describe({ name, doc }: Usable, index: Index, { packages, titles }: Titles): Shown {
  const { title, about, icon, settings = [], needs, view, layouts, reads, source } = doc;
  const [from = ""] = name.split("/");
  const own = source ?? `pkg.${from}`;
  const read = (part: unknown) => [...namesIn(part, doc)].flatMap((one) => index.find(one, own) ?? []);
  const [needed, shown] = [read(needs), read([view, layouts, reads])];
  // What it can't do without says more of it than what else is on it.
  const main = most(needed.map((one) => one.source)) ?? most(shown.map((one) => one.source));
  const its = from.includes(".") ? own : (source ?? main);
  const kindOf = () => {
    if (from === "mine") return OWN;
    if (firstOf(settings[0]) === "value") return ANY;
    if (from.includes(".")) return packages[from] ?? from;
    if (firstOf(settings[0]) === "action") return REST;
    return KINDS.find(([, all]) => its !== undefined && all.includes(its))?.[0] ?? REST;
  };
  const kind = kindOf();
  const reading = new Set([...needed, ...shown].flatMap(({ label, source }) => [label, titles.get(source) ?? ""]));
  const text = [about, name, kind, packages[from], ...reading].filter(Boolean).join(" ").toLowerCase();
  return { name, title, about, icon, kind, from: kind === ANY || kind === REST ? undefined : its, text };
}

const sorted = new WeakMap<Around, readonly Shown[]>();
/** Those that can be used, by kind and by title. One whose file can't be used now isn't among them. */
export function widgetsOf(around: Around): readonly Shown[] {
  const all = sorted.get(around) ?? sort(around);
  sorted.set(around, all);
  return all;
}

function sort(around: Around): Shown[] {
  const index = new Index(around);
  const usable = [...around.widgets.values()].filter(isWhole);
  const titles = new Map(around.sources.map(({ id, title }) => [id, title]));
  const all = usable.map((part) => describe(part, index, { packages: around.packages, titles }));
  const order = [OWN, ANY, ...KINDS.map(([kind]) => kind), REST];
  // Those of packages stand before what is left.
  const placeOf = ({ kind }: Shown) => (order.includes(kind) ? order.indexOf(kind) : order.length - 1.5);
  return all.sort(
    (a, b) =>
      placeOf(a) - placeOf(b) ||
      a.kind.localeCompare(b.kind) ||
      a.title.localeCompare(b.title) ||
      a.name.localeCompare(b.name),
  );
}

/** Those that can't be used now, by name. */
export const brokenOf = ({ widgets }: Pick<Around, "widgets">): string[] =>
  [...widgets.values()].flatMap((part) => (isWhole(part) ? [] : [part.name]));

export type Origin = "sidegrid" | "package" | "mine";
/** Who made it. */
export function originOf(name: string): Origin {
  const [from] = name.split("/");
  return from === "sidegrid" || from === "mine" ? from : "package";
}

/** Those with all of these words, first the ones that have them in their title. */
export function search(all: readonly Shown[], asked: string): readonly Shown[] {
  const words = wordsIn(asked);
  if (words.length === 0) return all;
  const isTitled = ({ title }: Shown) => words.every((word) => title.toLowerCase().includes(word));
  const fits = ({ title, text }: Shown) =>
    words.every((word) => text.includes(word) || title.toLowerCase().includes(word));
  return [...all.filter(isTitled), ...all.filter((one) => !isTitled(one) && fits(one))];
}
