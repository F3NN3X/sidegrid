import type { Palette } from "../../../engine/theme/colors.ts";
import { useWorn } from "../../draw/worn.ts";
import type { Editing } from "../editing.ts";

/** The colours the page wears, by role: those a card has as long as nobody gives it others. Undefined until they are known. */
export const usePalette = ({ screen, page, drawn }: Editing): Palette | undefined =>
  useWorn(page.theme ?? screen.theme, drawn).worn?.whole.palette;
