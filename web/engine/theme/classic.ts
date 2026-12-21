// Classic comes with the page, so a display always has something to draw with.
import classic from "../../../builtin/themes/classic/theme.json";
import type { Colors, Theme, ThemeChoice } from "../../formats/types";
import { paletteOf, themeSheet } from "./sheet";

const NAME = "sidegrid/classic";
const said = new Set<string>();
const sheets = new Map<string, CSSStyleSheet>();

const paletteIn = (choice: ThemeChoice) => {
  const { use, palette } = typeof choice === "string" ? { use: choice, palette: undefined } : choice;
  return { use, id: (use === NAME && palette) || "" };
};

/** The sheet a page wears. The other themes come later: a page that asks for one gets Classic, and that is said once. */
export function sheetOf(choice: ThemeChoice): CSSStyleSheet {
  const { use, id } = paletteIn(choice);
  if (use !== NAME && !said.has(use)) {
    said.add(use);
    console.info(`The theme ${use} isn't drawn yet, so this page is in Classic.`);
  }
  const theme = classic as unknown as Theme;
  const sheet = sheets.get(id) ?? themeSheet(theme, paletteOf(theme, id));
  sheets.set(id, sheet);
  return sheet;
}

/** The most cards with colours of their own that are kept, for who tries one colour after another. */
const MOST = 60;
const own = new Map<string, { id: number; sheet: CSSStyleSheet }>();
let last = 0;

/** The sheet of a card with colours of its own, and the number it is found by: everything on that card as the theme has it, in those. */
export function ownColors(choice: ThemeChoice, colors: Colors): { id: number; sheet: CSSStyleSheet } {
  const { id: palette } = paletteIn(choice);
  const key = JSON.stringify([palette, colors]);
  const known = own.get(key);
  if (known) return known;
  const theme = classic as unknown as Theme;
  const id = ++last;
  const made = { id, sheet: themeSheet(theme, paletteOf(theme, palette, colors), id) };
  if (own.size >= MOST) own.delete(own.keys().next().value as string);
  own.set(key, made);
  return made;
}
