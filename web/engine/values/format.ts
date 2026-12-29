// A number or a time as people read it: its text and its unit. The base unit decides, unless a format is asked for.
// tests/cases/formats.json has what each comes out as.
import type { ValueFormat, WireUnits } from "../../formats/types";
import { timeIn } from "./zone";

export interface Way {
  /** A base unit, such as B/s, or another text that is only written behind the number. */
  unit?: string;
  type?: string;
  format?: ValueFormat;
  /** How many digits after the point, whatever the unit says. */
  decimals?: number;
  /** A speed over a network, which some want in bits. */
  network?: boolean;
}

/** How the user wants all of it written. With `zone` the times are those of another time zone. */
export type Units = WireUnits & { zone?: string };

/** The text and its unit, which is empty when there is none. */
export type Written = [text: string, unit: string];

/** Stands for what nobody knows. */
export const UNKNOWN = "–";

const STEPS = ["", "K", "M", "G", "T", "P"];
const DAY = 86_400;

const group = (digits: string) => digits.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
/** With its minus, unless nothing is left of it: -0.3 is 0 and not -0. */
const signed = (value: number, text: string) => (value < 0 && /[1-9]/.test(text) ? `-${text}` : text);
function fixed(value: number, decimals: number): string {
  const [whole, rest] = Math.abs(value).toFixed(decimals).split(".");
  return signed(value, rest === undefined ? group(whole) : `${group(whole)}.${rest}`);
}
/** Three digits are enough to read: 9.4, 94.1, 941. What rounds to 100 is 100. */
const short = (value: number) => (Math.abs(value) >= 99.95 ? 0 : 1);
const two = (value: number) => String(value).padStart(2, "0");

/** With a K, M or G in front of its unit. `least` is the smallest there is any use for. */
function scaled(value: number, by: 1000 | 1024, unit: string, least: number, decimals?: number): Written {
  let step = 0;
  let size = Math.abs(value);
  // From 1000 on, also when 1024 make one more: 1,010 MB is wider than 0.99 GB.
  while ((size >= 999.5 && step < STEPS.length - 1) || step < least) {
    size /= by;
    step++;
  }
  const text = fixed(size, decimals ?? (value === 0 || step === 0 ? 0 : short(size)));
  return [signed(value, text), STEPS[step] + unit];
}

/** How long something lasts, in its two largest parts: 3d 4h, 2h 5m, 12m, 40s. */
function duration(value: number): string {
  const seconds = Math.max(0, Math.round(value));
  const [d, h, m] = [Math.floor(seconds / DAY), Math.floor((seconds % DAY) / 3600), Math.floor((seconds % 3600) / 60)];
  if (d >= 10) return `${d}d`;
  if (d) return `${d}d ${h}h`;
  if (h) return `${h}h ${m}m`;
  return m ? `${m}m` : `${seconds}s`;
}

/** One part of a length of time, for a countdown with a box for each. */
function part(seconds: number, which: string): string {
  if (which === "d") return String(Math.floor(seconds / DAY));
  if (which === "h") return two(Math.floor((seconds % DAY) / 3600));
  return two(Math.floor(which === "m" ? (seconds % 3600) / 60 : seconds % 60));
}
/**
 * How far a moment is from now by the calendar: whole years, whole months after those, and whole days after those. The months are counted
 * from the moment, back from one to come: so each day until then is one less. A month from the 31st is the last day of a shorter one. By
 * the clock on the wall: the day the clock is changed is a day like any other.
 */
function apart(now: number, at: number): [years: number, months: number, days: number] {
  const [from, to] = [at, now].map((at) => {
    const on = new Date(at);
    return Date.UTC(on.getFullYear(), on.getMonth(), on.getDate(), on.getHours(), on.getMinutes(), on.getSeconds());
  });
  const [first, last] = [new Date(from), new Date(to)];
  const way = from > to ? -1 : 1;
  /** So many months from the moment, towards now. */
  const stepped = (months: number) => {
    const day = new Date(from);
    day.setUTCDate(1);
    day.setUTCMonth(day.getUTCMonth() + months * way);
    const longest = new Date(Date.UTC(day.getUTCFullYear(), day.getUTCMonth() + 1, 0)).getUTCDate();
    return day.setUTCDate(Math.min(first.getUTCDate(), longest));
  };
  const years = last.getUTCFullYear() - first.getUTCFullYear();
  let months = (years * 12 + last.getUTCMonth() - first.getUTCMonth()) * way;
  if ((to - stepped(months)) * way < 0) months--;
  const days = Math.floor(((to - stepped(months)) * way) / (DAY * 1000));
  return [Math.floor(months / 12), months % 12, days];
}
const APART = ["y", "mo", "md"];

/** How far they are apart in the two largest parts of the calendar: 2y 3mo, 3mo 12d. Less than a month is as any length of time. */
function calendar(now: number, at: number): string {
  const [years, months, days] = apart(now, at);
  if (years) return `${years}y ${months}mo`;
  return months ? `${months}mo ${days}d` : duration(Math.abs(now - at) / 1000);
}

const isPart = (format?: string) => format === "d" || format === "h" || format === "m" || format === "s";

const dates = new Map<string, Intl.DateTimeFormat>();
function dated(at: number, language: string, options: Intl.DateTimeFormatOptions): string {
  const key = `${language} ${Object.entries(options)}`;
  let one = dates.get(key);
  if (!one) {
    try {
      one = new Intl.DateTimeFormat(language, options);
    } catch {
      // Not a language this browser knows by that name.
      one = new Intl.DateTimeFormat("en-GB", options);
    }
    dates.set(key, one);
  }
  return one.format(at);
}

function clock(at: number, units: Units, seconds = false): string {
  const time = timeIn(at, units.zone ?? "");
  if (!time) return UNKNOWN;
  const [h, m, s] = time;
  const rest = `:${two(m)}${seconds ? `:${two(s)}` : ""}`;
  if (units.clock === "24") return two(h) + rest;
  return `${h % 12 || 12}${rest} ${h < 12 ? "AM" : "PM"}`;
}

/** A moment, in milliseconds since 1970. */
function time(at: number, format: ValueFormat | undefined, units: Units, now: number): string {
  // Further from 1970 than a date can be.
  if (Number.isNaN(new Date(at).getTime())) return UNKNOWN;
  if (isPart(format)) return part(Math.abs(at - now) / 1000, format as string);
  if (format && APART.includes(format)) return String(apart(now, at)[APART.indexOf(format)]);
  if (format === "calendar") return calendar(now, at);
  if (format === "ago") return duration((now - at) / 1000);
  if (format === "until") return duration((at - now) / 1000);
  // Of a zone that nobody knows there is no date either.
  if (units.zone && !timeIn(at, units.zone)) return UNKNOWN;
  const date = (options: Intl.DateTimeFormatOptions) =>
    dated(at, units.date, units.zone ? { ...options, timeZone: units.zone } : options);
  const day = () => date({ day: "numeric", month: "short" });
  switch (format) {
    case "day":
      return date({ weekday: "short" });
    case "weekday":
      return date({ weekday: "long" });
    case "letter":
      return date({ weekday: "narrow" });
    case "month":
      return date({ month: "long", year: "numeric" });
    case "date":
      return day();
    case "daynumber":
      return date({ day: "numeric", numberingSystem: "latn" }).replace(/\D/g, "");
    case "seconds":
      return clock(at, units, true);
    case "short":
      return Math.abs(now - at) < DAY * 1000 ? clock(at, units) : day();
    default:
      return clock(at, units);
  }
}

/** A length of time. What is over stands at 0. */
function seconds(value: number, format: ValueFormat | undefined): Written {
  const left = Math.max(value, 0);
  if (isPart(format)) return [part(left, format as string), ""];
  if (format === "time") {
    const [h, m, s] = [Math.floor(left / 3600), Math.floor((left % 3600) / 60), Math.floor(left % 60)];
    return [h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`, ""];
  }
  if (format === "hours") return [fixed(left / 3600, left < 1000 * 3600 ? 1 : 0), "h"];
  if (format === "days") {
    const days = Math.floor(left / DAY);
    return [fixed(days, 0), days === 1 ? "day" : "days"];
  }
  return [duration(left), ""];
}

const WIND = { "m/s": 1, "km/h": 3.6, mph: 2.236_936, kn: 1.943_844 };

const isInBits = (unit: string, units: WireUnits, isNetwork?: boolean) =>
  isNetwork === true && unit === "B/s" && units.network === "bit/s";

/** The number and its unit as the user wants them: °F for °C, and the wind and what goes over the network in what they chose. */
export function chosen(value: number, unit: string, units: WireUnits, isNetwork?: boolean): [number, string] {
  if (isInBits(unit, units, isNetwork)) return [value * 8, "bit/s"];
  if (unit === "°C" && units.temperature === "F") return [value * 1.8 + 32, "°F"];
  if (unit === "m/s") return [value * WIND[units.wind], units.wind];
  return [value, unit];
}

/** The other way round: what somebody typed in the unit they chose, in the value's own. */
export function unchosen(value: number, unit: string, units: WireUnits, isNetwork?: boolean): number {
  if (isInBits(unit, units, isNetwork)) return value / 8;
  if (unit === "°C" && units.temperature === "F") return (value - 32) / 1.8;
  return unit === "m/s" ? value / WIND[units.wind] : value;
}

function compact(value: number): Written {
  const size = Math.abs(value);
  const step = size >= 999.5e6 ? 3 : size >= 999.5e3 ? 2 : size >= 999.5 ? 1 : 0;
  const x = value / 1000 ** step;
  return [fixed(x, step && Math.abs(x) < 9.95 ? 1 : 0) + ["", "K", "M", "B"][step], ""];
}

/** The speed of a processor in GHz or MHz, and what is slower, such as a display, by less. */
function hertz(value: number, wanted: number | undefined): Written {
  const size = Math.abs(value);
  if (size >= 999.5e6) return [fixed(value / 1e9, wanted ?? 2), "GHz"];
  if (size >= 999.5e3) return [fixed(value / 1e6, wanted ?? 0), "MHz"];
  const [own, unit] = size >= 999.5 ? [value / 1000, "kHz"] : [value, "Hz"];
  return [fixed(own, wanted ?? (Number.isInteger(own) ? 0 : short(own))), unit];
}

/** A length in cm, m or km. */
function metres(value: number, wanted: number | undefined): Written {
  const size = Math.abs(value);
  const [own, unit] =
    size >= 999.5 ? [value / 1000, "km"] : size >= 0.9995 || size === 0 ? [value, "m"] : [value * 100, "cm"];
  return [fixed(own, wanted ?? (Number.isInteger(own) ? 0 : short(own))), unit];
}

/** A weight in g or kg. */
function grams(value: number, wanted: number | undefined): Written {
  const [own, unit] = Math.abs(value) >= 999.5 ? [value / 1000, "kg"] : [value, "g"];
  return [fixed(own, wanted ?? (Number.isInteger(own) ? 0 : short(own))), unit];
}

/** How many digits a format or a card asks for. */
function digits({ format, decimals }: Way): number | undefined {
  if (decimals !== undefined) return decimals;
  if (format === "int") return 0;
  return format && /^\d$/.test(format) ? Number(format) : undefined;
}

const WHOLE = new Set(["%", "°C", "°F", "W", "rpm", "bpm", "fps", "ppm", "lx"]);

export function format(value: number, way: Way, units: Units, now: number): Written {
  if (way.type === "time") return [time(value, way.format, units, now), ""];
  if (way.format === "compact") return compact(value);
  const wanted = digits(way);
  const [size, unit] = chosen(value, way.unit ?? "", units, way.network);
  if (way.format === "signed") {
    const text = fixed(size, way.decimals ?? 2);
    return [size > 0 && /[1-9]/.test(text) ? `+${text}` : text, unit];
  }
  switch (unit) {
    case "s":
      if (wanted === undefined) return seconds(value, way.format);
      break;
    case "usd":
      return [signed(size, `$${fixed(Math.abs(size), wanted ?? (Math.abs(size) >= 1000 ? 0 : 2))}`), ""];
    // A lone KB helps nobody.
    case "B":
      return scaled(size, 1000, "B", 2, wanted);
    case "iB":
      return scaled(size, 1024, "B", 2, wanted);
    case "B/s":
      return scaled(size, 1000, "B/s", 1, wanted);
    case "bit/s": {
      const [text, own] = scaled(size, 1000, "bps", 1, wanted);
      return [text, own.replace("K", "k")];
    }
    case "Wh": {
      const few = Math.abs(size) < 10 && !Number.isInteger(size) ? short(size) : undefined;
      const [text, own] = scaled(size, 1000, "Wh", 0, wanted ?? few);
      return [text, own.replace("K", "k")];
    }
    case "Hz":
      return hertz(size, wanted);
    case "m":
      return metres(size, wanted);
    case "g":
      return grams(size, wanted);
  }
  if (wanted !== undefined) return [fixed(size, wanted), unit];
  if (WHOLE.has(unit)) return [fixed(size, 0), unit];
  return [fixed(size, Number.isInteger(size) ? 0 : short(size)), unit];
}

/** A text with its unit behind it. */
export const joined = ([text, unit]: Written) => (unit ? `${text}${unit.startsWith("°") ? "" : " "}${unit}` : text);

/** The unit a number is typed in, and how many of the value's own go into one of it. */
export interface Measure {
  unit: string;
  times: number;
}

/** What is written before a unit for each thousand of it. */
const LARGE = ["K", "M", "G", "T", "P"];
const OWN: Readonly<Record<string, number>> = { cm: 0.01, km: 1000, kg: 1000, min: 60, h: 3600, days: 86_400 };
/** The least there is any use for typing it in, and what it is typed in when nobody has read it yet. */
const FROM: Readonly<Record<string, number>> = { B: 1e6, iB: 1024 ** 2, "B/s": 1e6, "bit/s": 1e6 };
const UNREAD: Readonly<Record<string, number>> = { B: 1e9, iB: 1024 ** 3 };

/** The unit this number of a value is read in, for typing another one: GB for 12,000,000,000 B, °F for those who chose that. */
export function measureOf(
  value: number | undefined,
  { unit = "", format: wanted, network }: Way,
  units: Units,
): Measure {
  const [size, base] = chosen(value ?? UNREAD[unit] ?? 0, unit, units, network);
  if (base === "usd") return { unit: "$", times: 1 };
  if (wanted === "compact") return { unit: "", times: 1 };
  if (base === "s") {
    const own = wanted === "days" ? "days" : wanted === "hours" || size >= 3600 ? "h" : size >= 60 ? "min" : "s";
    return { unit: own, times: OWN[own] ?? 1 };
  }
  const read = format(Math.max(Math.abs(size), FROM[base] ?? 0), { unit: base }, units, 0)[1];
  if (read === base || !(base in STEPPED)) return { unit: read, times: 1 };
  if (OWN[read]) return { unit: read, times: OWN[read] };
  return { unit: read, times: (base === "iB" ? 1024 : 1000) ** (LARGE.indexOf(read[0].toUpperCase()) + 1) };
}

/** Those whose number is written with a K, M or G before its unit, or in another length or weight. */
const STEPPED = { B: 1, iB: 1, "B/s": 1, "bit/s": 1, Wh: 1, Hz: 1, m: 1, g: 1 };

/** What is typed for a number of the value's own, and back. */
export const typedOf = (value: number, { unit = "", network }: Way, units: Units, { times }: Measure): number =>
  Number((chosen(value, unit, units, network)[0] / times).toFixed(3));
export const untypedOf = (typed: number, { unit = "", network }: Way, units: Units, { times }: Measure): number =>
  Number(unchosen(typed * times, unit, units, network).toFixed(6));
