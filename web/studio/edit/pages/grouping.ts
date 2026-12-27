// What is done with groups, and said: the same from the row, its menu, the panel and search.
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Card, Page, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { hear } from "../../frame/messages.tsx";
import { type Editing, titleOf } from "../editing.ts";
import { MOST } from "../pinned/changes.ts";
import { ON } from "../pinned/commands.ts";
import { type Edge, layerCards, railOf } from "../pinned/items.ts";
import { run } from "../several/commands.ts";
import { MOST_PAGES } from "./changes.ts";
import {
  acrossFrom,
  addToGroup,
  dropPage,
  firstOf,
  groupRailOf,
  isGrouped,
  keysAt,
  putInGroup,
  type Spot,
  setGroup,
  takeOut,
} from "./groups.ts";
import { tellKeys } from "./keys-note.tsx";

const BACK = "Ctrl+Z takes it back.";
const joined = new Intl.ListFormat("en", { type: "conjunction" });
/** As many names as are read at a glance. */
const FEW = 3;
const namesOf = (pages: readonly Page[]) =>
  pages.length > FEW ? `${pages.length} pages` : joined.format(pages.map(({ title }) => title));
const isAre = (pages: readonly Page[]) => (pages.length === 1 ? "is" : "are");

/** The pages that came into a group between these two, of the first such group. */
function cameInto(before: Screen, after: Screen): { come: Page[]; group: Page | undefined } {
  const all = after.pages.filter((page) => {
    const over = pageOver(page, after.pages);
    const was = before.pages.find(({ id }) => id === page.id);
    return over && over.id !== (was && pageOver(was, before.pages)?.id);
  });
  const group = all[0] && pageOver(all[0], after.pages);
  return { come: all.filter((page) => page.under === group?.id), group };
}

/** What came of it for the pages: who is in a group now, who isn't any more, and who has a key again. */
function toldOf(before: Screen, after: Screen): string {
  const was = (page: Page) => before.pages.find(({ id }) => id === page.id);
  const overWas = (page: Page) => {
    const own = was(page);
    return own && pageOver(own, before.pages);
  };
  const { come, group } = cameInto(before, after);
  const gone = after.pages.filter((page) => overWas(page) && !pageOver(page, after.pages));
  const again = after.pages.filter((page) => was(page)?.rail === false && page.rail !== false && !gone.includes(page));
  const rail = railOf(after);
  const isOne = gone.length === 1;
  const parts = [
    group && `${namesOf(come)} ${isAre(come)} in the group ${group.title} now.`,
    group && !groupRailOf(after) && `There is no room for its keys: a screen has ${MOST} pinned things at most.`,
    again.length > 0 && `${namesOf(again)} ${again.length === 1 ? "has its key" : "have their keys"} again.`,
    isOne || gone.length === 0
      ? isOne && `${namesOf(gone)} stands by itself again${rail && !rail.off ? ", with a key on the page rail" : ""}.`
      : `${namesOf(gone)} stand by themselves again${rail && !rail.off ? ", with keys on the page rail" : ""}.`,
  ];
  return parts.filter(Boolean).join(" ");
}

/** Why the keys aren't opposite the rail, when they aren't. */
function whyThere(edit: Editing, at: Edge): string {
  const opposite = acrossFrom(edit.screen);
  if (at === opposite) return "";
  const there = layerCards(edit.screen).filter((item) => (item as { edge?: Edge }).edge === opposite && !item.off);
  const names = there.length > 0 ? joined.format(there.map((item: Card) => titleOf(item, edit))) : "The island";
  return ` ${names} ${there.length > 1 ? "are" : "is"} ${ON[opposite]} already.`;
}

/** Does it, and says what came of it. Where the keys to switch came with it, a note says so and asks where they shall be. */
function does(edit: Editing, change: Change<Screen>): boolean {
  const { file, page, show } = edit;
  const before = file.state().doc;
  if (!before) return false;
  const next = change(before);
  // Undefined: what it was about is gone, and that is said.
  if (next === before) return false;
  const words = next ? toldOf(before, next) : "";
  const at = next && !groupRailOf(before) ? keysAt(next) : "none";
  const hasCome = at !== undefined && at !== "none";
  if (!run(edit, change, hasCome ? "" : `${words} ${BACK}`)) return false;
  if (!hasCome) return true;
  const why = whyThere(edit, at);
  tellKeys({ words: (now) => (cameInto(before, now).group ? toldOf(before, now) : ""), why, came: at });
  hear(`${words} The keys to switch between its pages are ${ON[at]}.${why} ${BACK}`);
  // They are only seen on a page of the group.
  const now = next?.pages ?? [];
  const shown = now.find(({ id }) => id === page.id);
  const come = now.find((one) => pageOver(one, now) && !before.pages.some(({ id, under }) => id === one.id && under));
  if (come && !(shown && isGrouped(shown, now))) show(come.id);
  return true;
}

export const drop = (edit: Editing, id: string, spot: Spot) => {
  const page = edit.screen.pages.find((one) => one.id === id);
  if (!page) return false;
  // Among those it stands with already there is nothing to say.
  if (pageOver(page, edit.screen.pages)?.id === spot.into) {
    edit.file.change(dropPage(id, spot));
    return true;
  }
  return does(edit, dropPage(id, spot));
};
export const putIn = (edit: Editing, ids: readonly string[], first: string) => does(edit, putInGroup(ids, first));
export const takeOutOf = (edit: Editing, ids: readonly string[]) => does(edit, takeOut(ids));
export const choosePages = (edit: Editing, first: string, ids: readonly string[]) => does(edit, setGroup(first, ids));

/** A new page in the group of this one, and goes there. */
export function newInGroup(edit: Editing, of: Page) {
  const { file, screen } = edit;
  if (screen.pages.length >= MOST_PAGES) return;
  const had = new Set(screen.pages.map(({ id }) => id));
  if (!does(edit, addToGroup(firstOf(of, screen.pages).id))) return;
  const made = file.state().doc?.pages.find(({ id }) => !had.has(id));
  if (made) edit.show(made.id);
}

/** How many a page takes along, in words that go before where to. */
export const withOwn = (page: Page, pages: readonly Page[]): string => {
  const { length } = pagesUnder(page, pages);
  return length === 0 ? "" : length === 1 ? " and the page of its group" : ` and the ${length} pages of its group`;
};
