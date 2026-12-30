// One card as its elements see it: what makes a name, a text or a condition of its widget into something that can be read again and
// again, and what a touch on it changes.
import type {
  CardLook,
  Condition,
  ElementState,
  Heading,
  StateWord,
  WireCommand,
  WireShownConnection,
  WireUnits,
} from "../formats/types";
import type { Fingers } from "./actions/fingers";
import type { Loads } from "./effects/loads";
import type { Fitter } from "./fit/fit";
import { holds, namesIn } from "./logic/condition";
import { filled } from "./logic/filled";
import type { Lit } from "./over/lit";
import type { Opened } from "./over/opened";
import type { Wide } from "./over/wide";
import { own } from "./own";
import type { Script } from "./scripts/script";
import type { Scripts } from "./scripts/scripts";
import { type Slots, slotted } from "./scripts/slots";
import type { Source } from "./source";
import { Steady } from "./steady";
import type { Palette } from "./theme/colors";
import type { Grounds } from "./theme/sheet";
import type { Outfit } from "./theme/wardrobe";
import { joined, UNKNOWN, type Written } from "./values/format";
import { isState, type Names, type Placed, pieces, plain, type Row, within } from "./values/names";
import { type Point, Readings } from "./values/past";
import type { Look, Readers } from "./values/readers";
import {
  about,
  type Differs,
  endsOf,
  type Info,
  type Manner,
  manner,
  type Reading,
  reading,
  type Scale,
  type Steps,
  startsOf,
  stepsOf,
  undescribed,
  widest,
} from "./values/reading";
import type { Stats } from "./values/stats";

/** Formats that say how far a moment is from now. */
const FROM_NOW = new Set(["ago", "until", "short", "calendar", "y", "mo", "md", "d", "h", "m", "s"]);
/** The minutes of a graph, as minutes.schema.json has them. */
const [LEAST, MOST] = [1, 43_200];

/** Seconds. */
const DAY = 86_400;

/** What a stage wears now. */
export interface Dress {
  outfit?: Outfit;
  /** The colours of the cards that have others than the theme's, by their ids. */
  palettes?: ReadonlyMap<string, Palette>;
  /** How the cards are drawn that chose something of it. */
  looks?: ReadonlyMap<string, CardLook>;
  /** What stands on each card has under it, by their ids. Worked out only for who asks. */
  grounds?: ReadonlyMap<string, () => Grounds>;
}
/** What readers of that ask for, to run again with another theme. */
export const WORN = "theme";

/** What all cards of a stage share, the same as long as it is there. */
export interface Shared {
  source: Source;
  /** As the source's, but that several who ask for the same get one answer. */
  history: Source["history"];
  stats: Stats;
  readers: Readers;
  fitter: Fitter;
  dress: Dress;
  loads: Loads;
  lit: Lit;
  /** The worker for the scripts of the effects and the widgets. */
  scripts: Scripts;
  fingers: Fingers;
  opened: Opened;
  wide: Wide;
  sent: Sent;
}

/** What the screen says of the commands on it, and of the connections it shows. */
export interface Sent {
  commands?: Readonly<Record<string, WireCommand>>;
  connections?: readonly WireShownConnection[];
  /** It is the screen of a package. */
  isForeign?: boolean;
}

/** What of it a card reads, and hands to its rows. */
type Reached = Pick<
  Shared,
  "stats" | "source" | "readers" | "history" | "dress" | "fingers" | "opened" | "wide" | "sent"
>;

export interface Shown extends Reading {
  /** The whole name of the value it is of. */
  name: string;
  isOld: boolean;
  how: Manner;
  /** The ends of its scale, where they are known. */
  ends: Partial<Scale>;
  /** What it goes in, where its source says it. */
  steps?: Steps;
  /** The widest it can become. */
  widest(): Written;
}

/** Who hears of it when something of a card is another. */
export interface Told {
  failed: (error: unknown) => void;
  reshaped: () => void;
  learnt: () => void;
  added: () => void;
  recount: () => void;
  /** What something on it means now. Undefined: it has gone, with all that was in it. */
  means: (node: Element, words: readonly string[] | undefined) => void;
  /** A value with a scale was read, and how full it is, from 0 to 1. */
  loads: (name: string, share: number) => void;
}

/** Something that can be read each time one of its values is another. */
export type Read<T> = (look: Look) => T;

/** The largest of a list, for a scale that ends there. */
function largest(all: unknown[] | undefined, times: number): number | undefined {
  const numbers = all?.filter((one): one is number => typeof one === "number") ?? [];
  return numbers.length > 0 ? Math.max(...numbers.map((one) => one * times)) : undefined;
}

let last = 0;

interface Given {
  card: Placed;
  names: Names;
  my: Map<string, unknown>;
  units: WireUnits;
  heading?: Heading;
  /** With a view that a script gave: that script, and the texts of the view. */
  script?: Script;
  slots?: Slots;
}

export class Scope {
  readonly source: Source;
  readonly units: WireUnits;
  readonly names: Names;
  readonly card: Placed;
  /** The title line that has the card's own title and icon. */
  readonly heading?: Heading;
  /** What draws on it. */
  readonly script?: Script;
  readonly #slots?: Slots;
  readonly #readers: Readers;
  readonly #history: Source["history"];
  readonly #my: Map<string, unknown>;
  readonly #told: Told;
  readonly #dress: Dress;
  readonly #given: Given;
  readonly #shared: Reached;
  readonly fingers: Fingers;
  readonly opened: Opened;
  readonly wide: Wide;

  constructor(given: Given, shared: Reached, told: Told) {
    [this.#given, this.#shared] = [given, shared];
    [this.fingers, this.opened, this.wide] = [shared.fingers, shared.opened, shared.wide];
    this.card = given.card;
    this.names = given.names;
    this.heading = given.heading;
    this.source = shared.source;
    this.units = given.units;
    this.script = given.script;
    this.#slots = given.slots;
    this.#my = given.my;
    this.#readers = shared.readers;
    this.#history = shared.history;
    this.#dress = shared.dress;
    this.#told = told;
  }

  /** Its parts are other ones, or need other room. */
  reshaped = () => this.#told.reshaped();
  /** A value that takes room is there for the first time. */
  learnt = () => this.#told.learnt();
  /** Rows of a list on it came later, and take the size there is. */
  added = () => this.#told.added();
  /** Rows of a list on it are higher or lower than they were. */
  recount = () => this.#told.recount();

  /** What the widget remembers, as the one thing all parts of the card share. Only for telling one card from another. */
  get memory(): object {
    return this.#my;
  }

  /** What it gives now, once. */
  now = <T>(read: Read<T>): T => this.#readers.once(read);

  /**
   * The same card, for one item of a list. What a value changes in it never asks for another size: a row takes the size there is. Only
   * the rows a list begins with or grew by say what they learnt, once each, as the rest of the card does.
   */
  in(row: Row, isMore: boolean): Scope {
    const told = this.#told;
    const given = { ...this.#given, names: this.names.in(row), heading: undefined };
    const learnt = isMore ? told.learnt : () => {};
    return new Scope(given, this.#shared, { ...told, reshaped: told.added, learnt });
  }

  /** The same, for a part that has a size of its own. */
  to = (told: Partial<Told>): Scope =>
    new Scope({ ...this.#given, heading: undefined }, this.#shared, { ...this.#told, ...told });

  /** The whole name of a command. Undefined: it is of one connection, and nobody can tell which. */
  command = (raw: string): string | undefined => this.names.command(raw);

  /** It is on the screen of a package. */
  get isForeign(): boolean {
    return this.#shared.sent.isForeign === true;
  }

  /** What the server says of a command by its whole name. */
  about(name: string | undefined): WireCommand | undefined {
    const { commands } = this.#shared.sent;
    if (!commands || name === undefined) return undefined;
    const known = own(commands, name);
    if (known) return known;
    const parts = name.split(".");
    const fits = (open: string[]) =>
      open.length === parts.length && open.every((one, i) => one === "*" || one === parts[i]);
    return Object.entries(commands).find(([open]) => open.includes("*") && fits(open.split(".")))?.[1];
  }

  /** The same card, for what the screen says of it and not its widget: what a touch on it does, and a picture behind it. */
  ofScreen = (): Scope => new Scope({ ...this.#given, names: this.names.ofScreen() }, this.#shared, this.#told);

  /** The same card, for a place on a drawing with texts of its own. What is there takes the room it has, and asks for no size. */
  place(slots: Slots): Scope {
    const [told, nothing] = [this.#told, () => {}];
    const quiet = { ...told, reshaped: nothing, learnt: nothing, added: nothing, recount: nothing };
    return new Scope({ ...this.#given, heading: undefined, slots }, this.#shared, quiet);
  }

  /** The colours this card has. Who asks runs again with another theme. */
  palette(look: Look): Palette | undefined {
    const outfit = this.worn(look);
    return this.#dress.palettes?.get(this.card.id) ?? outfit?.whole.palette;
  }

  /** Reads what a script says in the place of a mark. When it says something else, that is taken apart and read. */
  #slotted<T>(at: number, make: (text: string) => Read<T>): Read<T> {
    const slots = this.#slots;
    let made: { text: string; read: Read<T> } | undefined;
    return (look) => {
      const text = slots?.read(at, look) ?? "";
      if (made?.text !== text) made = { text, read: make(text) };
      return made.read(look);
    };
  }

  /** A text of a view: where a script has one in its place, what that says now. */
  said(text: string): string {
    const at = slotted(text);
    return at === undefined ? text : this.now((look) => this.#slots?.read(at, look) ?? "");
  }

  /** What was chosen for how this card is drawn. Who asks runs again when that is something else. */
  look(look: Look): CardLook | undefined {
    look.own(WORN);
    return this.#dress.looks?.get(this.card.id);
  }

  /** What is worn now. Who asks runs again with another theme. */
  worn(look: Look): Outfit | undefined {
    look.own(WORN);
    return this.#dress.outfit;
  }

  /** What a text on this card has under it. Who asks runs again with another theme. */
  ground(look: Look): Grounds | undefined {
    look.own(WORN);
    return this.#dress.grounds?.get(this.card.id)?.();
  }

  /** Something of the card itself is another. */
  changed = (keys: string[]) => {
    if (keys.length > 0) this.#readers.changed(...keys);
  };

  /** Runs it now, and whenever something it read is another. */
  add = (run: (look: Look) => void) => this.#readers.add(run, this.#told.failed);

  /**
   * For the ref of a node: `start` is called once, when the node is there, and what it gives writes into it whenever something it read
   * is another.
   */
  write<N extends Element>(start: (node: N) => (look: Look) => void) {
    return (node: N | null) => {
      if (!node) return undefined;
      const stop = this.add(start(node));
      return () => {
        stop();
        this.#told.means(node, undefined);
      };
    };
  }

  /** Says what a node means now. The whole card is as bad as the worst on it. */
  means = (node: Element, ...words: (string | undefined)[]) =>
    this.#told.means(
      node,
      words.filter((word) => word !== undefined),
    );

  /** For what something means: see Steady. Who asks runs again when it can be another one. */
  #steady<T>(): (next: T, look: Look) => T {
    const key = `steady ${++last}`;
    const kept = new Steady<T>(() => this.#readers.changed(key));
    return (next, look) => {
      look.own(key);
      return kept.take(next);
    };
  }

  /** A sensor or a list that wasn't there when the page was: by now somebody can say what it is. */
  wonder(name: string, value: unknown) {
    if (value !== undefined && value !== null && this.names.isLive(name) && !this.names.about(name))
      this.source.wonder(name);
  }

  /**
   * A value, ready to draw. `mine` is what a finger set, in its place. `zone` is where a time is told: while nobody knows where that is, no
   * time is.
   */
  value(raw: string, differs: Differs = {}, mine?: () => unknown, zone?: Read<string | undefined>): Read<Shown> {
    const whole = this.names.whole(raw);
    const change = (name: string) => own(this.card.values, raw) ?? own(this.card.values, name);
    const steady = this.#steady<string>();
    let known: { name: string; how: Manner } | undefined;
    let [least, most] = [0, 0];
    return (look) => {
      const name = whole(look);
      if (known?.name !== name) {
        const info = this.names.about(name);
        const isNew = info === undefined && this.names.isLive(name);
        known = { name, how: manner(info ?? (isNew ? undescribed(differs) : {}), differs, change(name)) };
        [least, most] = [0, 0];
      }
      const how = startsOf(known.how, (start) => this.names.get(this.names.whole(start)(look), look));
      const given = this.names.get(name, look);
      const value = mine?.() ?? given;
      this.wonder(name, value);
      if (typeof value === "number")
        [least, most] = [Math.min(least, value * how.times), Math.max(most, value * how.times)];
      if (how.max === "auto" && how.card.max === undefined)
        most = largest(this.names.among(name, look), how.times) ?? most;
      const other = (bound: string) => this.names.get(this.names.whole(bound)(look), look);
      const ends = endsOf(how, other);
      const fromNow = how.way.type === "time" && FROM_NOW.has(how.way.format ?? "");
      const scale = { ends, around: about(least, most) };
      const where = zone && how.way.type === "time" ? zone(look) : "";
      const units = where ? { ...this.units, zone: where } : this.units;
      const read = reading(where === undefined ? null : value, how, scale, units, fromNow ? look.now() : 0);
      const [state, role] = steady(`${read.state} ${read.role}`, look).split(" ") as [Reading["state"], string];
      if (typeof value === "number" && ends.high !== undefined) this.#told.loads(name, read.share);
      return {
        ...read,
        state,
        role,
        name,
        how,
        ends,
        steps: stepsOf(how, other),
        isOld: read.state !== "missing" && this.names.isOld(name, look),
        widest: () => widest(read, how, ends.high, units),
      };
    };
  }

  /** A value as it is, for what draws it many times a second and writes none of it. */
  raw(name: string): Read<{ value: unknown; isOld: boolean }> {
    const whole = this.names.whole(name);
    return (look) => {
      const now = whole(look);
      return { value: this.names.get(now, look), isOld: this.names.isOld(now, look) };
    };
  }

  /** One field of every item of a list, all on one scale. */
  field(raw: string, field: string, differs: Differs = {}): Read<Reading[]> {
    const read = this.column(raw, field, differs);
    return (look) => read(look).all;
  }

  /** The same, with how the field is read and where its scale ends. */
  column(
    raw: string,
    field: string,
    differs: Differs = {},
  ): Read<{ all: Reading[]; how: Manner; ends: Partial<Scale> }> {
    const whole = this.names.whole(raw);
    return (look) => {
      const name = whole(look);
      const list = this.names.get(name, look);
      this.wonder(name, list);
      const change = own(this.card.values, `item.${field}`);
      const read = manner(own(this.names.frame(name).fields, field) ?? {}, differs, change);
      const how = startsOf(read, (start) => this.names.get(this.names.whole(start)(look), look));
      const all = Array.isArray(list) ? list.map((item) => within(item, field.split("."), "id")) : [];
      const numbers = all.filter((one): one is number => typeof one === "number").map((one) => one * how.times);
      const known = endsOf(how, (bound) => this.names.get(this.names.whole(bound)(look), look));
      const isFree = how.max === "auto" && how.card.max === undefined;
      const ends = isFree ? { ...known, high: Math.max(...numbers, 0) || 1 } : known;
      const scale = { ends, around: about(Math.min(...numbers, 0), Math.max(...numbers, 0)) };
      return { all: all.map((one) => reading(one, how, scale, this.units, 0)), how, ends };
    };
  }

  /** The name somebody gave a value, on the card or everywhere, or that it came with: as a template it is the same text. */
  given(raw: string): string | undefined {
    const name = own(this.card.values, raw)?.label ?? this.names.info(raw).label;
    return name === undefined ? undefined : plain(name);
  }

  /** What people call a value, as a template: {my.of} is another value after a touch. */
  label(raw: string): string {
    const parts = pieces(raw);
    if (parts.length === 1 && typeof parts[0] !== "string") return `{${parts[0].name}:label}`;
    return this.given(raw) ?? raw;
  }

  /** A text with its values in it, and how many of those are there. One without any always is. `isWhole`: none is missing. */
  text(template: string, zone?: Read<string | undefined>): Read<{ text: string; known: number; isWhole: boolean }> {
    const at = slotted(template);
    if (at !== undefined) return this.#slotted(at, (text) => this.text(text, zone));
    const parts = pieces(template).map((piece) =>
      typeof piece === "string" ? piece : this.#inBraces(piece.name, zone),
    );
    return (look) => {
      let known = parts.every((part) => typeof part === "string") ? 1 : 0;
      let isWhole = true;
      const text = parts.map((part) => {
        const said = typeof part === "string" ? part : part(look);
        if (said === undefined) isWhole = false;
        else if (typeof part !== "string") known++;
        return said ?? UNKNOWN;
      });
      return { text: text.join(""), known, isWhole };
    };
  }

  /** What stands in braces: a name, two with " of " between them, and how it is written after a colon. */
  #inBraces(inside: string, zone?: Read<string | undefined>): Read<string | undefined> {
    const [, body, way] = /^(.*?)(?::(\w+))?$/.exec(inside) as unknown as [string, string, string | undefined];
    if (way === "count") {
      const whole = this.names.whole(body);
      return (look) => {
        const list = this.names.get(whole(look), look);
        return Array.isArray(list) ? String(list.length) : undefined;
      };
    }
    if (way === "label") {
      const whole = this.names.whole(body);
      let had: { real: string; label?: string; isThere: boolean } | undefined;
      return (look) => {
        const name = this.names.get(whole(look), look);
        const option = this.names.option(body, name);
        if (option !== undefined) return option;
        if (typeof name !== "string" || name === "") return undefined;
        const real = this.names.whole(name)(look);
        const given = own(this.card.values, real)?.label;
        if (given !== undefined) return given;
        const now = { real, ...this.names.called(real, look) };
        const before = had?.real === real ? had : undefined;
        // One that comes and goes in its list keeps its name, and takes other room only once: when that is there for the first time.
        if (!before?.isThere || now.isThere) had = now;
        if (before && !before.isThere && now.isThere) this.learnt();
        return had?.label ?? name;
      };
    }
    if (way === "left") {
      const read = this.value(body);
      return (look) => {
        const { value, ends, how, state } = read(look);
        if (state === "missing" || typeof value !== "number" || ends.high === undefined) return undefined;
        const left = Math.max(ends.high - value, 0);
        const { text, unit } = reading(left / how.times, how, { ends, around: about(0, left) }, this.units, 0);
        return joined([text, unit]);
      };
    }
    const reads = body
      .split(" of ")
      .map((name) => this.value(name, way ? { format: way as Info["format"] } : {}, undefined, zone));
    return (look) => {
      const all = reads.map((read) => read(look));
      if (all.some((one) => one.state === "missing")) return undefined;
      // 46.2 / 63.7 GB: the unit is written once when both have the same.
      const isSame = all.length > 1 && all.every((one) => one.unit === all[0].unit);
      return all.map((one, i) => joined([one.text, isSame && i < all.length - 1 ? "" : one.unit])).join(" / ");
    };
  }

  /** The readings of a value over the last so many minutes: what was kept, and then what comes. */
  past(
    raw: string,
    differs: Differs,
    minutes: Read<number>,
    key: string,
    /** What is no number as one, for its place in the past. On and off are kept as 1 and 0. */
    numbered = ({ value }: Shown): number | null => (typeof value === "boolean" ? Number(value) : null),
  ): Read<{ now: Shown; points: Point[]; from: number; to: number; isList?: boolean }> {
    const read = this.value(raw, differs);
    const readings = new Readings(
      this.#history,
      () => this.source.clock.now(),
      () => this.#readers.changed(key),
    );
    return (look) => {
      look.own(key);
      const [now, to] = [read(look), look.now()];
      const span = Math.min(Math.max(minutes(look), LEAST), MOST);
      const has = this.names.get(now.name, look);
      // One that is many readings itself has nothing kept of it: they are spread over the time.
      if (Array.isArray(has)) {
        const [from, step] = [to - span * 60_000, (span * 60_000) / Math.max(has.length - 1, 1)];
        const points = has.map(
          (one, i): Point => [
            from + i * step,
            typeof one === "number" && Number.isFinite(one) ? one * now.how.times : null,
          ],
        );
        return { now, points, from, to, isList: true };
      }
      const isUnsaid = has === undefined && !this.names.isSaid(now.name, look);
      const value = isUnsaid ? undefined : typeof now.value === "number" ? now.value : numbered(now);
      const { isOld, how } = now;
      const name = this.names.kept(now.name);
      const points = name ? readings.read({ name, value, times: how.times, isOld }, span, to) : [];
      return { now, points, from: to - span * 60_000, to };
    };
  }

  /** For how many seconds of the last day a value was above a limit, as a length of time. */
  above(raw: string, limit: number | string): Read<Shown> {
    const [read, bound] = [this.value(raw), typeof limit === "string" ? this.raw(limit) : undefined];
    const how = manner({ unit: "s", max: DAY });
    const scale = { ends: { low: 0, high: DAY }, around: about(0, DAY) };
    return (look) => {
      const now = read(look);
      const [at, name] = [bound ? bound(look).value : limit, this.names.kept(now.name)];
      const isKnown = typeof at === "number" && name !== undefined;
      const seconds = isKnown ? this.#shared.stats.above(name, at, look) : undefined;
      const said = reading(seconds, how, scale, this.units, 0);
      // 23h 59m is wider than a whole day.
      const longest = () => widest(said, how, DAY - 60, this.units);
      return { ...said, name: now.name, how, ends: scale.ends, isOld: now.isOld, widest: longest };
    };
  }

  condition(when: Condition): Read<boolean> {
    const steady = this.#steady<boolean>();
    return (look) => {
      const get = (name: string) => this.names.get(this.names.whole(name)(look), look);
      const isSo = holds(
        filled(when, (text) => this.names.whole(text)(look), get),
        get,
      );
      return steady(isSo, look);
    };
  }

  /** Whether nobody knows yet what a condition asks for, or a part of it. */
  lacks(when: Condition): Read<boolean> {
    const all = namesIn(when);
    return (look) =>
      all.some((name) => (this.names.get(this.names.whole(name)(look), look) ?? undefined) === undefined);
  }

  /** What `state` of an element says it means now. */
  states(state: ElementState["state"]): Read<StateWord[]> {
    if (state === undefined) return () => [];
    if (isState(state)) return () => [state];
    const at = typeof state === "string" ? slotted(state) : undefined;
    if (at !== undefined) return this.#slotted(at, (word) => () => (isState(word) ? [word] : []));
    if (typeof state === "string") {
      const [read, steady] = [this.value(state), this.#steady<unknown>()];
      return (look) => {
        const now = read(look);
        const said = steady(isState(now.value) ? now.value : now.state, look);
        return isState(said) ? [said] : [];
      };
    }
    const all = Object.entries(state).map(([word, when]) => [word, this.condition(when)] as const);
    return (look) => all.filter(([word, read]) => isState(word) && read(look)).map(([word]) => word as StateWord);
  }

  /** Changes what the widget remembers. */
  remember(id: string, now: string | number | boolean | undefined) {
    if (this.#my.get(id) === now) return;
    this.#my.set(id, now);
    this.#readers.changed(this.names.mine(id));
  }
}
