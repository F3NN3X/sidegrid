// Whether a background of the user's own goes with the colours of a theme.
import { contrast, type Palette, resolve } from "../../engine/theme/colors.ts";
import { colorIn, covered } from "../../engine/theme/ground.ts";
import { recolored } from "../../engine/theme/whole.ts";
import type { ScreenBackground, Theme, ThemeChanges } from "../../formats/types.ts";

/** What a text needs to be read. */
const READ = 4.5;

/** The colours of a theme in one of its palettes, with those the user changed. Undefined when it says none that can be drawn. */
export function colorsOf(theme: Theme, palette: string | undefined, changes?: ThemeChanges): Palette | undefined {
  const chosen = theme.palettes?.find(({ id }) => id === palette);
  try {
    return resolve(recolored({ ...theme.colors, ...chosen?.colors }, changes?.colors?.[chosen?.id ?? ""] ?? {}).colors);
  } catch {
    return undefined;
  }
}

/**
 * Whether the text of these colours can't be read on it, such as a black one under a light palette. A picture goes with any, and so does a
 * colour of the theme's own that nothing covers.
 */
export function clashes(back: ScreenBackground | undefined, colors: Palette | undefined): boolean {
  if (!back || back.picture || !colors) return false;
  const all = back.gradient ? [back.gradient.from, back.gradient.to] : [back.color ?? "screen"];
  const isCovered = Boolean(back.dim || back.tint?.by);
  return all.some((one) => {
    const own = one.startsWith("#") || isCovered ? colorIn(one, colors) : undefined;
    return own !== undefined && contrast(colors.text, covered(own, back, colors)) < READ;
  });
}
