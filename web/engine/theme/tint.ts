// A colour from the data on a tile, such as that of a cover: the tile takes some of it, and what is drawn on it takes it whole. What can
// be read there is decided as it is for a theme's own colours.
import type { Look } from "../values/readers";
import { isDrawn, type Rules } from "./box";
import { luminance, mix, readable as moved, type Palette, readOnAll, writtenIn } from "./colors";
import { behind, plainOf } from "./paint";
import { type Grounds, readable } from "./sheet";
import { behindCards, type Whole } from "./whole";

/** What a reader asks for that looks at `data-tint`, to run again when a tile has another. */
export const TINTED = "tint";

/** How much of it a surface takes, and a colour that surfaces are made of, in parts of the whole. */
const [SURFACE, ROLES] = [0.3, { card: 0.3, track: 0.3, line: 0.4 }];

/** The colour a value stands for: one from the data, or by its number one of the theme's six. */
export function tintOf(palette: Palette, tint: unknown): string | undefined {
  const found = typeof tint === "number" ? palette[`series-${tint}`] : tint;
  return typeof found === "string" ? writtenIn({ tint: found }).tint : undefined;
}

const palettes = new WeakMap<Palette, Map<string, Palette>>();
/** The colours where an element stands: with the one that a tile round it took, for what is made into a picture. The same object each time. */
export function tintedBy(node: Element, look: Look, palette: Palette): Palette {
  look.own(TINTED);
  const said = node.closest("[data-tint]")?.getAttribute("data-tint");
  const lit = said && tintOf(palette, /^\d$/.test(said) ? Number(said) : said);
  if (!lit) return palette;
  const all = palettes.get(palette) ?? new Map<string, Palette>();
  palettes.set(palette, all);
  const found = all.get(lit) ?? { ...palette, lit };
  all.set(lit, found);
  return found;
}

/**
 * What a text can stand on inside a card, in the states in which it keeps a colour from the data. One that means something else is in a
 * colour of its own, and its text is as the theme has it: see text.css.
 */
const SURFACES = { tile: ["tile", "tile:info"], row: ["row", "row:odd"], block: ["block"] };
/** Where a text can have a colour from the data, by the property that has it there. */
export const INKS = ["card", ...Object.keys(SURFACES), "chip"].flatMap((place) =>
  ["", "-warning", "-danger"].map((alarm) => `--ink-${place}${alarm}`),
);

/** The contrast such a text gets: a little more than the 4.5 it needs, as a gradient under it is drawn between the colours that were looked at. */
const INKED = 4.6;

/** A colour from the data for a text, as it can be read wherever it can stand on this card, also in its alarms. Undefined for no colour. */
export function inked(whole: Whole, palette: Palette, tint: unknown, grounds: Grounds): Rules | undefined {
  const color = tintOf(palette, tint);
  if (!color) return undefined;
  const on = (under: string[]) => readOnAll({ text: color }, under, INKED).text ?? color;
  const over = (part: string, under: string[]) => behind(whole.styles.get(part)?.box?.fill, under, palette);
  const inks = Object.entries(grounds).flatMap(([state, card]) => {
    const surfaces = Object.entries(SURFACES).map(([place, parts]) => ({
      place,
      under: parts.flatMap((part) => over(part, card)),
    }));
    const chip = [card, ...surfaces.map(({ under }) => under)].flatMap((under) => over("chip", under));
    const all = [{ place: "card", under: card }, ...surfaces, { place: "chip", under: chip }];
    const alarm = state === "card" ? "" : `-${state}`;
    return all.map(({ place, under }) => [`--ink-${place}${alarm}`, on([...new Set(under)])]);
  });
  return Object.fromEntries(inks);
}

/**
 * What a tile has on itself then, or elements without a surface of their own (`isTile` false). `over` is what they stand on where a picture
 * lies on the card. Undefined for what is no colour.
 */
export function tinted(
  whole: Whole,
  palette: Palette,
  tint: unknown,
  isTile: boolean,
  over?: string[],
): Rules | undefined {
  const color = tintOf(palette, tint);
  if (!color) return undefined;
  // Text stands on the accent too, in the ink of the theme.
  const strong = moved(color, palette.ink, 4.5, luminance(palette.ink) > 0.18 ? "#000000" : "#ffffff");
  const own: Palette = { lit: color, accent: strong, on: strong };
  for (const [role, by] of Object.entries(ROLES)) own[role] = mix(palette[role], color, by);
  const all = { ...palette, ...own };
  const box = (isTile && whole.styles.get("tile")?.box) || {};
  const card = over ?? behind(whole.styles.get("card")?.box?.fill, behindCards(whole), palette);
  const under = behind(box.fill, card, all);
  // One that is a single colour is mixed with it. In a gradient and in a drawn shape are the colours above.
  const isPlain = plainOf(box.fill) !== undefined && ![box.fill].flat().some((layer) => typeof layer === "object");
  const surface = isTile && isPlain && !isDrawn(box) ? mix(under[0], color, SURFACE) : undefined;
  return {
    ...Object.fromEntries(Object.entries(own).map(([role, value]) => [`--own-${role}`, value])),
    ...readable(all, surface ? [surface] : under),
    ...(surface && { "background-color": surface }),
    // Else it is the one that was worked out for the whole page.
    "--shape-level": "var(--shape-lit)",
  };
}
