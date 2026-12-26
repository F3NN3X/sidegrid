// How the keys of a rail look where somebody chose something else than the theme has: how large what is on them is, their corners, and how
// the one of the page that is shown is marked. As a box of the format, so that a theme's own shape keeps it: see painter.ts.
import type { CSSProperties } from "react";
import type { Box, RailStyle } from "../../formats/types";
import { boxRules, isDrawn } from "../theme/box";
import type { Palette } from "../theme/colors";
import { rounded, takesOnKeys } from "../theme/look";
import { readable } from "../theme/sheet";
import type { Outfit } from "../theme/wardrobe";

/** How large an icon is against the shorter side of its key, and a name, which is never smaller than so many px. M is what a theme has. */
const ICONS = { S: 0.34, M: 0.42, L: 0.56 };
const NAMES = { S: [0.15, 10], M: [0.17, 11], L: [0.24, 13] };
/** How wide the line round the marked one is, in px. */
const OUTLINE = 2;
/** The roles that are text: on the accent all of them are in its ink. */
const WORDS = ["text", "title", "label", "dim", "ink"];

/** What the rail says for all of its keys. */
export function sizesOf({ icons, names }: RailStyle = {}): CSSProperties {
  const [share, least] = names ? NAMES[names] : [];
  return {
    ...(icons && { "--of-icon": ICONS[icons] }),
    ...(names && { "--of-name": share, "--least-name": `${least}px` }),
  } as CSSProperties;
}

export interface KeyLook {
  style?: CSSProperties;
  /** What of its box is other than the theme's, for what draws that. */
  box?: string;
}
const AS_IT_IS: KeyLook = {};

const camel = (name: string) =>
  name.startsWith("--") ? name : name.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase());

/** `isMarked`: it is the one of the page that is shown. */
export function keyLook(
  { current, keyCorners }: RailStyle = {},
  outfit: Outfit | undefined,
  { isMarked, palette = outfit?.whole.palette }: { isMarked: boolean; palette?: Palette },
): KeyLook {
  if (!outfit || !palette || (keyCorners === undefined && (!isMarked || !current))) return AS_IT_IS;
  const { whole, pictures } = outfit;
  const { box: given = {} } = whole.styles.get(isMarked && !current ? "tab:current" : "tab") ?? {};
  const own = { ...whole.styles.get("tab")?.box, ...given };
  const box: Box = {};
  const rules: Record<string, string> = {};
  if (keyCorners !== undefined && takesOnKeys(whole)) box.corners = rounded(keyCorners, own);
  if (isMarked && current === "filled") {
    box.fill = "accent";
    const read = readable(palette, [palette.accent]);
    Object.assign(rules, read, { color: read["--text-ink"] });
    for (const name of WORDS) rules[`--text-${name}`] = read["--text-ink"];
  }
  if (isMarked && current === "outlined") box.line = { color: "accent", width: OUTLINE };
  if (isMarked && current === "color") {
    rules.color = "var(--text-accent)";
    // For an icon on a plate in the colour of the text, which has the accent then.
    rules["--plate"] = palette.accent;
    rules["--on-plate"] = readable(palette, [palette.accent])["--shape-ink"];
  }
  const all = { ...own, ...box };
  // What is drawn has no background of its own: that would be seen in the corners that are cut off.
  if (!isDrawn(all)) Object.assign(rules, boxRules(all, Object.keys(box), { palette, pictures }));
  const style = Object.fromEntries(Object.entries(rules).map(([name, value]) => [camel(name), value]));
  return { style, box: Object.keys(box).length > 0 ? JSON.stringify(box) : undefined };
}
