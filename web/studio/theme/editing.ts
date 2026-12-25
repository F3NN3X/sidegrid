import type { Drawn } from "../../engine/source.ts";
import type { Page, Screen, Theme, ThemeChanges } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import type { Worn } from "../draw/worn.ts";
import type { Change, How } from "../files/document.ts";
import type { Choice, Where } from "./choice.ts";

/** What Theme is about now: each of its parts is given this. */
export interface Theming {
  /** Of the screen: of `mine/desk` it is `desk`. */
  id: string;
  /** As the file has it, whatever is tried. */
  screen: Screen;
  page: Page;
  around: Around;
  /** As it is drawn, with the theme that is tried. */
  drawn: Drawn;
  /** What is seen now. */
  choice: Choice;
  /** It is only tried: it is in no file and on no display. */
  isTried: boolean;
  where: Where;
  /** The name of the theme that people see. */
  title: string;
  /** As it is written, without the user's options. Undefined: it isn't there, or can't be read. */
  theme: Theme | undefined;
  /** Undefined until it is known. */
  worn: Worn | undefined;
  /** Why no page can wear it, in the server's words. */
  why: string | undefined;
  /** What the user changed in it. Undefined until it is known. */
  changes: ThemeChanges | undefined;
  /** The file with the changes is there, and can't be read. */
  isLost: boolean;
  /** Has the theme's background seen in the place of the user's own. Undefined: there is none, or it goes with these colours. */
  dropBack: (() => void) | undefined;
  /** Changes the theme on every screen that wears it. */
  setChanges: (change: Change<ThemeChanges>, how?: How) => void;
  /** Changes the screen itself. */
  setScreen: (change: Change<Screen>, how?: How) => void;
  /** Changes the palette and the options, of what is tried or of what is worn. */
  setChoice: (to: (choice: Choice) => Choice, how?: How) => void;
}
