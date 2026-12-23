// How an island looks that isn't quite as its theme has it: its colours, how solid it is, its line, its shadow and its letters. As a box of
// the format, so that a theme's own shape keeps it too.
import { type CSSProperties, useEffect, useState } from "react";
import type { Box, Island } from "../../../formats/types";
import { own } from "../../own";
import type { Source } from "../../source";
import { boxRules, isDrawn } from "../../theme/box";
import { contrast, mix, type Palette } from "../../theme/colors";
import { wear } from "../../theme/fonts";
import { behind } from "../../theme/paint";
import { LIKE, readable } from "../../theme/sheet";
import type { Outfit } from "../../theme/wardrobe";

/** What it has when the theme gives it no shadow. It lies on cards that can be as dark as it is. */
const SHADOW = { y: 3, blur: 14, color: "shadow/60" };
/** How much what is behind is blurred, and how far light reaches, in px. */
const [BLUR, GLOW] = [14, 16];
/** How much of the text's colour a thin line has. */
const THIN = 0.35;
/** The roles that are text, and no level of anything. */
const WORDS = ["text", "title", "label", "ink", "dim"];

const hexOf = (color: string, palette: Palette) => (color.startsWith("#") ? color : own(palette, color));

/** The colours somebody chose. Undefined: the theme's, also where it has no such colour. */
function chosen({ colors = "theme" }: Island, palette: Palette): [back: string, text: string] | undefined {
  if (colors === "theme") return undefined;
  if (colors === "black") return ["#000000", "#ffffff"];
  const [back, text] = [hexOf(colors.back, palette), hexOf(colors.text, palette)];
  return back && text ? [back, text] : undefined;
}

const camel = (name: string) =>
  name.startsWith("--") ? name : name.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase());

export interface Worn {
  style: CSSProperties;
  /** What of its box is other than the theme's, for what draws that: see painter.ts. */
  box?: string;
  /** Accent: it has the colour of the accent, or one that is hardly another. Chosen: its colours aren't the theme's. */
  on?: "accent" | "chosen";
}

const AS_IT_IS: Worn = { style: {} };

export function lookOf(spec: Island, outfit: Outfit | undefined, isSharp: boolean): Worn {
  const { opacity = 100, line, shadow = true, weight } = spec;
  if (!outfit) return AS_IT_IS;
  const { whole, pictures } = outfit;
  const { palette } = whole;
  const { box: given = {}, text } = whole.styles.get("island") ?? {};
  const colors = chosen(spec, palette);
  const backs = colors ? [colors[0]] : behind(given.fill, [palette.card], palette);
  const isOnAccent = backs.some((back) => contrast(back, palette.accent) < LIKE);
  const on = isOnAccent ? "accent" : colors && "chosen";
  const rules: Record<string, string> = {};
  const box: Box = {};
  if (colors) {
    const [back, words] = colors;
    box.fill = back;
    Object.assign(rules, readable(palette, [back]), { color: words });
    for (const name of WORDS) rules[`--text-${name}`] = words;
  }
  if (opacity < 100) {
    rules["--solid"] = `${opacity}%`;
    box.fill ??= given.fill;
    if (!isSharp) box.glass = BLUR;
    // Whatever is behind it, its letters stand on some of its own colour.
    const [back] = backs;
    if (!text?.shadow && !text?.glow) rules["text-shadow"] = `0 0 0.3em ${back}, 0 0 0.3em ${back}`;
  }
  if (line === "none") box.line = null;
  if (line === "thin") {
    const [back] = backs;
    const words = colors?.[1] ?? hexOf(typeof text?.fill === "string" ? text.fill : "text", palette) ?? palette.text;
    box.line = { color: mix(back, words, THIN), width: 1 };
  }
  if (line === "glow") {
    box.line = { color: "accent", width: 1.5 };
    box.glow = { color: "accent", size: GLOW };
  }
  if (!shadow) box.shadow = null;
  // The line, the light and the shadow are one property.
  else if (line) box.shadow = given.shadow ?? SHADOW;
  if (weight !== undefined) rules["font-weight"] = String(weight);
  const fields = Object.keys(box);
  if (fields.length === 0) return { style: styled(rules), on };
  const all = { ...given, ...box };
  // What is drawn has no background of its own: that would be seen in the corners that are cut off.
  if (!isDrawn(all)) Object.assign(rules, boxRules(all, fields, { palette, pictures, isCard: true }));
  return { style: styled(rules), box: JSON.stringify(box), on };
}

const styled = (rules: Record<string, string>): CSSProperties =>
  Object.fromEntries(Object.entries(rules).map(([name, value]) => [camel(name), value]));

/** The name in a sheet of a font of the user's library, once it is there. Without it the letters are the theme's. */
export function useFont(font: string | undefined, source: Source): string | undefined {
  const [there, setThere] = useState<{ font: string; family: string }>();
  useEffect(() => {
    if (font === undefined) return;
    let isOver = false;
    const ends: (() => void)[] = [];
    const load = async () => {
      for (const { file, weight, slant, read } of await source.font(font)) {
        if (isOver) return;
        const face = { key: `mine/${font} ${file} ${weight} ${slant}`, font: `mine/${font}`, weight, slant, read };
        const { family, isThere, leave } = wear(face);
        ends.push(leave);
        if ((await isThere) && !isOver) setThere({ font, family });
      }
    };
    load().catch((error: unknown) => console.info(`The font ${font} of the island isn't there:`, error));
    return () => {
      isOver = true;
      for (const end of ends) end();
    };
  }, [font, source]);
  return there?.font === font ? there?.family : undefined;
}
