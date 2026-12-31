// The user's own screens, and which of them was open last: Edit and Theme show the same one.

import { MINE } from "../files/names.ts";
import { keep, kept } from "../frame/kept.ts";
import type { Around } from "./around.ts";

const [SCREEN, PAGE] = ["edit", "edit.page"];

export interface OwnScreen {
  id: string;
  title: string;
}

/** Those of packages and of Sidegrid can't be changed. */
export function ownOf({ screens }: Around): OwnScreen[] {
  const own = [...screens.values()].filter(({ name }) => name.startsWith(MINE));
  return own.map(({ name, doc }) => ({ id: name.slice(MINE.length), title: doc?.title ?? name }));
}

/** The screen that was open last, or else the first, with its page. */
export function lastOpen(screens: OwnScreen[]): [screen: string] | [screen: string, page: string] | undefined {
  const last = screens.find(({ id }) => id === kept(SCREEN));
  const id = (last ?? screens[0])?.id;
  const page = last && kept(PAGE);
  return id === undefined ? undefined : page ? [id, page] : [id];
}

export function keepOpen(screen: string, page: string) {
  keep(SCREEN, screen);
  keep(PAGE, page);
}
