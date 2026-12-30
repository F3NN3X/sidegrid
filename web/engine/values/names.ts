// The names in a widget's file: which value each stands for, on one card. They are taken apart once, when the card is built.
import type { Card, Pinned, SettingOption, StateWord, Swipe, Widget } from "../../formats/types";
import { own } from "../own";
import type { Known } from "./known";
import { isMicrophone } from "./microphone";
import { isBound, isPersonal, reaches } from "./personal";
import type { Look } from "./readers";
import type { Info } from "./reading";
import { type Shown as Connected, FIELDS, joinedRows, together } from "./several";
import { isWhich, type Stats, type Which } from "./stats";
import { namedOf } from "./sums";

/** A name, or a text with names in braces, some of them inside another: this.games.{set.league}. */
export type Piece = string | { name: string };

const BRACE = "\u0001";
/** A text for a place that takes a template, which stays as it was typed also when it has braces in it. */
export const plain = (text: string) => text.replaceAll("{", BRACE);

/** The texts and the names in braces of a template, in order. */
export function pieces(template: string): Piece[] {
  return split(template).map((piece) => (typeof piece === "string" ? piece.replaceAll(BRACE, "{") : piece));
}

function split(text: string): Piece[] {
  const found: Piece[] = [];
  let [depth, from] = [0, 0];
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "{") {
      if (depth++ > 0) continue;
      if (i > from) found.push(text.slice(from, i));
      from = i + 1;
    } else if (text[i] === "}" && depth > 0 && --depth === 0) {
      found.push({ name: text.slice(from, i) });
      from = i + 1;
    }
  }
  if (from < text.length) found.push(text.slice(from));
  return found;
}

/** A word as it stands in a name: a row's key, or a setting that is filled in. */
export const safe = (value: unknown) =>
  String(value ?? "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

/** A name or a text with each setting in it as that is unless somebody chooses another: onair.{set.program}.state. */
export const asItComes = (text: string, { settings = [] }: Pick<Widget, "settings">) =>
  text.replace(/\{set\.([\w-]+)\}/g, (whole, id) => {
    const setting = settings.find((one) => one.id === id);
    return setting && "default" in setting && typeof setting.default === "string" ? safe(setting.default) : whole;
  });

/** What people call those fields of a list that have no label and a short name. */
const SHORT: Record<string, string> = { temp: "temperature", ip4: "address" };
/** A name in the files as words. */
const spoken = (name: string) => name.replace(/[-.]/g, " ");

/** What people call a value of one in a list: Disk C, temperature. */
export const calledIn = (row: string, field: string, label = own(SHORT, field) ?? spoken(field)) =>
  label ? `${row}, ${label}` : row;

/** So many names are remembered on a card. A widget's script can make up others without end. */
const MOST = 1000;
/** Remembers one more. */
function keep<T>(all: Map<string, T>, name: string, one: T): T {
  if (all.size >= MOST) all.clear();
  all.set(name, one);
  return one;
}
const told = new Set<string>();
/** Says it once in the console, as what is missing in a theme is said. */
function tell(line: string) {
  if (!told.has(line) && told.size < 100) console.info(line);
  told.add(line);
}

/** What a card is made from. */
export type Placed = Pick<
  Card,
  | "id"
  | "connection"
  | "connections"
  | "settings"
  | "values"
  | "hide"
  | "layout"
  | "title"
  | "icon"
  | "scale"
  | "overflow"
  | "backdrop"
  | "opens"
  | "tap"
  | "hold"
> &
  Pick<Pinned, "widget"> & { swipe?: Swipe | boolean };

/** A field of a row, or a row of a list by its key. */
export function within(value: unknown, path: string[], key: string): unknown {
  let at = value;
  for (const part of path) {
    // One whose name nobody knows is no row, and not the first that has no name either.
    if (Array.isArray(at))
      at = part ? at.find((row) => safe(own(row as Record<string, unknown> | null, key)) === part) : undefined;
    else if (at && typeof at === "object") at = own(at as Record<string, unknown>, part);
    else return undefined;
  }
  return at;
}

/** What a whole name is of. */
interface Found {
  /** What the connection is asked for: the value, or the list it is a field of. Undefined: nothing the server would give. */
  live?: string;
  /** The place in that list, and the field that names its rows. `isNamed`: they have a name for people too. */
  within?: { path: string[]; key: string; isNamed: boolean };
  /** It is the lowest, the mean or the highest of what was read. */
  which?: Which;
  info?: Info;
  /** The same of each connection, for a card that shows several. */
  many?: { from: Connected; found: Found }[];
}

/** The list a name is in: what each of its rows has, and what the server is asked for to have them. */
export interface Frame {
  live?: string;
  fields?: Readonly<Record<string, Info>>;
  /** With several connections: what the rows of each come from. */
  lives?: Readonly<Record<string, string | undefined>>;
  /** Its rows are the connections themselves. */
  isOfConnections?: boolean;
  /** It is a whole value, and no list inside another one: its rows can have a history. */
  isWhole?: boolean;
}

/** One item of a list, as what is drawn for it finds it. */
export interface Row {
  frame: Frame;
  /** What a reader of it waits for. */
  own: string;
  /** What names it, for item.key. */
  key: string;
  /** `past` names it in its history. Undefined: it has none. */
  now(): { item: unknown; n: number; past?: string };
}

/** `stays`: a chosen row that is gone isn't Auto. */
interface Auto {
  from: string;
  auto: string;
  stays?: boolean;
}

/** What is the same for a card and all the rows on it. */
interface All {
  known: Known;
  /** What was looked up so far, which holds as long as what is known of it is the same. */
  found: Map<string, Found>;
  reals: Map<string, string>;
  set: Map<string, unknown>;
  /** Of the choices whose Auto is a row of a list: that list, and the value that names the row. */
  autos: Map<string, Auto>;
  /** Of the list settings whose rows are found by a field: that field. */
  keys: Map<string, string>;
  /** Of the choices with their options written out: those. */
  options: Map<string, readonly SettingOption[]>;
  /** Of the list settings with a number in the unit of a value: the field of that value, by the number's. */
  typed: Map<string, Record<string, string>>;
  /** The settings that are a moment: a text here, as it is written, in the time of whoever reads it. */
  times: Set<string>;
  my: Map<string, unknown>;
  stats?: Stats;
  /** What stands in front of a value of its own plugin or source. */
  source: string;
  card: string;
  /** Whether what is written like this may be of the user's calls. */
  isPersonalFor: (raw: string) => boolean;
  /** It is on the screen of a package. */
  isForeign: boolean;
  /** The connections it shows, when it can show several. */
  several?: Connected[];
  /** The rows of several lists in one, as long as each of them is the same. */
  joined: Map<string, { of: unknown[]; rows: unknown }>;
}

/**
 * The rows of a list with what the Studio left out of them, as `complete` in widget/uses.rs does: a text that is empty isn't saved. A number
 * that follows a value stays open.
 */
function whole(setting: NonNullable<Widget["settings"]>[number], value: unknown): unknown {
  if (setting.type !== "list" || !Array.isArray(value)) return value;
  const left = setting.fields.flatMap((one): [string, unknown][] => {
    if (one.type === "text") return [[one.id, ""]];
    if ((one.type === "number" && one.of) || !("default" in one) || one.default === undefined) return [];
    return [[one.id, one.default]];
  });
  const isRow = (row: unknown) => typeof row === "object" && row !== null && !Array.isArray(row);
  return value.map((row) =>
    isRow(row) && left.some(([id]) => !Object.hasOwn(row, id)) ? { ...Object.fromEntries(left), ...row } : row,
  );
}

/** What each name on one card stands for: a live value, a setting, what the widget remembers, or a part of the item it is drawn for. */
export class Names {
  readonly #all: All;
  readonly #row?: Row;
  /** The names of the item that this one's list is in. */
  readonly #up?: Names;
  readonly #wholes = new Map<string, (look: Look) => string>();

  private constructor(all: All, row?: Row, up?: Names) {
    this.#all = all;
    this.#row = row;
    this.#up = up;
  }

  static of(
    card: Placed,
    widget: Widget,
    known: Known,
    my: Map<string, unknown>,
    { stats, several, sent }: { stats?: Stats; several?: Connected[]; sent?: { isForeign?: boolean } } = {},
  ): Names {
    const [set, autos, keys]: [All["set"], All["autos"], All["keys"]] = [new Map(), new Map(), new Map()];
    const given = card.settings as Record<string, unknown> | undefined;
    const [options, times]: [All["options"], All["times"]] = [new Map(), new Set()];
    const typed: All["typed"] = new Map();
    for (const setting of widget.settings ?? []) {
      if (setting.type === "choice" && setting.options) options.set(setting.id, setting.options);
      const value = whole(setting, own(given, setting.id) ?? ("default" in setting ? setting.default : undefined));
      if (setting.type === "time") times.add(setting.id);
      set.set(setting.id, value);
      if (setting.type === "list" && setting.key) {
        keys.set(setting.id, setting.key);
        const measured = setting.fields.flatMap((one) =>
          one.type === "number" && one.of ? [[one.id, one.of] as const] : [],
        );
        if (measured.length > 0) typed.set(setting.id, Object.fromEntries(measured));
      }
      if (setting.type === "choice" && setting.from && typeof setting.auto === "string")
        autos.set(setting.id, { from: setting.from, auto: setting.auto, stays: setting.stays });
    }
    const from = widget.source ?? `pkg.${card.widget?.split("/")[0]}`;
    const source = card.connection ? `${from}.${card.connection}` : from;
    const all = { known, set, autos, keys, typed, options, times, my, stats, several, source, card: card.id };
    const isPersonalFor = reaches(card.widget, widget, sent?.isForeign === true);
    return new Names({
      ...all,
      isPersonalFor,
      isForeign: sent?.isForeign === true,
      found: new Map(),
      reals: new Map(),
      joined: new Map(),
    });
  }

  /** The same for what the screen says of the card, and not its widget. */
  ofScreen = (): Names =>
    this.#all.isForeign ? new Names({ ...this.#all, isPersonalFor: () => false }, this.#row, this.#up) : this;

  /** The same for one item of a list. */
  in = (row: Row): Names => new Names(this.#all, row, this);

  /** What the rows of a list have. */
  frame(name: string): Frame {
    const { live, info, many } = this.#of(name);
    const lives = many && Object.fromEntries(many.map(({ from, found }) => [from.id, found.live]));
    const isWhole = many ? many.every(({ found }) => !found.within) : live === name;
    return { live, fields: info?.fields as Frame["fields"], lives, isOfConnections: name === SEVERAL, isWhole };
  }

  /** The field that names the rows of a list. */
  keyOf = (name: string): string => {
    const { info, many } = this.#of(name);
    return many ? "key" : (info?.key ?? "id");
  };

  /** Goes on with what is known now. False when that is something else for a name this card has read: then it is another card. */
  takes(known: Known): boolean {
    const { found, reals } = this.#all;
    if (known === this.#all.known) return true;
    this.#all.known = known;
    for (const [name, had] of found) {
      const now = this.#find(name);
      const isSame = (a: Found, b: Found) => a.live === b.live && a.info === b.info && a.within?.key === b.within?.key;
      if (had.many ? !had.many.every((one, i) => now.many && isSame(one.found, now.many[i].found)) : !isSame(now, had))
        return false;
    }
    return [...reals].every(([raw, name]) => this.#realOf(raw) === name);
  }

  /** Whether the card shows this value, or a part of it. */
  reads = (live: string): boolean =>
    [...this.#all.found.values()].some(
      (one) => one.live === live || one.many?.some(({ found }) => found.live === live),
    );
  /** What each setting is, by its id. */
  settings = (): Record<string, unknown> =>
    Object.fromEntries([...this.#all.set.keys()].map((id) => [id, this.#set(id)]));

  /** A moment is read anew each time: it is another one when the time zone changes. */
  #set(id: string): unknown {
    const value = this.#all.set.get(id);
    return this.#all.times.has(id) && typeof value === "string" ? Date.parse(value) || undefined : value;
  }

  /** What a setting can be, with what people read for each. Undefined: it is no setting with options written out. */
  options = (raw: string): readonly SettingOption[] | undefined =>
    raw.startsWith("set.") ? this.#all.options.get(raw.slice(4)) : undefined;

  /** What people read for the option that is chosen. */
  option = (raw: string, chosen: unknown): string | undefined =>
    this.options(raw)?.find(({ value }) => value === chosen)?.title;

  /** The key a reader of `my` waits for. */
  mine = (id: string) => `my ${this.#all.card} ${id}`;

  /** Gives, each time it is asked, the whole name that `raw` stands for: {my.of} is another one after a touch. */
  whole(raw: string): (look: Look) => string {
    const known = this.#wholes.get(raw);
    if (known) return known;
    return keep(this.#wholes, raw, this.#apart(raw));
  }

  #apart(raw: string): (look: Look) => string {
    const parts = pieces(raw);
    if (parts.every((part) => typeof part === "string")) {
      const name = this.#real(raw);
      return () => this.#allowed(name, raw);
    }
    // {item} stands for a whole name, also when its lowest or highest is asked for: {item}@max.
    const [, after] = parts;
    const isAll = parts.length === 1 || (parts.length === 2 && typeof after === "string" && after.startsWith("@"));
    const one = (part: Piece, look: Look) => {
      if (typeof part === "string") return part;
      const value = this.get(this.whole(part.name)(look), look);
      return isAll ? String(value ?? "") : safe(value);
    };
    return (look) => {
      const name = this.#real(parts.map((part) => one(part, look)).join(""));
      return this.#allowed(name, raw);
    };
  }

  /** The name, or nothing when it isn't for this card. */
  #allowed(name: string, raw: string): string {
    if (isMicrophone(name) && !isMicrophone(raw)) return "";
    if (isBound(name) && !raw.startsWith("this.")) return "";
    return isPersonal(name) && !this.#all.isPersonalFor(raw) ? "" : name;
  }

  #real(name: string): string {
    if (!name.startsWith("this.")) return name;
    const { reals, several } = this.#all;
    if (several) {
      // In a row it is of the connection the row is from. Elsewhere it stands for all of them.
      const one = this.#connection ?? (several.length === 1 ? several[0] : undefined);
      return one ? `${one.source}.${name.slice(5)}` : name;
    }
    return reals.get(name) ?? keep(reals, name, this.#realOf(name));
  }

  /** The connection that the item is, or that it is from. */
  get #connection(): Connected | undefined {
    const { several } = this.#all;
    if (!this.#row) return undefined;
    const { frame, key, now } = this.#row;
    const id = frame.isOfConnections ? key : (now().item as { from?: unknown } | null | undefined)?.from;
    return several?.find((one) => one.id === id) ?? (this.#up ? this.#up.#connection : undefined);
  }

  /** The whole name of a command. Undefined: it is of one connection, and nobody can tell which. */
  command(raw: string): string | undefined {
    const name = this.#real(raw);
    return name.startsWith("this.") ? undefined : name;
  }

  #realOf(name: string): string {
    const rest = name.slice(5);
    const { source, known } = this.#all;
    const whole = `${source}.${rest}`;
    // A source can have values without its own name in front, such as now.
    return !known.info(whole) && known.info(rest) ? rest : whole;
  }

  /** A name that is no value, such as an empty setting, is of nothing: one like that would have the server refuse all the others. */
  #find(name: string): Found {
    const { known, several } = this.#all;
    if (several && name === SEVERAL) return { info: LISTED };
    if (several && name.startsWith("this.")) {
      const many = several.map((from) => ({ from, found: this.#find(`${from.source}.${name.slice(5)}`) }));
      return { many, info: many.find(({ found }) => found.info)?.found.info };
    }
    const [value, which] = name.split("@");
    if (isWhich(which)) return { ...this.#find(value), which };
    const info = known.info(name);
    if (info) return { info, live: known.may(name) ? name : undefined };
    // A field of one of the rows of a list: this.drives.disk-1.temp.
    for (let at = name.lastIndexOf("."); at > 0; at = name.lastIndexOf(".", at - 1)) {
      const list = name.slice(0, at);
      const of = known.info(list);
      if (of?.type !== "list") continue;
      const path = name.slice(at + 1).split(".");
      const live = known.may(list) ? list : undefined;
      const place = { path, key: of.key ?? "id", isNamed: own(of.fields, "name") !== undefined };
      return { live, within: place, info: own(of.fields, path.slice(1).join(".")) as Info };
    }
    return { live: known.may(name) ? name : undefined };
  }

  #of(name: string): Found {
    const own = this.#ofRow(name);
    if (own) return own;
    if (name.startsWith("set.") && this.#all.times.has(name.slice(4))) return MOMENT;
    if (/^set\.[^.]+\.ago$/.test(name) && this.#all.times.has(name.slice(4, -4))) return AGO;
    if (this.#all.typed.size > 0 && name.startsWith("set.")) {
      const info = this.#measured(name.split("."));
      if (info) return { info };
    }
    const { found } = this.#all;
    return found.get(name) ?? keep(found, name, this.#find(name));
  }

  /** How a number of a list setting is written that is in the unit of the value beside it: set.thresholds.cpu-temp.threshold. */
  #measured([, id, row, field]: string[]): Info | undefined {
    const { typed, set, keys } = this.#all;
    const of = own(typed.get(id), field);
    const value = of && within(set.get(id), [row, of], keys.get(id) ?? "id");
    if (typeof value !== "string" || value === "") return undefined;
    const { unit, suffix, format, network } = this.info(value);
    return { unit, suffix, format, network };
  }

  /** What is known of a part of the item. It is as old as its list. */
  #ofRow(name: string): Found | undefined {
    const [first, ...rest] = name.split(".");
    const up = this.#up;
    if (first === "up") return up === undefined ? {} : up.#ofRow(["item", ...rest].join("."));
    if (first !== "item" && name !== "n") return undefined;
    const { live, fields, lives } = this.#row?.frame ?? {};
    const field = rest.join(".");
    const info = first === "item" ? own(fields, field.split("@")[0]) : undefined;
    const { several } = this.#all;
    // A connection is told by its name, and the item has its id.
    if (lives && field === "from")
      return { info: { map: Object.fromEntries(several?.map((c) => [c.id, c.name]) ?? []) } };
    const from = lives && (this.#row?.now().item as { from?: string } | null | undefined)?.from;
    return { live: from === undefined ? live : lives && own(lives, from), info: info ?? {} };
  }

  /** A part of the item: item.name, up.name of the one its list is in, or n. */
  #part(first: string, path: string[], look: Look): unknown {
    const up = this.#up;
    if (first === "up") return up === undefined ? undefined : up.#part("item", path, look);
    if (!this.#row) return undefined;
    look.own(this.#row.own);
    const { item, n } = this.#row.now();
    if (first === "n") return n;
    return path.length === 1 && path[0] === "key" ? this.#row.key : within(item, path, "id");
  }

  /** What the item's own list has in this field, for a scale up to the largest of them. */
  among(name: string, look: Look): unknown[] | undefined {
    const [first, ...path] = name.split(".");
    const { live, lives } = this.#row?.frame ?? {};
    if (first !== "item") return undefined;
    const lists = (lives ? Object.values(lives) : [live]).map((one) => one && look.live(one));
    const all = lists.filter((one) => Array.isArray(one)).flat();
    return all.length > 0 ? all.map((item) => within(item, path, "id")) : undefined;
  }

  /** A setting; how many seconds ago it was, when it is a moment; or a field of one of its rows, by the row's key: set.icons.main.icon. */
  #setting([id, ...path]: string[], look: Look): unknown {
    const { autos, keys, times } = this.#all;
    const [value, auto, key] = [this.#set(id), autos.get(id), keys.get(id)];
    if (times.has(id) && path[0] === "ago") {
      const now = this.get("now", look);
      return typeof value === "number" && typeof now === "number" ? Math.floor((now - value) / 1000) : undefined;
    }
    if (auto && path[0] === "auto") return this.#isAuto(id, value, auto, look);
    if (path.length > 0) return key === undefined ? undefined : within(value, path, key);
    return auto ? this.#rowOf(id, value, auto, look) : value;
  }

  /** The key of the row that was chosen. With Auto, and when that row is gone and doesn't stay, it is the one a value names. */
  #rowOf(id: string, chosen: unknown, of: Auto, look: Look): unknown {
    return this.#isAuto(id, chosen, of, look) ? this.get(this.whole(of.auto)(look), look) : chosen;
  }

  #isAuto(id: string, chosen: unknown, { from, stays }: Auto, look: Look): boolean {
    if (chosen === undefined || chosen === "" || chosen === "auto") return true;
    if (stays) return false;
    const name = this.whole(from)(look);
    const [list, key] = [this.get(name, look), this.keyOf(name)];
    const isThere = (row: Record<string, unknown> | null) => safe(own(row, key)) === safe(chosen);
    // As long as nobody has said which there are, it isn't gone.
    if (!Array.isArray(list) || list.some(isThere)) return false;
    tell(`The card ${this.#all.card}: ${chosen} isn't in ${from} now, so its setting ${id} is Auto.`);
    return true;
  }

  /** The value of a whole name. */
  get(name: string, look: Look): unknown {
    const [first, ...rest] = name.split(".");
    const id = rest.join(".");
    if (first === "item" || first === "up" || name === "n") {
      const [value, which] = name.split("@");
      if (isWhich(which)) return this.#summary(this.kept(value), () => this.get(value, look), which, look);
      return this.#part(first, rest, look);
    }
    if (first === "set") return this.#setting(rest, look);
    if (first === "my") {
      look.own(this.mine(id));
      return this.#all.my.get(id);
    }
    const { several } = this.#all;
    if (several && first === SEVERAL) return this.#connections(several, rest, look);
    const found = this.#of(name);
    if (found.many) {
      const now = () => this.#together(name, found, look);
      return found.which ? this.#summary(keptOf(found), now, found.which, look) : now();
    }
    return this.#one(found, look);
  }

  #one(found: Found, look: Look): unknown {
    if (found.live === undefined) return undefined;
    if (found.which)
      return this.#summary(keptOf(found), () => this.#one({ ...found, which: undefined }, look), found.which, look);
    const value = look.live(found.live);
    return found.within ? within(value, found.within.path, found.within.key) : value;
  }

  #summary(kept: string | undefined, now: () => unknown, which: Which, look: Look): number | undefined {
    return kept === undefined ? undefined : this.#all.stats?.get(kept, now(), which, look);
  }

  /** The connections as items, or a field of one of them by its id. */
  #connections(several: Connected[], path: string[], look: Look): unknown {
    const items = several.map(({ id, name, source }) => ({ id, name, state: look.state(source) ?? "waiting" }));
    return path.length === 0 ? items : within(items, path, "id");
  }

  /** What all connections have, in one: their rows, or a number. */
  #together(name: string, { many = [], info }: Found, look: Look): unknown {
    const all = many.map(({ found }) => this.#one(found, look));
    if (info?.type !== "list") return together(all, info?.together);
    const { joined } = this.#all;
    const had = joined.get(name);
    if (had?.of.every((one, i) => one === all[i])) return had.rows;
    const rows = joinedRows(
      many.map(({ from }, i) => [from, all[i]]),
      info.key ?? "id",
    );
    return keep(joined, name, { of: all, rows }).rows;
  }

  /** Tells a value of one row from that of another, which has the same name there. */
  placeOf(name: string): string {
    const [first, ...path] = name.split(".");
    if (first === "up") return this.#up?.placeOf(["item", ...path].join(".")) ?? name;
    if (first !== "item" || !this.#row) return name;
    const { frame, own, key } = this.#row;
    return [frame.live, own, key, ...path].join(" ");
  }

  /** The name its readings are kept by: its own, or that of a field of a row of a list. Undefined: there can be none. */
  kept(name: string): string | undefined {
    const [first, ...path] = name.split(".");
    if (first !== "item" && first !== "up") return keptOf(this.#of(name));
    if (first === "up") return this.#up?.kept(["item", ...path].join("."));
    const [live, row] = [this.#ofRow(name)?.live, this.#row];
    const { past, item } = row?.now() ?? {};
    if (live === undefined || past === undefined || !row?.frame.isWhole) return undefined;
    // In a list of several connections its key begins with the one it is from, and the server knows it without.
    const from = row.frame.lives ? `${(item as Record<string, unknown> | undefined)?.from}.` : "";
    return rowName(live, [safe(past.slice(from.length)), ...path]);
  }

  /**
   * What people call a value. Of one in a list that is what its row is called now, and then the field. `isThere`: nobody has to guess,
   * as from the name in the files while that row isn't there. No label: nobody says.
   */
  called(name: string, look: Pick<Look, "live">): { label?: string; isThere: boolean } {
    const { info, live, within: place } = this.#of(name);
    if (!place?.isNamed) return { label: info?.label, isThere: true };
    const [word, ...field] = place.path;
    const row = live === undefined ? undefined : within(look.live(live), [word, "name"], place.key);
    const isThere = typeof row === "string" && row !== "";
    return { label: calledIn(isThere ? row : spoken(word), field.join("."), info?.label), isThere };
  }

  /** Whether somebody has said what it is now, also when that is nothing: a row that isn't in its list is gone. */
  isSaid(name: string, look: Look): boolean {
    const { live, within: place } = this.#of(name);
    return this.get(name, look) !== undefined || (!!place && live !== undefined && look.live(live) !== undefined);
  }

  /** Whether it was asked for and nobody has said anything of it so far. Of a source that stopped nothing comes. */
  isComing(name: string, look: Look): boolean {
    const { live, many } = this.#of(name);
    const from = (one: string) => (this.#all.known.info(one) as { source?: string } | undefined)?.source;
    const isNotSaid = (one: string | undefined) => {
      if (one === undefined || look.live(one) !== undefined) return false;
      const source = from(one);
      return source === undefined || look.state(source) !== "stopped";
    };
    return many ? many.some(({ found }) => isNotSaid(found.live)) : isNotSaid(live);
  }

  /** Whether the server has a value by this name itself, and not one of its own or of a list. */
  isLive = (name: string) => this.#of(name).live === name;

  /** Whether the value is old. What the widget has itself never is. */
  isOld(name: string, look: Look): boolean {
    const { live, many } = this.#of(name);
    // Of several it is once nothing comes of any: each row has its own.
    if (many) return many.length > 0 && many.every(({ found }) => found.live !== undefined && look.isOld(found.live));
    return live !== undefined && look.isOld(live);
  }

  /** What is known of a value. Undefined: nobody has said anything of it. */
  about = (raw: string): Info | undefined => this.#of(this.#real(raw)).info;
  info = (raw: string): Info => this.about(raw) ?? {};
}

/** The name of a field of a row, as the server keeps its readings. */
const rowName = (list: string, path: string[]) =>
  path.length === 2 && path.every((part) => part !== "") ? `${list}.${path.join(".")}` : undefined;
const keptOf = ({ live, within: place, many, info }: Found): string | undefined => {
  if (many)
    return namedOf(
      many.map(({ found }) => found.live && keptOf(found)),
      info?.type === "list" ? undefined : info?.together,
    );
  return live !== undefined && place ? rowName(live, place.path) : live;
};

/** A setting that is a date and a time, which is written as one. */
const MOMENT: Found = { info: { type: "time" } };
const AGO: Found = { info: { unit: "s" } };
/** The connections a card shows, as a list. */
const SEVERAL = "connections";
const LISTED: Info = { type: "list", key: "id", fields: FIELDS as Info["fields"] };

const WORDS: ReadonlySet<unknown> = new Set<StateWord>([
  "ok",
  "info",
  "warning",
  "danger",
  "on",
  "off",
  "current",
  "up",
  "down",
]);
export const isState = (value: unknown): value is StateWord => WORDS.has(value);
