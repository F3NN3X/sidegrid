import { monitorsOf, OTHER, type Size, type Sized, usualOf } from "../pick/screen/sizes.tsx";

/** Where the display is: a monitor of this PC, another device, or nowhere yet. */
export type Where = "here" | "other" | "later";

/** What a display here is called when no monitor is known. */
export const THIS_PC = "This PC";

/** What was chosen so far. It stays when the user goes back, and is gone with the page: nothing of it is made before its step ends. */
export interface Chosen {
  where: Where;
  size?: string;
  own: { width: number; height: number };
  /** The display that shows the new screen. Empty: none. Left out: nobody has said. */
  display?: string;
  /** Those whose page was opened from here. */
  ours: readonly string[];
  /** What the screen begins as. Empty: with nothing. */
  from?: string;
  theme?: string;
}

export const NOTHING: Chosen = { where: "here", own: { width: 1280, height: 720 }, ours: [] };

/** The sizes there are for that. Without a known monitor they are the usual ones. */
export const sizesFor = (where: Where, monitors: Size[]): Sized[] =>
  where === "here" && monitors.length > 0 ? monitorsOf(monitors) : usualOf();

export function sizeOf({ where, size, own }: Chosen, monitors: Size[]): Sized {
  const sizes = sizesFor(where, monitors);
  const typed = { ...own, id: OTHER, title: "Another size" };
  return size === OTHER ? typed : (sizes.find(({ id }) => id === size) ?? sizes[0] ?? typed);
}
