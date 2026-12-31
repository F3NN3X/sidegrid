// Which of the user's screens have something, and on which of their pages.
import type { Page, Screen, WireUse } from "../../formats/types.ts";
import { MINE } from "../files/names.ts";
import type { Around } from "./around.ts";

/** A screen that has it. */
export interface Place {
  /** Of `mine/desk` it is `desk`. */
  id: string;
  title: string;
  isTemplate: boolean;
  /** It is on all pages, such as in the rail. */
  isEverywhere: boolean;
  pages: { id: string; title: string }[];
}

type Screens = Pick<Around, "screens">;

export const placesOf = (
  { screens }: Screens,
  isOn: (page: Page) => boolean,
  isOnAll: (screen: Screen) => boolean,
): Place[] =>
  [...screens.values()].flatMap(({ name, doc }) => {
    if (!doc || !name.startsWith(MINE)) return [];
    const pages = doc.pages.filter(isOn).map(({ id, title }) => ({ id, title: title ?? id }));
    const isEverywhere = isOnAll(doc);
    if (pages.length === 0 && !isEverywhere) return [];
    const id = name.slice(MINE.length);
    return [{ id, title: doc.title, isTemplate: doc.template === true, isEverywhere, pages }];
  });

const isWorn = (choice: Screen["theme"] | undefined, theme: string) =>
  (typeof choice === "string" ? choice : choice?.use) === theme;

export const placesOfTheme = (around: Screens, name: string): Place[] =>
  placesOf(
    around,
    ({ theme }) => isWorn(theme, name),
    ({ theme }) => isWorn(theme, name),
  );

const has = (list: readonly object[], widget: string) => list.some((one) => "widget" in one && one.widget === widget);

export const placesOfWidget = (around: Screens, widget: string): Place[] =>
  placesOf(
    around,
    ({ cards }) => has(cards, widget),
    ({ pinned = [] }) => has([...pinned, ...pinned.flatMap(({ rail = [] }) => rail)], widget),
  );

/** The same as the server says it of a file or a value. */
export const asUse = ({ id, title, isTemplate, isEverywhere, pages }: Place): WireUse => ({
  kind: "screens",
  id,
  title,
  pages: pages.map((page) => page.title),
  everywhere: isEverywhere,
  template: isTemplate,
});

/** The user's screens that can't be read now, so nobody knows what is on them. */
export const unsureOf = ({ screens }: Screens): WireUse[] =>
  [...screens.values()].flatMap(({ name, doc }) =>
    doc || !name.startsWith(MINE) ? [] : [{ kind: "screens", id: name.slice(MINE.length) }],
  );
