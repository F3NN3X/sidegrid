// Divides a page among its cards: cut in two, and each part again, until each part is one card's. So nothing lies on anything else, no room
// is left between them, and what came first stays above or left of what came after. Of all the ways the best is taken. Pure.
import type { Card } from "../../../formats/types.ts";
import { goesOut, meets } from "../../draw/cards.ts";

type At = Card["at"];

/** What a card asks for, in cells and px. */
export interface Wish {
  /** The fewest cells it works in. */
  least: [across: number, down: number];
  /** How bad so many cells are for it. 0: just right. */
  cost: (across: number, down: number) => number;
}

/** What a part of the page that nobody has costs, for each of its cells. */
type Waste = (cells: number) => number;

/** How much is tried. */
interface Breadth {
  /** Up to so many cards every cut is tried, and with more only those so near to what the cards on its two sides ask for. */
  few: number;
  near: number;
  /** With more cards than `few`: so many places to cut between them, from the middle on. */
  middles: number;
}
/** When one takes too long, the next one is taken. The last one never does. */
const BREADTHS: readonly Breadth[] = [
  { few: 14, near: 2, middles: 80 },
  { few: 6, near: 2, middles: 6 },
  { few: 2, near: 1, middles: 3 },
];

/** With more pinned things than this in the page, all goes into one of the rooms between them. */
const MANY = 4;

const between = (least: number, one: number, most: number) => Math.max(least, Math.min(most, one));

interface Grid {
  columns: number;
  rows: number;
}

/** What has room at all, whatever it costs: known once for all cards of a page, and nothing that has none is tried. */
export class Room {
  readonly #least: readonly Wish["least"][];
  readonly #grid: Grid;
  readonly #taken: readonly At[];
  /** The fewest rows for some of the cards that follow each other, by how many columns they have. */
  readonly #rows: Uint8Array;
  /** The largest places that nothing pinned lies in. */
  readonly #places: readonly At[];

  constructor(least: readonly Wish["least"][], grid: Grid, taken: readonly At[]) {
    this.#least = least;
    this.#grid = grid;
    this.#taken = taken;
    this.#places = taken.length > MANY ? freePlaces(grid, taken) : [];
    this.#rows = new Uint8Array(least.length * (least.length + 1) * (grid.columns + 1)).fill(NONE);
    for (let from = least.length - 1; from >= 0; from--)
      for (let to = from + 1; to <= least.length; to++) {
        for (let across = 1; across <= grid.columns; across++)
          this.#rows[this.#at(from, to, across)] = this.#fewest(from, to, across);
        // More cards don't take less.
        if (this.rows(from, to, grid.columns) > grid.rows) break;
      }
  }

  #at = (from: number, to: number, across: number) =>
    (from * (this.#least.length + 1) + to) * (this.#grid.columns + 1) + across;

  /** The fewest rows that these cards take in so many columns. */
  rows = (from: number, to: number, across: number) => this.#rows[this.#at(from, to, across)] ?? NONE;

  #fewest(from: number, to: number, across: number): number {
    const [w, h] = this.#least[from] as Wish["least"];
    if (to - from === 1) return across < w ? NONE : h;
    let best = NONE;
    for (let middle = from + 1; middle < to; middle++) {
      best = Math.min(best, this.rows(from, middle, across) + this.rows(middle, to, across));
      for (let cells = 1; cells < across; cells++) {
        const first = this.rows(from, middle, cells);
        // From here on only the other side gets less.
        const rest = this.rows(middle, to, across - cells);
        best = Math.min(best, Math.max(first, rest));
        if (rest >= first) break;
      }
    }
    return best;
  }

  /** Up to which card they have room on one page, from this one on. The same as `from`: not even that one has. */
  last(from: number): number {
    const { columns, rows } = this.#grid;
    if (this.#places.length > 0) return Math.max(...this.#places.map((place) => this.#in(from, place)));
    return this.#taken.length > MANY ? from : this.#around(from, [0, 0, columns, rows], new Map());
  }

  #in(from: number, [, , across, down]: At): number {
    let to = from;
    while (to < this.#least.length && this.rows(from, to + 1, across) <= down) to++;
    return to;
  }

  #around(from: number, room: At, known: Map<string, number>): number {
    const inIt = this.#taken.find((one) => meets(one, room));
    if (!inIt) return this.#in(from, room);
    const key = `${from} ${room}`;
    const had = known.get(key);
    if (had !== undefined) return had;
    let to = from;
    for (const [one, other] of partsBy(room, inIt))
      to = Math.max(to, this.#around(this.#around(from, one, known), other, known));
    known.set(key, to);
    return to;
  }
}
/** More rows than there are. */
const NONE = 255;

interface Cut {
  cost: number;
  /** How many of the cards are in the first part. 0: it is one card. */
  first: number;
  isAcross: boolean;
  cells: number;
}
const NO: Cut = { cost: Number.POSITIVE_INFINITY, first: 0, isAcross: false, cells: 0 };

/** Finds the best cuts for some of the cards that follow each other, in a room of any size, each once. */
class Cuts {
  readonly #wishes: readonly Wish[];
  /** The fewest rows of some of them in so many columns. */
  readonly #rows: Room["rows"];
  readonly #known = new Map<number, Cut>();
  /** The fewest cells that the cards up to each one take, and what they cost at best. */
  readonly #sums: number[] = [0];
  readonly #costs: number[] = [0];
  readonly #breadth: Breadth;
  /** How many more cuts are tried. */
  #left: number;

  constructor(wishes: readonly Wish[], { columns, rows }: Grid, needs: Room["rows"], breadth: Breadth, most: number) {
    this.#breadth = breadth;
    this.#left = most;
    this.#wishes = wishes;
    this.#rows = needs;
    for (const { least, cost } of wishes) {
      this.#sums.push((this.#sums.at(-1) ?? 0) + least[0] * least[1]);
      let best = Number.POSITIVE_INFINITY;
      for (let w = least[0]; w <= columns; w++)
        for (let h = least[1]; h <= rows; h++) best = Math.min(best, cost(w, h));
      this.#costs.push((this.#costs.at(-1) ?? 0) + best);
    }
  }

  #needs = (from: number, to: number) => (this.#sums[to] ?? 0) - (this.#sums[from] ?? 0);
  /** Less than this they cost in no room. */
  atBest = (from: number, to: number) => (this.#costs[to] ?? 0) - (this.#costs[from] ?? 0);

  get isOver() {
    return this.#left <= 0;
  }
  spend = (tries: number) => {
    this.#left -= tries;
  };

  best(from: number, to: number, across: number, down: number): Cut {
    if (across < 1 || this.#rows(from, to, across) > down) return NO;
    // No grid has more than 96 cells on a side, and no page more than 80 cards.
    const key = ((from * 128 + to) * 128 + across) * 128 + down;
    const known = this.#known.get(key);
    if (known) return known;
    const found =
      to - from === 1
        ? { ...NO, cost: (this.#wishes[from] as Wish).cost(across, down) }
        : this.#cut(from, to, across, down);
    this.#known.set(key, found);
    return found;
  }

  /** How many cells the first part can have, so that both have room. */
  #between(from: number, middle: number, to: number, [across, down]: [number, number], isAcross: boolean) {
    if (!isAcross) return [this.#rows(from, middle, across), down - this.#rows(middle, to, across)] as const;
    let [low, high] = [1, across - 1];
    while (low <= high && this.#rows(from, middle, low) > down) low++;
    while (low <= high && this.#rows(middle, to, across - high) > down) high--;
    return [low, high] as const;
  }

  #cut(from: number, to: number, across: number, down: number): Cut {
    const { few, middles } = this.#breadth;
    const isFew = to - from <= few;
    if (isFew) return this.#among(from + 1, to - 1, [from, to, across, down], true);
    const [half, aside] = [(from + to) >> 1, Math.floor(middles / 2)];
    const best = this.#among(
      Math.max(from + 1, half - aside),
      Math.min(to - 1, half + aside),
      [from, to, across, down],
      false,
    );
    // They have room, so there is a cut somewhere.
    return best === NO ? this.#among(from + 1, to - 1, [from, to, across, down], false) : best;
  }

  /** The best cut between these cards. `isEach`: at each cell, and not only near to where it should be. */
  #among(first: number, last: number, [from, to, across, down]: At, isEach: boolean): Cut {
    let best = NO;
    const all = this.#needs(from, to);
    const { near } = this.#breadth;
    for (let middle = first; middle <= last; middle++)
      for (const isAcross of [false, true]) {
        const [low, high] = this.#between(from, middle, to, [across, down], isAcross);
        const about = between(low, Math.round(((isAcross ? across : down) * this.#needs(from, middle)) / all), high);
        const [begin, end] = isEach ? [low, high] : [Math.max(low, about - near), Math.min(high, about + near)];
        const rest = this.atBest(middle, to);
        for (let cells = begin; cells <= end; cells++) {
          if (this.atBest(from, middle) + rest >= best.cost) break;
          if (this.#left-- <= 0) return best;
          const [w, h] = isAcross ? [cells, down] : [across, cells];
          const one = this.best(from, middle, w, h).cost;
          if (one + rest >= best.cost) continue;
          const [restW, restH] = isAcross ? [across - cells, down] : [across, down - cells];
          const cost = one + this.best(middle, to, restW, restH).cost;
          if (cost < best.cost) best = { cost, first: middle - from, isAcross, cells };
        }
      }
    return best;
  }

  /** Where each of them lies then. */
  lay(from: number, to: number, [x, y, w, h]: At, places: At[]) {
    const { first, isAcross, cells } = this.best(from, to, w, h);
    if (to - from === 1) {
      places[from] = [x, y, w, h];
      return;
    }
    this.lay(from, from + first, isAcross ? [x, y, cells, h] : [x, y, w, cells], places);
    this.lay(from + first, to, isAcross ? [x + cells, y, w - cells, h] : [x, y + cells, w, h - cells], places);
  }
}

/** A way to fill a room: what it costs, and how to write where the cards lie. */
interface Way {
  cost: number;
  lay: (places: At[]) => void;
}
const NO_WAY: Way = { cost: Number.POSITIVE_INFINITY, lay: () => {} };

/** Every place that none of these lies in and that can't be larger to any side, the largest first. */
export function freePlaces({ columns, rows }: Grid, taken: readonly At[]): At[] {
  const isFree = (at: At) => !goesOut({ columns, rows }, at) && !taken.some((one) => meets(one, at));
  const found: At[] = [];
  // Each side of such a place is one of the page or of something that lies there.
  const [lefts, tops] = [
    new Set([0, ...taken.map((at) => at[0] + at[2])]),
    new Set([0, ...taken.map((at) => at[1] + at[3])]),
  ];
  for (const x of lefts)
    for (const y of tops) {
      let deepest = rows - y;
      for (let w = 1; x + w <= columns && deepest > 0; w++) {
        for (const one of taken) if (meets(one, [x + w - 1, y, 1, deepest])) deepest = Math.max(0, one[1] - y);
        const isWhole = !isFree([x + w, y, 1, deepest]) && !isFree([x - 1, y, 1, deepest]) && !isFree([x, y - 1, w, 1]);
        if (deepest > 0 && isWhole) found.push([x, y, w, deepest]);
      }
    }
  return found.sort((a, b) => b[2] * b[3] - a[2] * a[3]);
}

/** How many cells of a room are free. */
const freeIn = ([x, y, w, h]: At, taken: readonly At[]) => {
  const long = (a: number, b: number, c: number, d: number) => Math.max(0, Math.min(a + b, c + d) - Math.max(a, c));
  return taken.reduce((sum, [a, b, c, d]) => sum - long(x, w, a, c) * long(y, h, b, d), w * h);
};

/** The two parts of a room on the sides of each edge of what lies in it. */
function partsBy([x, y, w, h]: At, [a, b, c, d]: At): [At, At][] {
  const down = [a, a + c].filter((edge) => edge > x && edge < x + w);
  const across = [b, b + d].filter((edge) => edge > y && edge < y + h);
  return [
    ...across.map((edge): [At, At] => [
      [x, y, w, edge - y],
      [x, edge, w, y + h - edge],
    ]),
    ...down.map((edge): [At, At] => [
      [x, y, edge - x, h],
      [edge, y, x + w - edge, h],
    ]),
  ];
}

type Needs = Room["rows"];

/** Where the cards lie in the cells that nothing pinned takes, in their order. They have room there. `most`: so many cuts are tried. */
export function divide(
  wishes: readonly Wish[],
  grid: Grid,
  taken: readonly At[],
  waste: Waste,
  needs: Needs,
  most: number,
): At[] {
  for (const breadth of BREADTHS) {
    const limit = breadth === BREADTHS.at(-1) ? Number.POSITIVE_INFINITY : most;
    const found = tried(wishes, grid, taken, waste, new Cuts(wishes, grid, needs, breadth, limit), breadth);
    if (found) return found;
  }
  return [];
}

/** Undefined: it takes too long. */
function tried(
  wishes: readonly Wish[],
  grid: Grid,
  taken: readonly At[],
  waste: Waste,
  cuts: Cuts,
  breadth: Breadth,
): At[] | undefined {
  const known = new Map<string, Way>();

  /** In a room with nothing in it. A part at its end can stay empty, rather than have cards that are far too large. */
  const fill = (from: number, to: number, [x, y, w, h]: At): Way => {
    if (from === to) return { cost: waste(w * h), lay: () => {} };
    let best = NO_WAY;
    const take = (across: number, down: number) => {
      const empty = waste(w * h - across * down);
      if (empty + cuts.atBest(from, to) >= best.cost) return;
      const cost = cuts.best(from, to, across, down).cost + empty;
      if (cost < best.cost) best = { cost, lay: (places) => cuts.lay(from, to, [x, y, across, down], places) };
    };
    for (let across = w; across > 0; across--) take(across, h);
    for (let down = h - 1; down > 0; down--) take(w, down);
    return best;
  };

  const around = (from: number, to: number, room: At): Way => {
    if (cuts.isOver) return NO_WAY;
    const inIt = taken.find((one) => meets(one, room));
    if (!inIt) return fill(from, to, room);
    const key = `${from} ${to} ${room}`;
    const had = known.get(key);
    if (had) return had;
    const parts = partsBy(room, inIt);
    // Nothing of it is free.
    let best = parts.length === 0 && from === to ? { ...NO_WAY, cost: 0 } : NO_WAY;
    const among = (first: number, last: number, [one, other]: [At, At]) => {
      for (let middle = first; middle <= last; middle++) {
        // Going round costs as much as some cuts.
        cuts.spend(4);
        const begin = around(from, middle, one);
        if (begin.cost >= best.cost) continue;
        const rest = around(middle, to, other);
        const cost = begin.cost + rest.cost;
        if (cost >= best.cost) continue;
        const lay = (places: At[]) => {
          begin.lay(places);
          rest.lay(places);
        };
        best = { cost, lay };
      }
    };
    const isFew = to - from <= breadth.few;
    if (!isFew)
      for (const part of parts) {
        const [begin, rest] = part.map((place) => freeIn(place, taken)) as [number, number];
        const about = from + Math.round(((to - from) * begin) / Math.max(1, begin + rest));
        const aside = Math.floor(breadth.middles / 4);
        among(Math.max(from, about - aside), Math.min(to, about + aside), part);
      }
    // They have room, so there is a way.
    if (isFew || best.cost === Number.POSITIVE_INFINITY) for (const part of parts) among(from, to, part);
    known.set(key, best);
    return best;
  };

  let way = NO_WAY;
  if (taken.length > MANY)
    for (const place of freePlaces(grid, taken)) {
      const one = fill(0, wishes.length, place);
      const cost = one.cost + waste(grid.columns * grid.rows - place[2] * place[3]);
      if (cost < way.cost) way = { ...one, cost };
    }
  else way = around(0, wishes.length, [0, 0, grid.columns, grid.rows]);
  if (cuts.isOver) return undefined;
  const places: At[] = [];
  way.lay(places);
  return places;
}
