// Classic comes with the page, so a display always has something to draw with.
import classic from "../../../builtin/themes/classic/theme.json";
import type { Theme, ThemeChoice } from "../../formats/types";
import { paletteOf, themeSheet } from "./sheet";

const NAME = "sidegrid/classic";
const said = new Set<string>();
const sheets = new Map<string, CSSStyleSheet>();

/** The sheet a page wears. The other themes come later: a page that asks for one gets Classic, and that is said once. */
export function sheetOf(choice: ThemeChoice): CSSStyleSheet {
  const { use, palette } = typeof choice === "string" ? { use: choice, palette: undefined } : choice;
  if (use !== NAME && !said.has(use)) {
    said.add(use);
    console.info(`The theme ${use} isn't drawn yet, so this page is in Classic.`);
  }
  const id = (use === NAME && palette) || "";
  const theme = classic as unknown as Theme;
  const sheet = sheets.get(id) ?? themeSheet(theme, paletteOf(theme, id));
  sheets.set(id, sheet);
  return sheet;
}
