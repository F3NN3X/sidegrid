// What an effect wants drawn, read as something a stranger sent: every number finite and within its limits, every name one of ours, and no
// more of anything than there may be. Pure.
import { costOf } from "./cost";
import {
  DEEPEST,
  FAR,
  MOST_COST,
  MOST_DASHES,
  MOST_MARKS,
  MOST_POINTS,
  MOST_STOPS,
  WIDEST_GLOW,
  WIDEST_LINE,
} from "./limits";
import type { CardTold, Size } from "./messages";

export type Rgba = readonly [red: number, green: number, blue: number, alpha: number];
/** Finds a colour by its name. Undefined when there is none. */
export type Colors = (name: string) => Rgba | undefined;

export interface Gradient {
  from: number[];
  to: number[];
  /** The px a round one reaches. */
  radial?: number;
  stops: [at: number, color: Rgba][];
}
export type Paint = Rgba | Gradient;

export interface Look {
  fill?: Paint;
  stroke?: Paint;
  width: number;
  alpha: number;
  glow: number;
  round: number;
  dash: number[];
  phase: number;
  /** Degrees. */
  turn: number;
  isClosed: boolean;
  isFlipped: boolean;
}

const SHAPES = { rect: 4, circle: 3, ellipse: 4, image: 4 } as const;
const LINES = ["path", "curve"] as const;

export type Mark =
  | { is: keyof typeof SHAPES; at: number[]; look: Look; name?: string }
  | { is: (typeof LINES)[number]; at: number[]; look: Look }
  | { is: "in"; at: number[]; round: number }
  | { is: "out" };

export interface Marks {
  marks: Mark[];
  /** What it costs to draw them (cost.ts). */
  cost: number;
  /** Something in it is none of this. */
  isWrong: boolean;
  /** There is more in it than is drawn. */
  isOver: boolean;
}

/** Something isn't what it has to be. */
class Wrong extends Error {}

function number(from: unknown, low: number, high: number): number {
  if (typeof from !== "number" || !Number.isFinite(from)) throw new Wrong();
  return Math.min(Math.max(from, low), high);
}
const optional = (from: unknown, low: number, high: number, usual: number) =>
  from === undefined ? usual : number(from, low, high);

function numbers(from: unknown, count: number): number[] {
  if (!Array.isArray(from) || from.length !== count) throw new Wrong();
  return from.map((one) => number(one, -FAR, FAR));
}

function text(from: unknown): string {
  if (typeof from !== "string" || from.length > 100) throw new Wrong();
  return from;
}

const isThing = (from: unknown): from is Record<string, unknown> =>
  typeof from === "object" && from !== null && !Array.isArray(from);

/** Undefined when there is none, or one of its colours isn't known: then nothing is drawn with it. */
function paint(from: unknown, colors: Colors): Paint | undefined {
  if (from === undefined || from === null || from === "") return undefined;
  if (typeof from === "string") return colors(text(from));
  if (!isThing(from) || !Array.isArray(from.stops) || from.stops.length === 0 || from.stops.length > MOST_STOPS)
    throw new Wrong();
  const stops = from.stops.map((stop): [number, Rgba | undefined] => {
    if (!Array.isArray(stop)) throw new Wrong();
    const [at, name, share] = stop;
    const [place, alpha] = [number(at, 0, 1), optional(share, 0, 1, 1)];
    const color = colors(text(name));
    return [place, color && [color[0], color[1], color[2], color[3] * alpha]];
  });
  const [start, end] = [numbers(from.from, 2), from.to === undefined ? undefined : numbers(from.to, 2)];
  const radial = from.radial === undefined ? undefined : number(from.radial, 0, FAR);
  if (!end && radial === undefined) throw new Wrong();
  if (stops.some(([, color]) => !color)) return undefined;
  return { from: start, to: end ?? start, radial, stops: stops as Gradient["stops"] };
}

function dashes(from: unknown): number[] {
  if (from === undefined || from === null) return [];
  if (!Array.isArray(from) || from.length > MOST_DASHES) throw new Wrong();
  return from.map((one) => number(one, 0, FAR));
}

function look(from: unknown, colors: Colors): Look {
  if (!isThing(from)) throw new Wrong();
  return {
    fill: paint(from.fill, colors),
    stroke: paint(from.stroke, colors),
    width: optional(from.width, 0, WIDEST_LINE, 1),
    alpha: optional(from.alpha, 0, 1, 1),
    glow: optional(from.glow, 0, WIDEST_GLOW, 0),
    // On a line it only says that its ends are round, which they are.
    round: typeof from.round === "boolean" ? 0 : optional(from.round, 0, FAR, 0),
    dash: dashes(from.dash),
    phase: optional(from.phase, -1e9, 1e9, 0),
    turn: optional(from.turn, -1e9, 1e9, 0),
    isClosed: Boolean(from.close),
    isFlipped: Boolean(from.flip),
  };
}

/** Reads an answer. A mark that is wrong isn't drawn, and neither is anything past a limit. */
export function readMarks(
  answer: string,
  { colors, cards, size }: { colors: Colors; cards: CardTold[]; size: Size },
): Marks {
  const read: Marks = { marks: [], cost: 0, isWrong: false, isOver: false };
  let all: unknown;
  try {
    [all, read.isOver] = JSON.parse(answer);
  } catch {
    all = undefined;
  }
  if (!Array.isArray(all)) return { ...read, isWrong: true };
  read.isOver = Boolean(read.isOver) || all.length > MOST_MARKS;
  let [points, deep] = [0, 0];

  const one = (from: unknown): Mark | undefined => {
    if (!Array.isArray(from)) throw new Wrong();
    const [is, at, more, name] = from;
    if (is === "out") return deep > 0 ? { is } : undefined;
    if (is === "in") {
      if (deep >= DEEPEST) throw new Wrong();
      const round = cards.find(({ id }) => id === more)?.round ?? 0;
      return { is, at: numbers(at, 4), round };
    }
    const isLine = LINES.includes(is);
    if (!isLine && !Object.hasOwn(SHAPES, is)) throw new Wrong();
    if (isLine && (!Array.isArray(at) || at.length % 2 === 1)) throw new Wrong();
    if (isLine) points += at.length / 2;
    if (points > MOST_POINTS) return undefined;
    const places = numbers(at, isLine ? at.length : SHAPES[is as keyof typeof SHAPES]);
    const drawn = look(more, colors);
    return is === "image" ? { is, at: places, look: drawn, name: text(name) } : { is, at: places, look: drawn };
  };
  for (const from of all.slice(0, MOST_MARKS)) {
    try {
      const mark = one(from);
      if (mark) read.cost += costOf(mark, size);
      if (read.cost > MOST_COST || points > MOST_POINTS) {
        read.isOver = true;
        break;
      }
      if (!mark) continue;
      deep += Number(mark.is === "in") - Number(mark.is === "out");
      read.marks.push(mark);
    } catch (error) {
      if (!(error instanceof Wrong)) throw error;
      read.isWrong = true;
      // What was to be kept inside a card isn't drawn all over the page instead.
      if (Array.isArray(from) && from[0] === "in") break;
    }
  }
  return read;
}

/** Colours by name, as a theme has them: accent, accent/40 for less of it, or #5aa9ff. */
export function colorsOf(palette: Record<string, string>): Colors {
  const known = new Map<string, Rgba | undefined>();
  const read = (name: string): Rgba | undefined => {
    const [, base, share = "100"] = /^([^/]*)(?:\/(\d{1,3}))?$/.exec(name) ?? [];
    if (base === undefined) return undefined;
    const written = Object.hasOwn(palette, base) ? palette[base] : base;
    const digits = /^#([0-9a-f]{6})$/i.exec(written)?.[1];
    if (!digits) return undefined;
    const all = Number.parseInt(digits, 16);
    return [all >> 16, (all >> 8) & 255, all & 255, Math.min(Number(share), 100) / 100];
  };
  return (name) => {
    if (!known.has(name)) {
      // An effect can make up names without end.
      if (known.size > 500) known.clear();
      known.set(name, read(name));
    }
    return known.get(name);
  };
}
