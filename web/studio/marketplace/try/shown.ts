// What a package that is tried is seen on: the page that was open last, in its theme, or a card alone with its widget. It is made up for
// that, and is in no file.
import type { Card, Page, Screen, Theme, Widget, WireMarketTry, WireMarketTryPart } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import type { Tried } from "../../draw/drawn.ts";
import { oneCard, wornOn } from "../../draw/one.ts";
import { lastOpen, ownOf } from "../../draw/own.ts";
import { sizesOf } from "../../draw/sizes.ts";

/** Without a screen of the user's own. */
const STARTER = "sidegrid/starter";

/** The user's page. */
export interface On {
  /** The name of its screen, such as `mine/desk`. */
  name: string;
  screen: Screen;
  page: Page;
}

/** One theme or widget of the package. */
export interface Thing {
  kind: "theme" | "widget";
  name: string;
  title: string;
}

/** The page the user had open last, or else the first of theirs, or Sidegrid's own. */
export function pageOf(around: Around): On | undefined {
  const own = ownOf(around).filter(({ id }) => around.screens.get(`mine/${id}`)?.doc);
  const [id, asked] = lastOpen(own) ?? [];
  const name = id === undefined ? STARTER : `mine/${id}`;
  const screen = around.screens.get(name)?.doc;
  return screen && { name, screen, page: screen.pages.find((page) => page.id === asked) ?? screen.pages[0] };
}

export function thingsOf({ themes, widgets }: WireMarketTry): Thing[] {
  const as = (kind: Thing["kind"]) => (part: WireMarketTryPart) => ({
    kind,
    name: part.name,
    title: (part.doc as unknown as Theme | Widget).title,
  });
  return [...themes.map(as("theme")), ...widgets.map(as("widget"))];
}

/** As the studio has what there is, below an address of its own. */
export function asTried({ themes, widgets }: WireMarketTry, at: string): Tried {
  const all = <T>(parts: WireMarketTryPart[]) =>
    new Map(parts.map(({ name, doc }) => [name, { name, files: [], at, doc: doc as T }]));
  return { themes: all<Theme>(themes), widgets: all<Widget>(widgets) };
}

/** Whether a background of the user's own hides that of a theme here. */
export const hasBack = ({ screen, page }: On) => (page.background ?? screen.background) !== undefined;

/** The screen with this theme on the page. */
export function dressed({ screen, page }: On, theme: string, keepsBack: boolean): Screen {
  const { background, ...rest } = screen;
  const pages = screen.pages.map((one) => {
    if (one !== page) return one;
    const { theme: _, background: own, ...bare } = one;
    return { ...bare, ...(keepsBack && own && { background: own }) };
  });
  return { ...rest, ...(keepsBack && background && { background }), theme, pages: pages as Screen["pages"] };
}

/** A card alone with this widget, as large as that is made for, in what the page wears. */
export function alone(on: On, name: string, widget: Widget): Screen {
  const size = sizesOf(widget).usual;
  const card: Card = { id: "one", widget: name, at: [0, 0, 1, 1] };
  return { ...oneCard(wornOn(on), card, size.width, size.height), size };
}
