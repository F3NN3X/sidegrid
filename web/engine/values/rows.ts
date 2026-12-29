// The items of a list as a widget shows them: chosen, in their order, and each with a name of its own, so that what is drawn for one goes
// where it goes. Pure, but for what it remembers of the last time.
import type { Condition, ElementList } from "../../formats/types";
import { type Get, holds } from "../logic/condition";
import { filled } from "../logic/filled";
import type { Scope } from "../scope";
import { type Frame, type Row, safe, within } from "./names";
import type { Look } from "./readers";

/** The most that are drawn, unless the widget's file itself says a higher number. The others are counted. */
const MOST = 100;

interface Item {
  key: string;
  item: unknown;
  /** From 1, in the order they are shown in. */
  n: number;
  /** What it is called in its history. Of those that are written alike there only the first has one, as on the server. */
  past?: string;
}

/** Numbers by how large they are, and all else as text. What nobody knows comes last, whichever way round. */
function compare(a: unknown, b: unknown, isBack: boolean): number {
  const [noA, noB] = [a === undefined || a === null, b === undefined || b === null];
  if (noA || noB) return Number(noA) - Number(noB);
  const way = typeof a === "number" && typeof b === "number" ? a - b : String(a).localeCompare(String(b), "en");
  return isBack ? -way : way;
}

/** Puts them in the order of a field, such as -item.temp. Those with the same keep theirs. */
export function sorted(items: Item[], sort: string): Item[] {
  const isBack = sort.startsWith("-");
  const field = sort
    .replace(/^-/, "")
    .replace(/^item\./, "")
    .split(".");
  const by = ({ item, key }: Item) => (field[0] === "key" ? key : within(item, field, "id"));
  return [...items].sort((a, b) => compare(by(a), by(b), isBack));
}

/** Each item with the name its field gives it. Two with the same name are two all the same. */
export function named(list: unknown[], field: string): Item[] {
  const seen = new Map<string, number>();
  const written = new Set<string>();
  return list.map((item, i) => {
    const own = item !== null && typeof item === "object" ? within(item, [field], "id") : item;
    const hasOwn = own !== undefined && own !== null && typeof own !== "object";
    const name = hasOwn ? String(own) : `#${i}`;
    const past = hasOwn && !written.has(safe(name)) ? name : undefined;
    if (past !== undefined) written.add(safe(past));
    const again = seen.get(name) ?? 0;
    seen.set(name, again + 1);
    return { key: again > 0 ? `${name} #${again}` : name, item, n: i + 1, past };
  });
}

const isSame = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** What was read of a list. */
export interface Listed {
  /** The names of the rows that are drawn. */
  keys: string[];
  /** How many there are. */
  all: number;
  /** Whether anybody has said what is in it. */
  isKnown: boolean;
}

export class Rows {
  readonly #scope: Scope;
  readonly #spec: ElementList;
  readonly #name: string;
  readonly #id: string;
  readonly #most: number;
  #items = new Map<string, Item>();
  #scopes = new Map<string, Scope>();
  #frame: Frame = {};
  /** The rows that made the list longer when they came. One that only takes the place of another isn't one. */
  #more = new Set<string>();

  /** `id` is another one for each list there is. At most so many rows are there: `most`. */
  constructor(name: string, spec: ElementList, scope: Scope, id: string, most = MOST) {
    this.#name = name;
    this.#spec = spec;
    this.#scope = scope;
    this.#id = id;
    this.#most = most;
  }

  /** A number that somebody chose on the card can't make it more. */
  get #most() {
    const { limit } = this.#spec;
    return typeof limit === "number" ? Math.max(limit, MOST) : MOST;
  }

  /** Reads the list. Whoever reads a part of a row that is another now is told. */
  read = (look: Look): Listed => {
    const { names } = this.#scope;
    const name = names.whole(this.#name)(look);
    this.#frame = names.frame(name);
    const list = names.get(name, look);
    this.#scope.wonder(name, list);
    const all = Array.isArray(list) ? this.#choose(named(list, names.keyOf(name)), look) : [];
    const before = this.#items;
    this.#items = new Map(all.slice(0, this.#most).map((one) => [one.key, one]));
    const others = [...this.#items.values()].filter(({ key, item, n }) => {
      const had = before.get(key);
      return had && (had.n !== n || !isSame(had.item, item));
    });
    this.#scope.changed(others.map(({ key }) => this.#own(key)));
    if (this.#items.size > before.size) for (const key of this.#items.keys()) if (!before.has(key)) this.#more.add(key);
    for (const key of this.#more) if (!this.#items.has(key)) this.#more.delete(key);
    for (const key of this.#scopes.keys()) if (!this.#items.has(key)) this.#scopes.delete(key);
    return { keys: [...this.#items.keys()], all: all.length, isKnown: Array.isArray(list) };
  };

  #choose(items: Item[], look: Look): Item[] {
    const { where, sort, limit } = this.#spec;
    const { names } = this.#scope;
    const read = (name: string) => names.get(names.whole(name)(look), look);
    const chosen = where === undefined ? items : items.filter((one) => this.#holds(where, one, look));
    const order = sort?.startsWith("set.") ? read(sort) : sort;
    const ordered = typeof order === "string" && order !== "" ? sorted(chosen, order) : chosen;
    const most = typeof limit === "string" ? Number(read(limit)) || ordered.length : (limit ?? ordered.length);
    return ordered.slice(0, most).map((one, i) => ({ ...one, n: i + 1 }));
  }

  #holds(where: Condition, one: Item, look: Look): boolean {
    const row: Row = { frame: this.#frame, own: this.#own(one.key), key: one.key, now: () => one };
    const names = this.#scope.names.in(row);
    // It is told by the list itself, so it waits for none of its rows.
    const quiet = { ...look, own: (key: string) => key !== row.own && look.own(key) };
    const get: Get = (name) => names.get(names.whole(name)(quiet), quiet);
    return holds(
      filled(where, (text) => names.whole(text)(quiet), get),
      get,
    );
  }

  #own = (key: string) => `row ${this.#id} ${safe(key)} ${key}`;

  /** The card as one of the rows has it, the same one as long as the row is there. */
  scope(key: string): Scope {
    const known = this.#scopes.get(key);
    if (known) return known;
    // The last thing it was: a row that has just gone is still read until it is taken away.
    let last: Item = { key, item: undefined, n: 0 };
    const now = () => {
      last = this.#items.get(key) ?? last;
      return last;
    };
    const frame = () => this.#frame;
    const row: Row = {
      get frame() {
        return frame();
      },
      own: this.#own(key),
      key,
      now,
    };
    const made = this.#scope.in(row, this.#more.has(key));
    this.#scopes.set(key, made);
    return made;
  }
}
