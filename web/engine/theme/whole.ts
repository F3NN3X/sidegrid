// Everything that says how a page looks, worked out into one plain object: Classic, the theme over it, what the user changed in that, and
// the palette. What the page doesn't know stays as Classic has it, and is said.
import type {
  Box,
  Colors,
  EffectChanges,
  Effects,
  ElementStyles,
  Fill,
  Motion,
  Style,
  TextStyle,
  Theme,
  ThemeChanges,
  WireTheme,
} from "../../formats/types";
import { own } from "../own";
import { isDressed, isFine } from "./box";
import { luminance, type Palette, resolve, writtenIn } from "./colors";
import { behind, filling } from "./paint";
import { isFineText } from "./text";

export const PARTS = new Set(
  `screen card heading index title rule note icon number decimals unit digit ghost cue lamp avatar spectrum label text chip list row
  row-head time cell bar bar-fill button toggle fader tab divider cover art tile block now heat trend alert island`.split(
    /\s+/,
  ),
);
/** In this order one wins over those before it. */
export const STATES = "normal big dial icon odd up down ok info off on current missing warning danger pressed".split(
  " ",
);
/** States that say where something stands, or that nothing is the matter: what a theme says of the part itself holds in them too. */
export const QUIET = new Set(["normal", "big", "dial", "icon", "odd"]);

/** Something a theme has that is drawn in a plain way, or not at all. */
export interface Odd {
  /** The style, such as card or row:current; or the element, or motion or effects. */
  of: string;
  what: string;
}

export interface Whole {
  colors: Colors;
  palette: Palette;
  /** By part, or part:state, with the states in the order of STATES. No box starts from another any more. */
  styles: ReadonlyMap<string, Style>;
  background: { fill: Fill; drawing: string[] };
  /** How solid a card is at the least, in per cent. */
  least: number;
  elements: ElementStyles;
  icons: { width: number };
  motion: Motion;
  /** The drawings, icons and scripts of the theme, for who draws with them. */
  files: Pick<WireTheme, "drawings" | "icons" | "effects" | "images">;
  /** Its effects, what its options are for them, and which of them the user switched off. */
  effects?: { version: string; options: WireTheme["options"]; made: Effects; off: EffectChanges["off"] };
  odd: Odd[];
  /** What of the theme isn't as it says, in a sentence each. */
  said: string[];
}

export interface Given {
  classic: Theme;
  /** Undefined for Classic itself. */
  theme?: WireTheme;
  palette?: string;
  changes?: ThemeChanges;
  /** Without the glow on graphs. */
  isMatt?: boolean;
}

/** The four every theme has to have. */
const CORE = ["screen", "card", "text", "accent"];
/** Roles that are often the accent, written again as a colour. */
const LIKE_ACCENT = /^(lit|on|info|series-1|my-.*)$/;

/** Colours over others. Where one was the accent, it goes along with another accent. */
function along(under: Colors, over: Palette): Colors {
  const colors = { ...under, ...over };
  const was = under.accent;
  if (over.accent === undefined || typeof was !== "string" || !was.startsWith("#")) return colors;
  for (const [name, color] of Object.entries(under))
    if (LIKE_ACCENT.test(name) && !Object.hasOwn(over, name) && String(color).toLowerCase() === was.toLowerCase())
      colors[name] = over.accent;
  return colors;
}

/**
 * The colours of a card or of the user over those of a theme. One can be named that the theme leaves out, since that has a colour too. One
 * that names nobody's, or ends up at itself, is lost, and the one below stays: tests/cases/recolored.json holds the checker to the same.
 */
export function recolored(under: Colors, over: Colors): { colors: Colors; lost: string[] } {
  const isIn = (all: Palette) => (name: string) => Object.hasOwn(all, name);
  const pick = (names: string[], from: Palette) => Object.fromEntries(names.map((name) => [name, from[name]]));
  const names = Object.keys(over);
  const written = writtenIn({ ...under, ...over });
  const first = names.filter(isIn(written));
  const rest = names.filter((name) => !first.includes(name));
  const colors = along(under, pick(first, written));
  if (rest.length === 0) return { colors, lost: [] };
  const more = writtenIn({ ...resolve(colors), ...Object.fromEntries(rest.map((name) => [name, over[name]])) });
  const found = rest.filter(isIn(more));
  return {
    colors: along(under, { ...pick(first, written), ...pick(found, more) }),
    lost: rest.filter((name) => !found.includes(name)),
  };
}

function colorsOf({ classic, theme, palette: id, changes }: Given, said: string[]): Colors {
  const { colors, palettes, palette: standard } = theme?.theme ?? classic;
  const chosen = palettes?.find((one) => one.id === id);
  if (id && id !== standard && !chosen) said.push(`There is no palette "${id}", so it has its standard one.`);
  let raw: Colors = { ...colors, ...chosen?.colors };
  const known = writtenIn(raw);
  for (const name of CORE) {
    if (known[name]) continue;
    said.push(`The colour ${name} isn't known, so it is Classic's.`);
    raw = { ...raw, [name]: classic.colors[name] };
  }
  for (const name of Object.keys(raw))
    if (!known[name] && !CORE.includes(name)) said.push(`The colour ${name} isn't known.`);
  if (theme) {
    // What Classic has beside the roles is for its drawings, and those a theme leaves out are Classic's.
    const isLight = luminance(resolve(raw).card) > 0.3;
    const classics = { ...classic.colors, ...(isLight ? classic.palettes?.[0]?.colors : undefined) };
    raw = { ...Object.fromEntries(Object.entries(classics).filter(([name]) => name.startsWith("my-"))), ...raw };
  }
  const mine = own(changes?.colors, chosen ? chosen.id : "");
  if (!mine) return raw;
  const { colors: changed, lost } = recolored(raw, mine);
  for (const name of lost) said.push(`Your colour ${name} isn't known here, so it is as the theme has it.`);
  return changed;
}

/** The name of a style with its states in order. Undefined when the page knows no such part or state. */
function named(key: string): string | undefined {
  const [part, ...states] = key.split(":");
  if (!PARTS.has(part) || !states.every((state) => STATES.includes(state))) return undefined;
  return [part, ...states.sort((a, b) => STATES.indexOf(a) - STATES.indexOf(b))].join(":");
}

interface Layer {
  styles?: Record<string, Style>;
  boxes: Record<string, Box>;
  /** Says what is wrong with it. Undefined for Classic, which has nothing wrong. */
  say?: (line: string) => void;
}

const joined = <T extends object>(under: T | undefined, over: T | undefined): T | undefined =>
  under && over ? { ...under, ...over } : (over ?? under);

/** The fields of it that can be drawn. */
function fine<T extends Box | TextStyle>(
  given: T | undefined,
  key: string,
  is: (field: string) => boolean,
  say: Layer["say"],
): T | undefined {
  if (!given) return undefined;
  const entries = Object.entries(given).filter(([field]) => {
    if (is(field)) return true;
    say?.(`The ${field} of ${key} isn't known, so it is as Classic has it.`);
    return false;
  });
  return Object.fromEntries(entries) as T;
}

function read(layer: Layer, palette: Palette): Map<string, Style> {
  const { styles = {}, boxes, say } = layer;
  const found = new Map<string, Style>();
  const whole = (box: Box | undefined, key: string): Box | undefined => {
    if (!box) return undefined;
    const { use, ...rest } = box;
    const base = use === undefined ? undefined : own(boxes, use);
    if (use !== undefined && !base) say?.(`There is no box "${use}" for ${key}.`);
    const { use: _, ...all } = { ...base, ...rest };
    return fine(all, key, (field) => isFine(all, field, palette), say);
  };
  for (const [key, style] of Object.entries(styles)) {
    const name = named(key);
    if (!name) {
      say?.(`There is no part "${key}".`);
      continue;
    }
    const { box, text, vary } = style;
    found.set(name, {
      box: whole(box, key),
      text: fine(text, key, (field) => isFineText(text as TextStyle, field, palette), say),
      vary: vary?.map((one) => whole(one, key) ?? {}) as Style["vary"],
    });
  }
  return found;
}

const without = <T extends object>(from: T | undefined, fields: T | undefined): T | undefined =>
  from && fields
    ? (Object.fromEntries(Object.entries(from).filter(([field]) => !Object.hasOwn(fields, field))) as T)
    : from;

/** A layer over the others. What it says of a part itself holds in the quiet states of those below it too. */
function lay(all: Map<string, Style>, layer: Map<string, Style>) {
  for (const [name, { box, text }] of layer) {
    if (name.includes(":")) continue;
    for (const [key, under] of all) {
      const [part, ...states] = key.split(":");
      if (part !== name || states.length === 0 || !states.every((state) => QUIET.has(state))) continue;
      all.set(key, { ...under, box: without(under.box, box), text: without(under.text, text) });
    }
  }
  for (const [name, { box, text, vary }] of layer) {
    const under = all.get(name);
    all.set(name, { box: joined(under?.box, box), text: joined(under?.text, text), vary: vary ?? under?.vary });
  }
}

/** The same without the ornaments that somebody hid. */
function hidden(all: Map<string, Style>, hide: string[]) {
  const gone = new Set(hide);
  if (gone.size === 0) return;
  for (const [key, style] of all) {
    const [part] = key.split(":");
    const decor = style.box?.decor?.filter(({ name }) => !name || !gone.has(`${part}/${name}`));
    if (decor) all.set(key, { ...style, box: { ...style.box, decor } });
  }
}

const GRAPHS = new Set(["trend", "spectrum"]);
/** The same with graphs that don't glow. */
function matt(all: Map<string, Style>) {
  for (const [key, { box, text, ...style }] of all) {
    if (!GRAPHS.has(key.split(":")[0])) continue;
    const glow = { glow: null };
    all.set(key, { ...style, box: without<Box>(box, glow), text: without<TextStyle>(text, glow) });
  }
}

/** Elements a theme can say something of, and that aren't drawn yet, or not as it says. */
const LATER = ["avatar"];
/** What a theme says that isn't drawn yet. */
function* later(
  { elements, layouts = {}, motion = {}, effects = {} }: Partial<Theme>,
  drawings: WireTheme["drawings"],
): Generator<Odd> {
  const { cells, ghost } = elements?.number ?? {};
  for (const of of LATER) {
    if (Object.hasOwn(elements ?? {}, of)) yield { of, what: "look" };
    if (Object.hasOwn(drawings, of)) yield { of, what: "drawing" };
  }
  const all = Object.values(drawings);
  if (all.some((text) => text.includes('data-slot="unit"'))) yield { of: "gauge", what: "unit" };
  if (cells) yield { of: "number", what: "cells" };
  if (ghost) yield { of: "number", what: "ghost" };
  for (const what of Object.keys(layouts)) yield { of: "layouts", what };
  for (const [what, how] of Object.entries(motion))
    if (what !== "page" && how !== "none" && (typeof how !== "object" || how?.style !== "none"))
      yield { of: "motion", what };
  for (const what of Object.keys(effects)) yield { of: "effects", what };
}

/** What makes a text wider or narrower. A value never changes a size, so what it means changes none of these: they are left out. */
export const WIDENS = new Set(["font", "weight", "case", "spacing", "slant", "scale"]);
/** How bold a part is as long as nothing is the matter. */
export const plainWeight = (styles: ReadonlyMap<string, Style>, part: string) =>
  Number(styles.get(part)?.text?.weight ?? 500);
const widened = (styles: ReadonlyMap<string, Style>, [key, { text }]: [string, Style]): Odd[] => {
  const isQuiet = key
    .split(":")
    .slice(1)
    .every((state) => QUIET.has(state));
  // A bolder one is drawn so: see bolder in sheet.ts.
  const isBolder = Number(text?.weight) >= plainWeight(styles, key.split(":")[0]);
  const isPlain = (field: string) => WIDENS.has(field) && !(field === "weight" && isBolder);
  const fields = isQuiet ? [] : Object.keys(text ?? {}).filter(isPlain);
  return fields.map((what) => ({ of: key, what }));
};

const elementsOf = (...all: (ElementStyles | undefined)[]): ElementStyles => {
  const merged: Record<string, object> = {};
  for (const one of all)
    for (const [name, style] of Object.entries(one ?? {})) merged[name] = { ...merged[name], ...style };
  return merged;
};

export function wholeOf(given: Given): Whole {
  const { classic, theme, changes } = given;
  const said = [...(theme?.left ?? [])];
  const colors = colorsOf(given, said);
  const palette = resolve(colors);
  const say = (line: string) => void said.push(line);
  const styles = new Map<string, Style>();
  let boxes: Layer["boxes"] = classic.boxes ?? {};
  const above = new Set<string>();
  const put = (from: Pick<Theme, "styles" | "boxes"> | undefined, isClassic = false) => {
    if (!from) return;
    const added = Object.entries(from.boxes ?? {}).map(([name, box]) => [name, { ...own(boxes, name), ...box }]);
    boxes = { ...boxes, ...Object.fromEntries(added) };
    const layer = read({ styles: from.styles, boxes, say: isClassic ? undefined : say }, palette);
    lay(styles, layer);
    if (!isClassic) for (const key of layer.keys()) above.add(key);
  };
  put(classic, true);
  put(theme?.theme);
  put(changes);
  hidden(styles, changes?.hide ?? []);
  if (given.isMatt) matt(styles);

  const isAbove = ([of]: [string, Style]) => above.has(of);
  const odd: Odd[] = [...styles].filter(isAbove).flatMap((one) => widened(styles, one));
  // An icon is a drawing itself, and nothing can be drawn under it.
  for (const [of, { box }] of styles) if (/^icon\b/.test(of) && box && isDressed(box)) odd.push({ of, what: "box" });
  const elements = elementsOf(classic.elements, theme?.theme.elements, changes?.elements);
  const says = { ...theme?.theme, elements: elementsOf(theme?.theme.elements, changes?.elements) };
  odd.push(...later(says, theme?.drawings ?? {}));
  const { fill = "screen", drawing = [] } = theme?.theme.background ?? classic.background ?? {};
  const back = filling(fill, "own", palette);
  if (!back) say("The background isn't known, so it is the screen's colour.");
  const { drawings = {}, icons = {}, effects = {}, images = [], version = "", options = {} } = theme ?? {};
  const made = theme?.theme.effects;
  return {
    colors,
    palette,
    styles,
    least: theme?.theme.cards?.least ?? 0,
    background: { fill: back ? fill : "screen", drawing: [drawing].flat() },
    elements,
    icons: { width: theme?.theme.icons?.width ?? classic.icons?.width ?? 2 },
    motion: { ...classic.motion, ...theme?.theme.motion },
    files: { drawings, icons, effects, images },
    effects: made && { version, options, made, off: changes?.effects?.off },
    odd,
    said,
  };
}

/** The colours there are behind the cards. */
export const behindCards = ({ background, palette }: Whole) => behind(background.fill, [palette.screen], palette);
