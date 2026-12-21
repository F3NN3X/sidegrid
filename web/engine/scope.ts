// One card as its elements see it: what makes a name, a text or a condition of its widget into something that can be read again and
// again, and what a touch on it changes.
import type { Actions, Condition, ElementCommon, StateWord, WireUnits } from "../formats/types";
import type { Fitter } from "./fit/fit";
import { holds } from "./logic/condition";
import { own } from "./own";
import type { Source } from "./source";
import { joined, UNKNOWN, type Written } from "./values/format";
import { isState, type Names, type Placed, pieces } from "./values/names";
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
  widest,
} from "./values/reading";

/** Formats that say how far a moment is from now. */
const FROM_NOW = new Set(["ago", "until", "short", "d", "h", "m", "s"]);
/** The minutes of a graph, as minutes.schema.json has them. */
const [LEAST, MOST] = [1, 43_200];

/** What all cards of a stage share, the same as long as it is there. */
export interface Shared {
  source: Source;
  /** As the source's, but that several who ask for the same get one answer. */
  history: Source["history"];
  readers: Readers;
  fitter: Fitter;
}

export interface Shown extends Reading {
  /** The whole name of the value it is of. */
  name: string;
  isOld: boolean;
  how: Manner;
  /** The ends of its scale, where they are known. */
  ends: Partial<Scale>;
  /** The widest it can become. */
  widest(): Written;
}

/** Something that can be read each time one of its values is another. */
export type Read<T> = (look: Look) => T;

export class Scope {
  readonly source: Source;
  readonly units: WireUnits;
  readonly names: Names;
  readonly card: Placed;
  readonly #readers: Readers;
  readonly #history: Source["history"];
  readonly #my: Map<string, unknown>;
  readonly #failed: (error: unknown) => void;
  /** Its parts are other ones, or need other room: the sizes are looked for again. */
  readonly reshaped: () => void;

  constructor(
    given: { card: Placed; names: Names; my: Map<string, unknown>; units: WireUnits },
    shared: Pick<Shared, "source" | "readers" | "history">,
    told: { failed: (error: unknown) => void; reshaped: () => void },
  ) {
    this.card = given.card;
    this.names = given.names;
    this.source = shared.source;
    this.units = given.units;
    this.#my = given.my;
    this.#readers = shared.readers;
    this.#history = shared.history;
    this.#failed = told.failed;
    this.reshaped = told.reshaped;
  }

  /** What it gives now, once. */
  now = <T>(read: Read<T>): T => this.#readers.once(read);

  /** Runs it now, and whenever something it read is another. */
  add = (run: (look: Look) => void) => this.#readers.add(run, this.#failed);

  /**
   * For the ref of a node: `start` is called once, when the node is there, and what it gives writes into it whenever something it read
   * is another.
   */
  write<N extends Element>(start: (node: N) => (look: Look) => void) {
    return (node: N | null) => (node ? this.add(start(node)) : undefined);
  }

  /** A value, ready to draw. */
  value(raw: string, differs: Differs = {}): Read<Shown> {
    const whole = this.names.whole(raw);
    const change = (name: string) => own(this.card.values, raw) ?? own(this.card.values, name);
    let last: { name: string; how: Manner } | undefined;
    let [least, most] = [0, 0];
    return (look) => {
      const name = whole(look);
      if (last?.name !== name) {
        last = { name, how: manner(this.names.info(name), differs, change(name)) };
        [least, most] = [0, 0];
      }
      const { how } = last;
      const value = this.names.get(name, look);
      // A sensor that wasn't there when the page was: by now somebody can say what it is.
      if (value !== undefined && value !== null && this.names.isLive(name) && !this.names.about(name))
        this.source.wonder(name);
      if (typeof value === "number")
        [least, most] = [Math.min(least, value * how.times), Math.max(most, value * how.times)];
      const ends = endsOf(how, (bound) => this.names.get(this.names.whole(bound)(look), look));
      const fromNow = how.way.type === "time" && FROM_NOW.has(how.way.format ?? "");
      const scale = { ends, around: about(least, most) };
      const read = reading(value, how, scale, this.units, fromNow ? look.now() : 0);
      return {
        ...read,
        name,
        how,
        ends,
        isOld: read.state !== "missing" && this.names.isOld(name, look),
        widest: () => widest(read, how, ends.high, this.units),
      };
    };
  }

  /** What people call a value, as a template: {my.of} is another value after a touch. */
  label(raw: string): string {
    const parts = pieces(raw);
    if (parts.length === 1 && typeof parts[0] !== "string") return `{${parts[0].name}:label}`;
    return own(this.card.values, raw)?.label ?? this.names.info(raw).label ?? raw;
  }

  /** A text with its values in it, and how many of those are there. One without any always is. */
  text(template: string): Read<{ text: string; known: number }> {
    const parts = pieces(template).map((piece) => (typeof piece === "string" ? piece : this.#inBraces(piece.name)));
    return (look) => {
      let known = parts.every((part) => typeof part === "string") ? 1 : 0;
      const text = parts.map((part) => {
        const said = typeof part === "string" ? part : part(look);
        if (typeof part !== "string" && said !== undefined) known++;
        return said ?? UNKNOWN;
      });
      return { text: text.join(""), known };
    };
  }

  /** What stands in braces: a name, two with " of " between them, and how it is written after a colon. */
  #inBraces(inside: string): Read<string | undefined> {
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
      return (look) => {
        const name = this.names.get(whole(look), look);
        if (typeof name !== "string" || name === "") return undefined;
        const real = this.names.whole(name)(look);
        return own(this.card.values, real)?.label ?? this.names.info(real).label ?? name;
      };
    }
    const reads = body.split(" of ").map((name) => this.value(name, way ? { format: way as Info["format"] } : {}));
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
  ): Read<{ now: Shown; points: Point[]; from: number; to: number }> {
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
      const value = has === undefined ? undefined : typeof now.value === "number" ? now.value : null;
      const { isOld, how } = now;
      const points = this.names.isLive(now.name)
        ? readings.read({ name: now.name, value, times: how.times, isOld }, span, to)
        : [];
      return { now, points, from: to - span * 60_000, to };
    };
  }

  condition(when: Condition): Read<boolean> {
    return (look) => holds(when, (name) => this.names.get(this.names.whole(name)(look), look));
  }

  /** What `state` of an element says it means now. */
  states(state: ElementCommon["state"]): Read<StateWord[]> {
    if (state === undefined) return () => [];
    if (isState(state)) return () => [state];
    if (typeof state === "string") {
      const read = this.value(state);
      return (look) => {
        const now = read(look);
        const said = isState(now.value) ? now.value : now.state;
        return isState(said) ? [said] : [];
      };
    }
    const all = Object.entries(state).map(([word, when]) => [word, this.condition(when)] as const);
    return (look) => all.filter(([word, read]) => isState(word) && read(look)).map(([word]) => word as StateWord);
  }

  /** What a touch does, when all it does is change what the widget remembers. The rest of touch comes later. */
  touch(tap: Actions | undefined): (() => void) | undefined {
    const all = tap === undefined || typeof tap === "string" ? [] : [tap].flat();
    if (all.length === 0 || !all.every((action) => "set" in action)) return undefined;
    return () => {
      for (const action of all) {
        if (!("set" in action)) continue;
        for (const [id, value] of Object.entries(action.set)) this.#remember(id, value);
      }
    };
  }

  #remember(id: string, value: string | number | boolean) {
    // Text may hold values in braces.
    const now = typeof value === "string" && value.includes("{") ? this.now(this.text(value)).text : value;
    if (this.#my.get(id) === now) return;
    this.#my.set(id, now);
    this.#readers.changed(this.names.mine(id));
  }
}
