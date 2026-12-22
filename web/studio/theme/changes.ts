// What the user changed in a theme. It is a file of its own, so the theme can be updated, and it is on every screen that wears the theme.
import { recolored } from "../../engine/theme/whole.ts";
import type {
  Box,
  ColorSource,
  Colors,
  EffectChanges,
  OwnEffect,
  Style,
  TextStyle,
  Theme,
  ThemeChanges,
} from "../../formats/types.ts";
import type { Change } from "../files/document.ts";
import { orNone, put } from "../files/fields.ts";
import { ROLES } from "../form/color.tsx";
import { inWords } from "../form/words.ts";
import { paletteOf } from "./choice.ts";

type Changes = Change<ThemeChanges>;

export const noChanges = (theme: string): ThemeChanges => ({ format: 1, theme });

/** Every one of them away. It is one step, so it can be taken back. */
export const dropAll: Changes = ({ theme }) => noChanges(theme);

/** What the colours of this palette are kept under: the standard one has no name there. */
export const keyOf = (theme: Theme, palette: string | undefined) => paletteOf(theme, palette)?.id ?? "";

/** `by[key]` with a field changed, and without it when nothing is in it any more. */
function within<T extends object>(by: Record<string, T> | undefined, key: string, change: (one: T) => T) {
  return orNone(put({ ...by }, key, orNone(change(by?.[key] ?? ({} as T)))));
}

export const setColor =
  (palette: string, role: string, color: ColorSource | undefined): Changes =>
  (doc) =>
    put(
      doc,
      "colors",
      within<Colors>(doc.colors, palette, (colors) => put(colors, role, color)),
    );

export type Fields = { box: Box; text: TextStyle };
export const setStyle =
  <K extends keyof Fields, F extends keyof Fields[K]>(part: string, of: K, field: F, value?: Fields[K][F]): Changes =>
  (doc) => {
    const change = (style: Style): Style =>
      put(style, of, orNone(put((style[of] ?? {}) as Fields[K], field, value)) as Style[K]);
    return put(doc, "styles", within<Style>(doc.styles, part, change));
  };

/** The generated type counts them out, up to as many as there can be. */
type Off = EffectChanges["off"];
/** `all`: every effect the theme has, for when all of them were off in one word. */
export const setEffect =
  (name: string, isOn: boolean, all: readonly string[]): Changes =>
  (doc) => {
    const off = doc.effects?.off === "all" ? all : (doc.effects?.off ?? []);
    const next = [...off.filter((one) => one !== name), ...(isOn ? [] : [name])];
    return put(doc, "effects", next.length > 0 ? { off: next as Off } : undefined);
  };

export const setOrnament =
  (name: string, isShown: boolean): Changes =>
  (doc) => {
    const next = [...(doc.hide ?? []).filter((one) => one !== name), ...(isShown ? [] : [name])];
    return put(doc, "hide", next.length > 0 ? next : undefined);
  };

/** The effects of a theme by name: those that come with Sidegrid, and its own. */
export function effectsOf({ effects = {} }: Theme): string[] {
  const { own, ...ready } = effects;
  return [...Object.keys(ready), ...((own ?? []) as OwnEffect[]).map(({ name }) => name)];
}

/** The names of all ornaments, wherever in the theme they are. */
function ornamentsIn(value: unknown, found = new Set<string>()): Set<string> {
  if (typeof value !== "object" || value === null) return found;
  for (const [key, inside] of Object.entries(value)) {
    if (key === "decor" && Array.isArray(inside))
      for (const one of inside) if (typeof one?.name === "string") found.add(one.name);
    ornamentsIn(inside, found);
  }
  return found;
}

/** A change that uses something the theme no longer has. It is kept, and holds again when the theme has that back. */
export interface Waits {
  /** What it was for, such as `the colour “Brass”`. */
  what: string;
  drop: Changes;
}

const quoted = (id: string) => `“${ROLES[id as keyof typeof ROLES] ?? inWords(id.replace(/^my-/, ""))}”`;

export function waitsIn(changes: ThemeChanges, theme: Theme): Waits[] {
  const { colors = {}, palettes = [], boxes = {}, fonts = [] } = theme;
  const known = new Set(["screen", ...Object.keys(ROLES), ...Object.keys(colors)]);
  for (const palette of palettes) for (const name of Object.keys(palette.colors ?? {})) known.add(name);
  const [effects, ornaments] = [effectsOf(theme), ornamentsIn(theme)];

  const ofColors = Object.entries(changes.colors ?? {}).flatMap(([id, mine]): Waits[] => {
    const palette = paletteOf(theme, id);
    if (id !== "" && !palette) {
      const drop: Changes = (doc) => put(doc, "colors", orNone(put({ ...doc.colors }, id, undefined)));
      return [{ what: `the colours of the palette ${quoted(id)}`, drop }];
    }
    const { lost } = recolored({ ...colors, ...palette?.colors }, mine);
    const gone = Object.keys(mine).filter((name) => !known.has(name) || lost.includes(name));
    return gone.map((name) => ({ what: `the colour ${quoted(name)}`, drop: setColor(id, name, undefined) }));
  });
  const ofBoxes = Object.keys(changes.boxes ?? {}).flatMap((name): Waits[] => {
    if (Object.hasOwn(boxes, name)) return [];
    const drop: Changes = (doc) => put(doc, "boxes", orNone(put({ ...doc.boxes }, name, undefined)));
    return [{ what: `the box ${quoted(name)}`, drop }];
  });
  const ofFonts = Object.entries(changes.styles ?? {}).flatMap(([part, { text }]): Waits[] => {
    const font = text?.font;
    // One of the user's own is in the library, whatever the theme has.
    const isOwn = font === undefined || font.startsWith("mine/") || ["body", "mono"].includes(font);
    if (isOwn || fonts.some(({ name }) => name === font)) return [];
    return [{ what: `the font ${quoted(font)}`, drop: setStyle(part, "text", "font", undefined) }];
  });
  const off = changes.effects?.off ?? [];
  const ofEffects = (off === "all" ? [] : off).flatMap((name): Waits[] =>
    effects.includes(name) ? [] : [{ what: `the effect “${name}”`, drop: setEffect(name, true, effects) }],
  );
  const ofOrnaments = (changes.hide ?? []).flatMap((id): Waits[] => {
    const name = id.slice(id.lastIndexOf("/") + 1);
    return ornaments.has(name) ? [] : [{ what: `the ornament ${quoted(name)}`, drop: setOrnament(id, true) }];
  });
  return [...ofColors, ...ofBoxes, ...ofFonts, ...ofEffects, ...ofOrnaments];
}

/** All of these away, and nothing else. */
export const dropWaiting =
  (waits: Waits[]): Changes =>
  (doc) =>
    waits.reduce((now, { drop }) => drop(now) ?? now, doc);

/** How much was changed, as a number to show. */
export function countOf({
  colors = {},
  boxes = {},
  styles = {},
  elements = {},
  effects,
  hide = [],
  font,
}: ThemeChanges) {
  const fields = (all: object) => Object.values(all).reduce((sum, one) => sum + Object.keys(one ?? {}).length, 0);
  const off = effects?.off === "all" ? 1 : (effects?.off?.length ?? 0);
  const ofStyles = Object.values(styles).reduce((sum, style) => sum + fields(style), 0);
  return fields(colors) + fields(boxes) + ofStyles + fields(elements) + off + hide.length + (font ? 1 : 0);
}
