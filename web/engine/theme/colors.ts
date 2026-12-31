// The colours of a theme as every role, and the ones that have to move to be read on a box. The same rules as
// crates/sidegrid-formats/src/contrast.rs: tests/cases/colors.json holds both to the same answers.
import type { ColorSource, Colors } from "../../formats/types";

export type Palette = Record<string, string>;
type Rgb = [number, number, number];

const NUDGED = ["text", "title", "label", "lit", "accent", "ok", "warning", "danger", "info", "dim"];
/** Roles that text is written in: the same, and the text on a strong colour. */
export const READ = [...NUDGED, "ink"];
/** The six lines of a graph, and how far each turns the accent's hue. */
const SERIES = [0, 45, -45, 110, 180, -100];
/** How far each step moves a colour toward black or white. */
const STEP = 0.04;

function parse(hex: string): Rgb | undefined {
  const digits = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex)?.[1];
  if (!digits) return undefined;
  const full = digits.length === 3 ? [...digits].map((c) => c + c).join("") : digits;
  const part = (i: number) => Number.parseInt(full.slice(i, i + 2), 16);
  return [part(0), part(2), part(4)];
}

const whole = (v: number) => Math.round(Math.min(Math.max(v, 0), 255));
const byte = (v: number) => whole(v).toString(16).padStart(2, "0");
export const hex = ([r, g, b]: readonly number[]) => `#${byte(r)}${byte(g)}${byte(b)}`;
const parsed = (color: string): Rgb => parse(color) ?? [0, 0, 0];

function mixed(x: Rgb, y: Rgb, by: number): Rgb {
  const at = (i: 0 | 1 | 2) => whole(x[i] + (y[i] - x[i]) * by);
  return [at(0), at(1), at(2)];
}
/** `by` of the way from `a` to `b`. */
export const mix = (a: string, b: string, by: number): string => hex(mixed(parsed(a), parsed(b), by));

/** How much light each value of a part gives. A theme asks for it thousands of times. */
const LIGHT = Array.from({ length: 256 }, (_, part) => {
  const v = part / 255;
  return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
});

const lightOf = ([r, g, b]: Rgb) => 0.2126 * LIGHT[r] + 0.7152 * LIGHT[g] + 0.0722 * LIGHT[b];
/** How much light a colour gives, from 0 to 1. */
export const luminance = (color: string): number => lightOf(parsed(color));

/** The contrast between two colours, from 1 to 21. */
export const contrast = (a: string, b: string): number => between(luminance(a), luminance(b));
const between = (x: number, y: number) => (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);

/** A colour with its hue turned by `degrees`. */
function turn(color: string, degrees: number): string {
  const [r, g, b] = parsed(color).map((v) => v / 255) as Rgb;
  const [high, low] = [Math.max(r, g, b), Math.min(r, g, b)];
  const [light, delta] = [(high + low) / 2, high - low];
  const saturation = delta === 0 ? 0 : delta / (1 - Math.abs(2 * light - 1));
  let angle = 0;
  if (delta !== 0) {
    if (high === r) angle = ((g - b) / delta) % 6;
    else angle = high === g ? (b - r) / delta + 2 : (r - g) / delta + 4;
  }
  angle = (angle * 60 + degrees + 360) % 360;
  const channel = (n: number) => {
    const k = (n + angle / 30) % 12;
    const wave = Math.min(Math.max(Math.min(k - 3, 9 - k), -1), 1);
    return 255 * (light - saturation * Math.min(light, 1 - light) * wave);
  };
  return hex([channel(0), channel(8), channel(4)]);
}

/** Moves a colour toward black or white until it can be read on `background`. */
export function readable(color: string, background: string, need: number, to: string): string {
  const [own, end, back] = [parsed(color), parsed(to), luminance(background)];
  let [now, by] = [own, 0];
  while (between(lightOf(now), back) < need && by < 1) {
    by += STEP;
    now = mixed(own, end, by);
  }
  return now === own ? color : hex(now);
}

/** The colour a name stands for: `#rrggbb`, another name, or a mix of two. Undefined when it is none, or points back at itself. */
function written(name: string, raw: Colors, done: Map<string, string | undefined>): string | undefined {
  if (done.has(name)) return done.get(name);
  // A circle ends here.
  done.set(name, undefined);
  const one = (text: string) => {
    const color = parse(text);
    return color ? hex(color) : written(text, raw, done);
  };
  const source: ColorSource | undefined = Object.hasOwn(raw, name) ? raw[name] : undefined;
  let found: string | undefined;
  if (typeof source === "string") found = one(source);
  else if (source && Number.isFinite(source.by)) {
    const [from, toward] = [one(source.from), one(source.toward)];
    found = from && toward && mix(from, toward, source.by / 100);
  }
  done.set(name, found);
  return found;
}

/** The colours that were written, without those that are none. */
export function writtenIn(raw: Colors): Palette {
  const done = new Map<string, string | undefined>();
  const c: Palette = {};
  for (const name of Object.keys(raw)) {
    const found = written(name, raw, done);
    if (found) c[name] = found;
  }
  return c;
}

/** Every role of what a theme wrote. What it left out is worked out from the four it has to have. */
export function resolve(raw: Colors): Palette {
  const c = writtenIn(raw);
  const { text, card, accent } = c;
  if (!text || !card || !accent || !c.screen)
    throw new Error("A theme needs the colours screen, card, text and accent.");
  const light = luminance(card) > 0.3;
  const rest: Palette = {
    title: text,
    label: mix(text, card, 0.3),
    line: mix(card, text, 0.2),
    lit: accent,
    on: accent,
    dim: mix(text, card, 0.45),
    off: mix(card, text, 0.3),
    track: mix(card, text, 0.14),
    info: accent,
    shadow: "#000000",
    ok: light ? "#1d7a46" : "#3ddc84",
    warning: light ? "#8f5a00" : "#ffc53d",
    danger: light ? "#b3261e" : "#ff6b5e",
    ink: luminance(accent) > 0.35 ? "#111111" : "#ffffff",
  };
  SERIES.forEach((degrees, i) => {
    rest[`series-${i + 1}`] = turn(accent, degrees);
  });
  return { ...rest, ...c };
}

export interface Nudge {
  role: string;
  was: string;
  now: string;
  had: number;
}

/** The roles whose text has to move to be read on a card, as the checker says it to who makes a theme. */
export function nudges(colors: Palette): Nudge[] {
  const to = luminance(colors.card) > 0.3 ? "#000000" : "#ffffff";
  return NUDGED.flatMap((role) => {
    const was = colors[role];
    const now = readable(was, colors.card, role === "dim" ? 3 : 4.5, to);
    return now === was ? [] : [{ role, was, now, had: Math.round(contrast(was, colors.card) * 100) / 100 }];
  });
}

/**
 * The text colours that have to move to be read on `background`, and where to. With a need of 3, shapes in the theme's own colour only
 * have to reach 1.4: the number is always written beside them.
 */
export function readOn(colors: Palette, background: string, need: number): Palette {
  const to = luminance(background) > 0.18 ? "#000000" : "#ffffff";
  const moved: Palette = {};
  for (const role of READ) {
    const own = colors[role];
    if (!own) continue;
    const isShape = need === 3 && (role === "lit" || role === "accent");
    const wanted = isShape ? 1.4 : role === "dim" ? Math.min(need, 3) : need;
    const now = readable(own, background, wanted, to);
    if (now !== own) moved[role] = now;
  }
  return moved;
}

/** The same for something that is several colours at once: what can be read on each of them, as far as there is such a colour. */
export function readOnAll(colors: Palette, backgrounds: string[], need: number): Palette {
  const moved: Palette = {};
  for (const background of backgrounds) Object.assign(moved, readOn({ ...colors, ...moved }, background, need));
  return moved;
}
