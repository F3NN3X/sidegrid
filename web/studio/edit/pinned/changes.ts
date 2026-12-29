// What is done with what is pinned. Each finds its items by id, is one step to undo, and is done whole or not at all.
import type { Card, Pinned, RailItem, Screen } from "../../../formats/types.ts";
import { onPage } from "../../draw/cards.ts";
import { idsOf, newId } from "../../draw/ids.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { same } from "../../files/parts.ts";
import { onPage as withPage } from "../card/changes.ts";
import type { Lying } from "../place/rules.ts";
import { type Edge, floats, isWorse, settled } from "./items.ts";
import { newKey, ownKeys } from "./rail/ready.ts";

type At = Card["at"];
/** As many pinned things as a screen can have. */
export const MOST = 40;

/** With nothing pinned there is no such field. */
const withPinned = (doc: Screen, pinned: Pinned[]): Screen =>
  put(doc, "pinned", pinned.length > 0 ? pinned : undefined);

/** One after the other, or none. */
export const inTurn =
  (...changes: readonly (Change<Screen> | undefined)[]): Change<Screen> =>
  (doc) =>
    changes.reduce<Screen | undefined>((now, change) => (now && change ? change(now) : now), doc);

/** Changes one, when it doesn't come to lie on something by that. */
export const onItem =
  (id: string, change: (item: Pinned, doc: Screen) => Pinned | undefined): Change<Screen> =>
  (doc) => {
    const item = doc.pinned?.find((one) => one.id === id);
    const next = item && change(item, doc);
    if (!next || isWorse(doc, item, next)) return undefined;
    return withPinned(
      doc,
      (doc.pinned ?? []).map((one) => (one === item ? next : one)),
    );
  };

/** One that was locked meanwhile stays, and so do all. */
export const removeItems =
  (ids: readonly string[]): Change<Screen> =>
  (doc) => {
    const own = (doc.pinned ?? []).filter(({ id }) => ids.includes(id));
    if (own.length === 0 || own.some(({ locked }) => locked)) return undefined;
    return withPinned(
      doc,
      (doc.pinned ?? []).filter((one) => !own.includes(one)),
    );
  };

/** Gives those in place other cells, all in one. */
export const placeItems =
  (to: readonly Lying[]): Change<Screen> =>
  (doc) => {
    const places = new Map(to.map(({ id, at }) => [id, at]));
    const was = doc.pinned ?? [];
    if (!to.every(({ id }) => was.some((one) => one.id === id && one.at && !one.locked))) return undefined;
    const next = withPinned(
      doc,
      was.map((one) => {
        const at = places.get(one.id);
        return at ? { ...one, at } : one;
      }),
    );
    // Each is looked at as it lies now against what was: two that swap were never on each other.
    const isFree = next.pinned?.every((one, i) => !places.has(one.id) || !isWorse(next, was[i], one));
    return isFree ? next : undefined;
  };

/** With an id that nobody has, also what is on a rail. */
function withIds(item: Pinned, taken: Set<string>): Pinned {
  const take = <T extends { id: string }>(one: T): T => {
    const id = taken.has(one.id) ? newId(one.id, taken) : one.id;
    taken.add(id);
    return id === one.id ? one : { ...one, id };
  };
  const { rail } = item;
  const own = take(item);
  if (!rail) return own;
  return { ...own, rail: rail.map((one) => ("id" in one ? take(one) : one)) as Pinned["rail"] };
}

/** Puts these behind the others. One in place that has no room there lies elsewhere, or over the page. */
export const addItems =
  (items: readonly Pinned[]): Change<Screen> =>
  (doc) => {
    const taken = idsOf(doc, "cards");
    let next = doc;
    for (const one of items) {
      const item = settled(next, withIds(one, taken));
      if (!item) return undefined;
      next = withPinned(next, [...(next.pinned ?? []), item]);
    }
    return items.length === 0 || (next.pinned?.length ?? 0) > MOST ? undefined : next;
  };

/** What only something pinned has, and what means something else on a card. */
const ONLY = ["edge", "mode", "size", "inset", "drawer", "pages", "name", "at"] as const;
/** What of an item is the widget and how it looks. */
export const bare = (item: Pinned): Pinned => {
  const rest: Partial<Pinned> = { ...item };
  for (const key of ONLY) delete rest[key];
  return rest as Pinned;
};

/** What is pinned waits for nothing: that is only for a card of a page. */
export const unwaiting = (card: Card): Card => put(put(card, "when", undefined), "closes", undefined);

/** They are seen again: where they were, or where there is room now. */
export const showItems = (ids: readonly string[]): Change<Screen> =>
  inTurn(...ids.map((id) => onItem(id, (item, doc) => settled(doc, put(item, "off", undefined)))));

/** Where something is pinned: on an edge and so many px across it, or in these cells. */
export type Where = { edge: Edge; size: number } | { at: At };
export const pinnedAt = (card: Card, where: Where): Pinned => ({
  ...bare(unwaiting(card) as unknown as Pinned),
  ...where,
});

/** Cards of a page are pinned, with their ids and all that was chosen for them. */
export const pinCards =
  (page: string, all: ReadonlyMap<string, Where>): Change<Screen> =>
  (doc) => {
    const own = doc.pages.find(({ id }) => id === page)?.cards.filter(({ id }) => all.has(id)) ?? [];
    if (own.length < all.size || own.some(({ locked }) => locked)) return undefined;
    const items = own.map((card) => pinnedAt(card, all.get(card.id) as Where));
    return inTurn(
      onPage(page, (cards) => cards.filter((card) => !own.includes(card))),
      addItems(items),
    )(doc);
  };

/** A pinned widget is a card of that page again, in these cells. `most`: so many a page can have. */
export const unpin =
  (page: string, to: readonly Lying[], most: number): Change<Screen> =>
  (doc) => {
    const items = to.map(({ id }) => doc.pinned?.find((one) => one.id === id));
    if (items.some((one) => !one?.widget || one.locked)) return undefined;
    const come = items.map((item, i) => ({ ...bare(item as Pinned), at: to[i]?.at }) as unknown as Card);
    return inTurn(
      removeItems(to.map(({ id }) => id)),
      onPage(page, (cards) => (cards.length + come.length > most ? undefined : [...cards, ...come])),
    )(doc);
  };

/** To an edge, or to cells of the page. What is said only of the other way goes. */
export const moveTo = (id: string, where: Where): Change<Screen> =>
  onItem(id, (item, doc) => {
    if ("edge" in where) {
      if (item.edge === where.edge) return item;
      return { ...put(item, "at", undefined), ...where };
    }
    if (item.at) return item;
    const rest = (["edge", "size", "inset", "drawer"] as const).reduce((now, key) => put(now, key, undefined), item);
    return settled(doc, { ...rest, ...where });
  });

/** Whether it takes its room off the page, or lies over it. */
export const setFloats = (id: string, isOver: boolean): Change<Screen> =>
  onItem(id, (item) => {
    if (floats(item) === isOver) return item;
    // Only what lies over the page can hide until it is swiped in.
    return isOver ? { ...item, mode: "float" } : put(put(item, "drawer", undefined), "mode", undefined);
  });

/** Whether that page has what is pinned. What would take the room from cards that are there floats from then on. */
export const setLayerOn =
  (page: string, isThere: boolean): Change<Screen> =>
  (doc) => {
    const next = withPage(page, (now) => put(now, "pinned", isThere ? undefined : false))(doc);
    const own = (next?.pinned ?? []).map(
      (item): Pinned => (next && isWorse(next, item, item, doc) ? { ...item, mode: "float" } : item),
    );
    return next && withPinned(next, own);
  };

/** Only on these pages. Undefined: on all. */
export const setPages = (id: string, pages: readonly string[] | undefined): Change<Screen> =>
  onItem(id, (item) =>
    pages?.length === 0 || same(item.pages, pages) ? undefined : put(item, "pages", pages as Pinned["pages"]),
  );

/** To an edge, before another one there or behind all of them. */
export const orderOn =
  (id: string, where: { edge: Edge; size: number }, before: string | undefined): Change<Screen> =>
  (doc) => {
    const all = doc.pinned ?? [];
    const was = all.find((one) => one.id === id);
    if (!was || was.locked || (before !== undefined && !all.some((one) => one.id === before))) return undefined;
    const item = moveTo(id, where)(doc)?.pinned?.find((one) => one.id === id);
    if (!item) return undefined;
    const others = all.filter((one) => one !== was);
    const isBeside = (one: Pinned) => one.edge === item.edge && floats(one) === floats(item);
    // Behind the last one there. Alone on its edge it stays where it is among all: that says which of two edges has the corner.
    const last = others.findLastIndex(isBeside);
    const at =
      before !== undefined ? others.findIndex((one) => one.id === before) : last < 0 ? all.indexOf(was) : last + 1;
    const next = others.toSpliced(at, 0, item);
    return same(next, all) ? undefined : withPinned(doc, next);
  };

/** Off it is still in the file, with all that is on it. */
export const railItem: Pinned = {
  id: "rail",
  name: "Pages",
  edge: "left",
  mode: "room",
  size: 80,
  rail: [{ pages: true }],
};

/** What a second rail can begin with. */
export type Begins = "together" | "keys" | "empty";
export const OPPOSITE: Record<Edge, Edge> = { left: "right", right: "left", top: "bottom", bottom: "top" };

/** A second rail, on the edge opposite the first one and as wide as that. */
export function secondRail(first: Pinned | undefined, page: string, begins: Begins): Pinned {
  const { edge, size = railItem.size, inset } = first ?? {};
  const rail: Record<Begins, Pinned["rail"]> = {
    together: [{ pages: true, which: "together" }],
    keys: [newKey(page), ...ownKeys],
    empty: [newKey(page)],
  };
  return {
    id: "second-rail",
    edge: edge ? OPPOSITE[edge] : "right",
    mode: "room",
    size,
    ...(inset && { inset }),
    rail: rail[begins],
  };
}

/** What opens a page that isn't on that screen would have it refused. A key of a rail with nothing to do isn't one: see `railOn`. */
function withoutLost<T extends object>(one: T, pages: ReadonlySet<string>): T {
  let next = one;
  for (const key of ["tap", "hold"] as const) {
    const does: unknown = (one as Record<string, unknown>)[key];
    if (does !== undefined && opensOf(does).some((page) => !pages.has(page))) next = put(next, key as never, undefined);
  }
  return next;
}
function opensOf(node: unknown): string[] {
  if (typeof node !== "object" || node === null) return [];
  return Object.entries(node).flatMap(([key, one]) =>
    key === "page" && typeof one === "string" ? [one] : opensOf(one),
  );
}

/** What of a rail works on a screen with these pages. */
const railOn = (rail: NonNullable<Pinned["rail"]>, pages: ReadonlySet<string>): RailItem[] =>
  rail.map((one) => withoutLost(one, pages)).filter((one) => !("title" in one) || one.tap !== undefined);

/** Whether it is on any page that this screen has. */
export const hasPage = ({ pages: on }: Pinned, { pages }: Screen): boolean =>
  !on || on.some((page) => pages.some(({ id }) => id === page));

/**
 * What is pinned on another screen of this size, instead of what is pinned here. Of what is only on some pages, only what has one here.
 * `left`: what has no room here. Without `next` there would be nothing of it.
 */
export function layerOn({ pinned = [], grid }: Screen, doc: Screen): { next?: Screen; left: Pinned[] } {
  const pages = new Set(doc.pages.map(({ id }) => id));
  const left: Pinned[] = [];
  let next = withPinned(doc, []);
  for (const item of pinned.filter((one) => hasPage(one, doc))) {
    const on = item.pages?.filter((page) => pages.has(page));
    const own = withoutLost(on ? put(item, "pages", on as Pinned["pages"]) : item, pages);
    const rail = own.rail && (railOn(own.rail, pages) as Pinned["rail"]);
    if (rail?.length === 0) {
      left.push(item);
      continue;
    }
    const at = own.at && inGrid(own.at, grid, doc.grid);
    const more = addItems([{ ...own, ...(rail && { rail }), ...(at && { at }) }])(next);
    if (more) next = more;
    else left.push(item);
  }
  return next.pinned ? { next, left } : { left };
}
export const layerFrom =
  (from: Screen): Change<Screen> =>
  (doc) =>
    layerOn(from, doc).next;

/** About the same place in a grid of other cells. */
function inGrid([x, y, w, h]: At, from: Screen["grid"], to: Screen["grid"]): At {
  const [across, down] = [to.columns / from.columns, to.rows / from.rows];
  const [width, height] = [Math.max(1, Math.round(w * across)), Math.max(1, Math.round(h * down))];
  const left = Math.min(Math.round(x * across), to.columns - width);
  return [left, Math.min(Math.round(y * down), to.rows - height), width, height];
}
