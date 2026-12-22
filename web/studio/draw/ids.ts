import type { Screen } from "../../formats/types.ts";

/** As many pages as a screen can have, and as long as the name of one can be. */
export const [MOST_PAGES, LONGEST_TITLE] = [60, 40];

/** Longer than this no id is. */
const LONGEST = 48;

/** Of the pages, or of all cards and what is pinned, which have theirs in common. */
export function idsOf({ pages, pinned = [] }: Screen, what: "pages" | "cards"): Set<string> {
  if (what === "pages") return new Set(pages.map(({ id }) => id));
  const items = pinned.flatMap((one) => [one, ...(one.rail ?? [])]);
  return new Set([...pages.flatMap(({ cards }) => cards), ...items].flatMap((one) => ("id" in one ? [one.id] : [])));
}

/** One like this that nobody has: `cpu` becomes `cpu-2`, and `cpu-2` becomes `cpu-3`. */
export function newId(like: string, taken: Set<string>): string {
  const [, name] = /^(.*?)(?:-\d+)?$/.exec(like) ?? [];
  for (let n = 2; ; n++) {
    const id = `${name?.slice(0, LONGEST - String(n).length - 1)}-${n}`;
    if (!taken.has(id)) return id;
  }
}
