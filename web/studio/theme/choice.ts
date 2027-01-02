// Which theme a screen and its pages wear. Trying one is the same change, made on what is drawn and not in the file.
import type { Page, Screen, ScreenBackground, Setting, Theme, ThemeChoice, WireTheme } from "../../formats/types.ts";
import type { Change } from "../files/document.ts";
import { orNone, put } from "../files/fields.ts";
import { same } from "../files/parts.ts";

/** A theme with the palette and the options chosen for it. */
export type Choice = Exclude<ThemeChoice, string>;
/** What it is chosen for. */
export type Where = "screen" | "page";

export const choiceOf = (choice: ThemeChoice): Choice => (typeof choice === "string" ? { use: choice } : choice);

/** As short as the file can have it. */
function written({ use, palette, options = {} }: Choice): ThemeChoice {
  const more = { ...(palette && { palette }), ...(orNone(options) && { options }) };
  return orNone(more) ? { use, ...more } : use;
}

/** What is on this page now, whoever says it. */
export const wornOn = (screen: Screen, page: Page | undefined): Choice => choiceOf(page?.theme ?? screen.theme);

export interface Put {
  choice: Choice;
  where: Where;
  /** The id of the page that is shown. */
  page: string;
  /** The background the user has goes, so that of the theme is seen. */
  dropsBack?: boolean;
}

/** What a page has to hide the background of its screen and nothing of the theme's: a file can't have one with nothing in it. */
const THEMES: ScreenBackground = { dim: 0 };

/** The backgrounds of the user's own that hide the theme's, and go with this choice when they like. */
export function backsOf({ background }: Screen, page: Page, where: Where): ScreenBackground[] {
  const all = [page.background, background].filter((one) => one !== undefined);
  // Under that of a page is that of the screen, which is seen when that of the page goes.
  return where === "page" && all.length > 1 ? [] : all;
}
export const hasBack = (...asked: Parameters<typeof backsOf>): boolean => backsOf(...asked).length > 0;

/** Whether none of them goes with the theme: one that does is on other pages too, and isn't dropped by itself. */
export function areOff(backs: ScreenBackground[], clashes: (back: ScreenBackground) => boolean): boolean {
  return backs.length > 0 && backs.every(clashes);
}

/** Puts it on. For the whole screen it is on this page too, and on the others that have none of their own. */
export const wear =
  ({ choice, where, page: id, dropsBack = false }: Put): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    if (where === "page" && !page) return undefined;
    const drops = dropsBack && page !== undefined && hasBack(doc, page, where);
    const onPage = (one: Page): Page => {
      const dressed = put(one, "theme", where === "page" ? written(choice) : undefined);
      // What is only for the page leaves that of the screen alone.
      return drops ? put(dressed, "background", where === "page" && doc.background ? THEMES : undefined) : dressed;
    };
    const pages = doc.pages.map((one) => (one === page ? onPage(one) : one)) as Screen["pages"];
    if (where === "page") return { ...doc, pages };
    const whole = { ...doc, theme: written(choice), pages };
    return drops ? put(whole, "background", undefined) : whole;
  };

/** Changes what is worn there, such as its palette. */
export const change =
  (where: Where, page: string, to: (choice: Choice) => Choice): Change<Screen> =>
  (doc) => {
    if (where === "screen") return { ...doc, theme: written(to(choiceOf(doc.theme))) };
    const now = wornOn(
      doc,
      doc.pages.find(({ id }) => id === page),
    );
    return wear({ choice: to(now), where, page })(doc);
  };

/** The titles of the other pages that have a theme of their own: they keep it when the screen gets another. */
export const othersWith = ({ pages }: Screen, page: string): string[] =>
  pages.flatMap((one) => (one.id !== page && one.theme !== undefined ? [one.title] : []));

/** A screen that wears a theme. */
export interface Wearer {
  id: string;
  title: string;
  /** The whole of it does. */
  isWhole: boolean;
  /** Else these pages, by title. */
  pages: string[];
}

export function wearersOf(theme: string, screens: Iterable<{ id: string; screen: Screen }>): Wearer[] {
  const wears = (choice: ThemeChoice | undefined) => choice !== undefined && choiceOf(choice).use === theme;
  return [...screens].flatMap(({ id, screen }) => {
    const isWhole = wears(screen.theme) && screen.pages.some((page) => page.theme === undefined || wears(page.theme));
    const pages = isWhole ? [] : screen.pages.filter((page) => wears(page.theme)).map(({ title }) => title);
    return isWhole || pages.length > 0 ? [{ id, title: screen.title, isWhole, pages }] : [];
  });
}

/** These in a sentence: one, two and three. */
/** The first few of many, and how many more there are. */
export const firstOf = (words: string[], few = 3) =>
  words.length > few + 1 ? [...words.slice(0, few), `${words.length - few} more`] : words;

export const listed = (words: string[]) =>
  words.length < 2 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;

/** One palette of a theme. The empty id is its standard one. */
export const paletteOf = ({ palettes = [] }: Theme, id: string | undefined) => palettes.find((one) => one.id === id);

/** The options of a theme as settings, so the form has them. With a palette some have another default. */
export function settingsOf({ options = [] }: Theme, palette?: { values?: WireTheme["options"] }): Setting[] {
  return options.map(({ id, title, default: usual, choices }): Setting => {
    const now = palette?.values?.[id] ?? usual;
    if (choices) return { type: "choice", id, title, default: now, options: choices };
    return typeof now === "number"
      ? { type: "number", id, title, default: now }
      : { type: "text", id, title, default: now };
  });
}

/** Windows gives these names to devices, so no folder can have them. */
const DEVICE = /^(con|prn|aux|nul|com\d|lpt\d)$/;
const LONGEST = 48;

/** A name for a folder, made of what somebody typed, that nobody has: `My blue!` is `my-blue`. */
export function idFor(title: string, taken: ReadonlySet<string>): string {
  const plain = title
    .normalize("NFKD")
    .toLowerCase()
    .replaceAll(/[\u0300-\u036f]/g, "");
  const words = plain.replaceAll(/[^a-z0-9]+/g, "-").replaceAll(/^-|-$/g, "");
  const base = words === "" || DEVICE.test(words) ? `theme${words && `-${words}`}` : words;
  for (let n = 1; ; n++) {
    const end = n === 1 ? "" : `-${n}`;
    const id = `${base.slice(0, LONGEST - end.length).replace(/-$/, "")}${end}`;
    if (!taken.has(id)) return id;
  }
}

export const isSame = (a: Choice, b: Choice) => same(written(a), written(b));
