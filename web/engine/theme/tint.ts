// A colour from the data on a tile, such as that of a cover: the tile takes some of it, and what is drawn on it takes it whole. What can
// be read there is decided as it is for a theme's own colours.
import type { Look } from "../values/readers";
import { isDrawn, type Rules } from "./box";
import { luminance, mix, readable as moved, type Palette, readOnAll, writtenIn } from "./colors";
import { behind, plainOf } from "./paint";
import { readable } from "./sheet";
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

/** A colour from the data for a text, as it can be read on this card, and on a tile there. Undefined for what is no colour. */
export function inked(whole: Whole, palette: Palette, tint: unknown, card: string[]) {
  const color = tintOf(palette, tint);
  if (!color) return undefined;
  const on = (grounds: string[]) => readOnAll({ text: color }, grounds, 4.5).text ?? color;
  // One that means something else is in a colour of its own, and its text is as the theme has it: see text.css.
  const tiles = ["tile", "tile:info"].flatMap((key) => behind(whole.styles.get(key)?.box?.fill, card, palette));
  return { card: on(card), tile: on(tiles) };
}

/** What a tile has on itself then, or elements without a surface of their own (`isTile` false). Undefined for what is no colour. */
export function tinted(whole: Whole, palette: Palette, tint: unknown, isTile: boolean): Rules | undefined {
  const color = tintOf(palette, tint);
  if (!color) return undefined;
  // Text stands on the accent too, in the ink of the theme.
  const strong = moved(color, palette.ink, 4.5, luminance(palette.ink) > 0.18 ? "#000000" : "#ffffff");
  const own: Palette = { lit: color, accent: strong, on: strong };
  for (const [role, by] of Object.entries(ROLES)) own[role] = mix(palette[role], color, by);
  const all = { ...palette, ...own };
  const box = (isTile && whole.styles.get("tile")?.box) || {};
  const card = behind(whole.styles.get("card")?.box?.fill, behindCards(whole), palette);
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
