// The names in a widget's file: which value each stands for, on one card. They are taken apart once, when the card is built.
import type { Card, Pinned, StateWord, Widget } from "../../formats/types";
import { own } from "../own";
import type { Known } from "./known";
import type { Look } from "./readers";
import type { Info } from "./reading";

/** A name, or a text with names in braces, some of them inside another: this.games.{set.league}. */
export type Piece = string | { name: string };

/** The texts and the names in braces of a template, in order. */
export function pieces(text: string): Piece[] {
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

/** What a card is made from. */
export type Placed = Pick<Card, "id" | "connection" | "settings" | "values" | "hide"> & Pick<Pinned, "widget">;

/** A field of a row, or a row of a list by its key. */
function within(value: unknown, path: string[], key: string): unknown {
  let at = value;
  for (const part of path) {
    if (Array.isArray(at)) at = at.find((row) => safe(own(row as Record<string, unknown> | null, key)) === part);
    else if (at && typeof at === "object") at = own(at as Record<string, unknown>, part);
    else return undefined;
  }
  return at;
}

/** What a whole name is of. */
interface Found {
  /** What the connection is asked for: the value, or the list it is a field of. Undefined: nothing the server would give. */
  live?: string;
  /** The place in that list, and the field that names its rows. */
  within?: { path: string[]; key: string };
  info?: Info;
}

/** What each name on one card stands for: a live value, a setting, or what the widget remembers. */
export class Names {
  #known: Known;
  /** What was looked up so far, which holds as long as what is known of it is the same. */
  readonly #found = new Map<string, Found>();
  readonly #reals = new Map<string, string>();
  readonly #set = new Map<string, unknown>();
  readonly #my: Map<string, unknown>;
  /** What stands in front of a value of its own plugin or source. */
  readonly #this: string;
  readonly #key: string;
  readonly #wholes = new Map<string, (look: Look) => string>();

  constructor(card: Placed, widget: Widget, known: Known, my: Map<string, unknown>) {
    this.#known = known;
    this.#my = my;
    this.#key = card.id;
    const given = card.settings as Record<string, unknown> | undefined;
    for (const setting of widget.settings ?? []) {
      const value = own(given, setting.id) ?? ("default" in setting ? setting.default : undefined);
      // A time is written as text in the file, in the time of whoever reads it.
      const isTime = setting.type === "time" && typeof value === "string";
      this.#set.set(setting.id, isTime ? Date.parse(value) || undefined : value);
    }
    const from = widget.source ?? `pkg.${card.widget?.split("/")[0]}`;
    this.#this = card.connection ? `${from}.${card.connection}` : from;
  }

  /** Goes on with what is known now. False when that is something else for a name this card has read: then it is another card. */
  takes(known: Known): boolean {
    if (known === this.#known) return true;
    this.#known = known;
    for (const [name, had] of this.#found) {
      const { live, info, within } = this.#find(name);
      if (live !== had.live || info !== had.info || within?.key !== had.within?.key) return false;
    }
    return [...this.#reals].every(([raw, name]) => this.#realOf(raw) === name);
  }

  /** The key a reader of `my` waits for. */
  mine = (id: string) => `my ${this.#key} ${id}`;

  /** Gives, each time it is asked, the whole name that `raw` stands for: {my.of} is another one after a touch. */
  whole(raw: string): (look: Look) => string {
    const known = this.#wholes.get(raw);
    if (known) return known;
    const made = this.#apart(raw);
    this.#wholes.set(raw, made);
    return made;
  }

  #apart(raw: string): (look: Look) => string {
    const parts = pieces(raw);
    if (parts.every((part) => typeof part === "string")) {
      const name = this.#real(raw);
      return () => name;
    }
    const isAll = parts.length === 1;
    const one = (part: Piece, look: Look) => {
      if (typeof part === "string") return part;
      const value = this.get(this.whole(part.name)(look), look);
      return isAll ? String(value ?? "") : safe(value);
    };
    return (look) => this.#real(parts.map((part) => one(part, look)).join(""));
  }

  #real(name: string): string {
    if (!name.startsWith("this.")) return name;
    const real = this.#reals.get(name) ?? this.#realOf(name);
    this.#reals.set(name, real);
    return real;
  }

  #realOf(name: string): string {
    const rest = name.slice(5);
    const whole = `${this.#this}.${rest}`;
    // A source can have values without its own name in front, such as now.
    return !this.#known.info(whole) && this.#known.info(rest) ? rest : whole;
  }

  /** A name that is no value, such as an empty setting, is of nothing: one like that would have the server refuse all the others. */
  #find(name: string): Found {
    const info = this.#known.info(name);
    if (info) return { info, live: this.#known.may(name) ? name : undefined };
    // A field of one of the rows of a list: this.drives.disk-1.temp.
    for (let at = name.lastIndexOf("."); at > 0; at = name.lastIndexOf(".", at - 1)) {
      const list = name.slice(0, at);
      const of = this.#known.info(list);
      if (of?.type !== "list") continue;
      const path = name.slice(at + 1).split(".");
      const live = this.#known.may(list) ? list : undefined;
      return { live, within: { path, key: of.key ?? "id" }, info: own(of.fields, path.slice(1).join(".")) as Info };
    }
    return { live: this.#known.may(name) ? name : undefined };
  }

  #of(name: string): Found {
    const found = this.#found.get(name) ?? this.#find(name);
    this.#found.set(name, found);
    return found;
  }

  /** The value of a whole name. */
  get(name: string, look: Look): unknown {
    const [first, ...rest] = name.split(".");
    const id = rest.join(".");
    if (first === "set") return this.#set.get(id);
    if (first === "my") {
      look.own(this.mine(id));
      return this.#my.get(id);
    }
    const found = this.#of(name);
    if (found.live === undefined) return undefined;
    const value = look.live(found.live);
    return found.within ? within(value, found.within.path, found.within.key) : value;
  }

  /** Whether the server has a value by this name itself, and not one of its own or of a list. */
  isLive = (name: string) => this.#of(name).live === name;

  /** Whether the value is old. What the widget has itself never is. */
  isOld(name: string, look: Look): boolean {
    const { live } = this.#of(name);
    return live !== undefined && look.isOld(live);
  }

  /** What is known of a value. Undefined: nobody has said anything of it. */
  about = (raw: string): Info | undefined => this.#of(this.#real(raw)).info;
  info = (raw: string): Info => this.about(raw) ?? {};
}

const WORDS: ReadonlySet<unknown> = new Set<StateWord>(["ok", "info", "warning", "danger", "on", "off", "current"]);
export const isState = (value: unknown): value is StateWord => WORDS.has(value);
