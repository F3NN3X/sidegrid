// A value ready to draw: its text, how full it is, and what it means. Pure.
import levels from "../../../builtin/levels.json";
import type { ElementLevels, Levels, StateWord, Value, ValueChange } from "../../formats/types";
import { own } from "../own";
import { format, UNKNOWN, type Units, type Way, type Written } from "./format";

/** What is known of a value: as its source says it, with a unit Sidegrid doesn't know as `suffix`. */
export type Info = Partial<Omit<Value, "unit">> & { unit?: string; suffix?: string };

/** How a value is read here, where that differs from what the value itself says. */
export type Differs = Pick<Value, "min" | "max" | "format" | "unit"> & { levels?: ElementLevels };

export interface Reading {
  value: unknown;
  text: string;
  unit: string;
  /** From 0 to 1, on the way from its lowest to its highest. */
  share: number;
  /** What it means, for the theme: normal, missing, or a word for a state. Empty: worth a look. */
  state: "" | "normal" | "missing" | StateWord;
  /** The role its shapes are drawn in. */
  role: string;
}

export const MISSING: Reading = { value: null, text: UNKNOWN, unit: "", share: 0, state: "missing", role: "dim" };

type Bounds = Exclude<Levels, string>;
const NAMED = levels as Record<string, Bounds>;
/** These two are about the share of the scale: 6 GB of 32 GB is 19 %. */
export const SHARES = ["load", "full"];

/** The highest level a number has reached. Empty: none. `full` is how many per cent of its scale it is, where that is known. */
function level(shown: number, full: number | undefined, how: Manner): "" | "lit" | "warning" | "danger" {
  // Those that are the names of values are numbers by now (startsOf).
  const wanted = how.card.levels ?? (how.levels as Levels | undefined);
  const bounds = typeof wanted === "string" ? own(NAMED, wanted) : wanted;
  if (!bounds) return "";
  // What the card says is about the number it shows, and the rest about the one its source has.
  const number = how.card.levels ? shown : shown / (how.times || 1);
  const at = typeof wanted === "string" && SHARES.includes(wanted) ? full : number;
  if (at === undefined) return "";
  const has = (start: number | undefined) => start !== undefined && (bounds.low ? at <= start : at >= start);
  return (["danger", "warning", "lit"] as const).find((name) => has(bounds[name])) ?? "";
}

/** The next round number, so a scale that follows its readings doesn't move with each of them. */
export function round(value: number): number {
  if (!(value > 0)) return 1;
  const ten = 10 ** Math.floor(Math.log10(value));
  return ([1, 1.5, 2, 3, 4, 5, 6, 8].find((k) => k * ten >= value) ?? 10) * ten;
}

export interface Scale {
  low: number;
  high: number;
}

/** A scale about what was read, with 0 in it, when nobody says where it ends. */
export function about(least: number, most: number): Scale {
  const low = least < 0 ? -round(least * -1.05) : 0;
  return { low, high: most > 0 || low === 0 ? round(most * 1.05) : 0 };
}

/** Everything about how one value is read, in one: what its source says, then the element, then the card. */
export interface Manner {
  way: Way;
  info: Info;
  /** The ends and the levels as the source and the widget have them: of the number before `times`. */
  min: Value["min"];
  max: Value["max"];
  /** What it goes in, of that number too. */
  step: Value["step"];
  levels?: ElementLevels;
  times: number;
  /** What the card says of them: of the number it shows. */
  card: Pick<ValueChange, "min" | "max" | "levels">;
}

/** Ways to write a value that only a moment has. */
const OF_TIMES = [
  "ago",
  "until",
  "clock",
  "seconds",
  "short",
  "day",
  "daynumber",
  "weekday",
  "letter",
  "date",
  "month",
  "calendar",
];

/** Of a value that has only just come, and that nobody has said anything of yet: asked for as a date it is none but a moment. */
export const undescribed = ({ format }: Differs): Info => (OF_TIMES.includes(format ?? "") ? { type: "time" } : {});

export function manner(info: Info, differs: Differs = {}, change: ValueChange = {}): Manner {
  const unit = change.unit ?? differs.unit ?? info.unit ?? info.suffix;
  const max = differs.max ?? info.max;
  // Per cent go to 100 when nobody says anything else.
  const isShare = unit === "%" && max === undefined;
  const { min, levels, times = 1 } = change;
  return {
    way: {
      unit,
      type: info.type,
      format: differs.format ?? info.format,
      decimals: change.decimals,
      ...(info.network && { network: true }),
    },
    info,
    min: differs.min ?? info.min,
    max: isShare && change.unit === undefined ? 100 : max,
    step: info.step,
    levels: differs.levels ?? info.levels,
    times,
    card: { min, max: change.max ?? (isShare && change.unit !== undefined ? 100 : undefined), levels },
  };
}

/** The levels there are, from the lowest on. */
export const STARTS = ["lit", "warning", "danger"] as const;

/** The same with a number for each level that has the name of a value, such as set.hot. One that nobody knows is none. */
export function startsOf(how: Manner, get: (name: string) => unknown): Manner {
  const { levels } = how;
  if (typeof levels !== "object" || !STARTS.some((key) => typeof levels[key] === "string")) return how;
  const all = STARTS.flatMap((key) => {
    const start = levels[key];
    const found = typeof start === "string" ? get(start) : start;
    return typeof found === "number" ? [[key, found]] : [];
  });
  return { ...how, levels: { ...Object.fromEntries(all), ...(levels.low && { low: true }) } };
}

/** One end of a scale as the number that is shown, where it is known. */
function endOf(bound: Value["min"], times: number, get: (name: string) => unknown): number | undefined {
  const found = typeof bound === "string" && bound !== "auto" ? get(bound) : bound;
  return typeof found === "number" ? found * times : undefined;
}

/** The ends of the scale of the number that is shown, where they are known. `get` gives a value by its name. */
export function endsOf(how: Manner, get: (name: string) => unknown): Partial<Scale> {
  const end = (bound: Value["min"]) => endOf(bound, how.times, get);
  const [first, last] = [end(how.min), end(how.max)];
  // Turned round by a number below 0, the lowest is the highest.
  const [low, high] = how.times < 0 ? [last, first] : [first, last];
  return { low: how.card.min ?? low, high: how.card.max ?? high };
}

/** What the number that is shown goes in, as its source has it. */
export interface Steps {
  step: number;
  /** The lowest and the highest of the source's own, whatever the widget shows of it. The steps are counted from the first. */
  from?: number;
  to?: number;
}

/** The steps, where the source says one: above 0, or nothing. `get` gives a value by its name. */
export function stepsOf({ step, times, info }: Manner, get: (name: string) => unknown): Steps | undefined {
  const found = typeof step === "string" ? get(step) : step;
  const own = typeof found === "number" ? Math.abs(found * times) : 0;
  if (!(own > 0 && Number.isFinite(own))) return undefined;
  return { step: own, from: endOf(info.min, times, get), to: endOf(info.max, times, get) };
}

/** The role of a colour for each word of a state: which way something went has no colour of its own. */
export const roleOf = (word: StateWord) => (word === "up" ? "ok" : word === "down" ? "danger" : word);

function ofWord(value: unknown, info: Info): Reading {
  const word = String(value);
  const state = own(info.states, word);
  const spoken = value === true ? "On" : value === false ? "Off" : word;
  return {
    value,
    text: own(info.map, word) ?? spoken,
    unit: "",
    share: value === true ? 1 : 0,
    state: state ?? "normal",
    role: state && state !== "current" ? roleOf(state) : "lit",
  };
}

/**
 * `ends` is where the value's ends are, `around` a scale about what was read for those nobody knows, and `now` the time for what is told
 * as how long ago.
 */
export function reading(
  value: unknown,
  how: Manner,
  { ends, around }: { ends: Partial<Scale>; around: Scale },
  units: Units,
  now: number,
): Reading {
  if (value === undefined || value === null || value === "") return MISSING;
  if (typeof value !== "number") return ofWord(value, how.info);
  const shown = value * how.times;
  if (!Number.isFinite(shown)) return MISSING;
  const [text, unit] = format(shown, how.way, units, now);
  const { low, high } = { low: ends.low ?? around.low, high: ends.high ?? around.high };
  const share = high > low ? Math.min(Math.max((shown - low) / (high - low), 0), 1) : 0;
  // A scale that follows the readings says nothing of how full something is. Per cent do by themselves.
  const full = ends.high !== undefined ? share * 100 : how.way.unit === "%" ? shown : undefined;
  const reached = level(shown, full, how);
  const state = reached === "" ? "normal" : reached === "lit" ? "" : reached;
  return { value: shown, text, unit, share, state, role: reached || "lit" };
}

/** A number of the size each unit often has, for how wide it can become when nobody says what its highest is. */
const WIDE: Record<string, number> = {
  "B/s": 88.8e6,
  "bit/s": 88.8e6,
  B: 88.8e9,
  iB: 88.8e9,
  Hz: 8.88e9,
  s: 86_340,
  usd: 88_888,
  rpm: 8888,
  "%": 100,
};

/**
 * The widest a value gets, as text: numbers have their places kept, so a value that changes never moves or resizes anything. Digits are
 * all as wide as a 0.
 */
export function widest(now: Reading, how: Manner, high: number | undefined, units: Units): Written {
  if (now.value !== null && typeof now.value !== "number") {
    const words = Object.values(how.info.map ?? {});
    return [words.reduce((a, b) => (b.length > a.length ? b : a), now.text), ""];
  }
  const guess =
    how.way.type === "time" ? new Date(2026, 8, 30, 22, 58, 58).getTime() : (own(WIDE, how.way.unit ?? "") ?? 888.8);
  const most = format(high ?? guess, how.way, units, guess);
  // Without a highest, there is room for one digit more than is shown.
  const shown = high === undefined && how.way.type !== "time" ? `0${now.text}` : now.text;
  const [text, unit] = shown.length + now.unit.length > most[0].length + most[1].length ? [shown, now.unit] : most;
  return [text.replace(/\d/g, "0"), unit];
}
