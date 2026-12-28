// Groups of pages: a first page and those `under` it, and the keys that switch between them. Each change finds its pages by id, and is one
// step to undo. Pure.
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Page, Pinned, RailItem, RailPages, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { addItems, inTurn, moveTo, OPPOSITE, onItem, railItem, secondRail, showItems } from "../pinned/changes.ts";
import { acrossOf, type Edge, firstRailOf, hasPages } from "../pinned/items.ts";
import { addPage, listed, orderPage, railPage, setUnder } from "./changes.ts";

/** The first page of the group it is in, or itself. */
export const firstOf = (page: Page, pages: readonly Page[]): Page => pageOver(page, pages) ?? page;
export const isFirst = (page: Page, pages: readonly Page[]): boolean => pagesUnder(page, pages).length > 0;
export const isGrouped = (page: Page, pages: readonly Page[]): boolean =>
  isFirst(page, pages) || pageOver(page, pages) !== undefined;

const isKeys = (item: RailItem): item is RailPages => "pages" in item && item.which === "together";
const railsOf = ({ pinned = [] }: Screen): Pinned[] => pinned.filter((item) => hasPages(item, "together"));
/** The rail with the keys of the groups: one that is shown, or else one that is hidden. */
export const groupRailOf = (screen: Screen): Pinned | undefined => {
  const all = railsOf(screen);
  return all.find(({ off }) => !off) ?? all[0];
};
/** Whether there is something else on it, such as a key of the user's own. That is no matter of the groups. */
export const isShared = ({ rail }: Pinned): boolean =>
  (rail ?? []).some((one) => !("pages" in one) && !("space" in one));

/** Where a page has its key, in words. One in a group has none on the page rail, so there it is only about the group's. */
export const keysWith = (page: Page, pages: readonly Page[]): string =>
  pageOver(page, pages)
    ? "the group's buttons"
    : isFirst(page, pages)
      ? "the rail and the group's buttons"
      : "the rail";

const asItIs: Change<Screen> = (doc) => doc;
const find = (doc: Screen, id: string) => doc.pages.find((one) => one.id === id);
const withKey =
  (id: string): Change<Screen> =>
  (doc) =>
    find(doc, id)?.rail === false ? railPage(id, true)(doc) : doc;

/** Has anything pinned to that edge, or the island there. */
export const isEdgeTaken = ({ pinned = [], island }: Screen, edge: Edge): boolean =>
  pinned.some((item) => item.edge === edge && !item.off) ||
  (island !== undefined && !island.off && (island.edge ?? "top") === edge);

/** The edge opposite the rail there is. */
export const acrossFrom = (screen: Screen): Edge => {
  const edge = firstRailOf(screen)?.edge;
  return edge ? OPPOSITE[edge] : "right";
};
/** Where the keys come by themselves: opposite the rail, or on an edge where nothing is yet. With none free it is opposite all the same. */
export function edgeForKeys(screen: Screen): Edge {
  const own = firstRailOf(screen)?.edge;
  const opposite = acrossFrom(screen);
  const all: Edge[] = [opposite, "right", "left", "bottom", "top"];
  return all.find((edge) => edge !== own && !isEdgeTaken(screen, edge)) ?? opposite;
}

const keysOn =
  (edge: Edge): Change<Screen> =>
  (doc) => {
    const first = firstRailOf(doc);
    const size = acrossOf(doc, edge, undefined, first?.size ?? railItem.size);
    // With names where the page rail has them, so the two are read alike.
    const hasNames = first?.rail?.some((item) => "pages" in item && item.labels);
    const rail: Pinned["rail"] = [{ pages: true, which: "together", ...(hasNames && { labels: true }) }];
    return addItems([{ ...secondRail(first, "", "together"), edge, size, rail }])(doc);
  };
/** Only where there is no such rail yet: one that is hidden stays so. A screen that can have nothing more pinned goes without. */
const keysCome: Change<Screen> = (doc) => (groupRailOf(doc) ? doc : (keysOn(edgeForKeys(doc))(doc) ?? doc));

export type KeysAt = Edge | "none";
/** Undefined: they are in place, on no edge. */
export function keysAt(screen: Screen): KeysAt | undefined {
  const rail = groupRailOf(screen);
  return !rail || rail.off ? "none" : rail.edge;
}
/** The keys of the groups on a rail of their own, that looks as the one they are on. */
const alone = (rail: Pinned): Pinned => ({
  ...put(put(put(rail, "name", undefined), "locked", undefined), "off", undefined),
  id: "second-rail",
  rail: rail.rail?.filter(isKeys) as Pinned["rail"],
});
const takeKeysOff = (id: string): Change<Screen> =>
  onItem(id, (item) => ({ ...item, rail: item.rail?.filter((one) => !isKeys(one)) as Pinned["rail"] }));

/** A rail with nothing else on it is hidden. From another one only the keys go, onto a hidden rail: that they aren't wanted has to be known. */
const hideKeys =
  (rail: Pinned): Change<Screen> =>
  (doc) => {
    if (!isShared(rail)) return onItem(rail.id, (item) => put(item, "off", true))(doc);
    const next = takeKeysOff(rail.id)(doc);
    if (!next || groupRailOf(next)) return next;
    // A screen with no room for one more thing has none for keys that come by themselves either.
    return addItems([{ ...alone(rail), off: true }])(next) ?? next;
  };

/**
 * Has the keys on that edge, or none. Without any they are still in the file, on a hidden rail, so they don't come by themselves again.
 * A rail that is shown with other things on it isn't moved: that is for the user, at the rail itself.
 */
export const setKeysAt =
  (to: KeysAt): Change<Screen> =>
  (doc) => {
    if (to === "none")
      return inTurn(
        asItIs,
        ...railsOf(doc)
          .filter(({ off }) => !off)
          .map(hideKeys),
      )(doc);
    const rail = groupRailOf(doc);
    if (!rail) return keysOn(to)(doc);
    const size = acrossOf(doc, to, undefined, rail.size);
    const place = { edge: to, size };
    if (!isShared(rail)) return inTurn(showItems([rail.id]), moveTo(rail.id, place))(doc);
    if (!rail.off) return doc;
    // What else is on it stays hidden.
    return inTurn(takeKeysOff(rail.id), addItems([{ ...put(alone(rail), "at", undefined), ...place }]))(doc);
  };

/** One page into the group of `first`, and with it those of its own group. It has its key there, also when it was hidden before. */
const join =
  (id: string, first: string, before: string | undefined): Change<Screen> =>
  (doc) => {
    const [page, top] = [find(doc, id), find(doc, first)];
    if (!page || !top || page === top || pageOver(top, doc.pages)) return undefined;
    const own = pagesUnder(page, doc.pages).map((one) => one.id);
    const all = [id, ...own];
    return inTurn(
      ...own.map((one) => setUnder(one, undefined)),
      ...all.map((one) => setUnder(one, first)),
      ...(before === undefined ? [] : all.map((one) => orderPage(one, before))),
      withKey(id),
      // Without its own key nobody would come back to it from the others.
      isFirst(top, doc.pages) ? asItIs : withKey(first),
    )(doc);
  };

/** Puts pages into the group of `first`, before one that is there or behind all. The keys to switch come with it, when there are none yet. */
export const putInGroup =
  (ids: readonly string[], first: string, before?: string): Change<Screen> =>
  (doc) => {
    // Those of a group whose first page goes come along with that.
    const own = ids.filter((id) => {
      const page = find(doc, id);
      const over = page && pageOver(page, doc.pages);
      return id !== first && !(over && ids.includes(over.id));
    });
    return own.length === 0 ? doc : inTurn(...own.map((id) => join(id, first, before)), keysCome)(doc);
  };

/** They stand by themselves again, each with a key on the page rail as any page has it: what was hidden was the one in the group. */
export const takeOut = (ids: readonly string[]): Change<Screen> =>
  inTurn(...ids.flatMap((id) => [setUnder(id, undefined), withKey(id)]));

/** The group of `first` has these pages, and no others. */
export const setGroup =
  (first: string, ids: readonly string[]): Change<Screen> =>
  (doc) => {
    const top = find(doc, first);
    if (!top) return undefined;
    const now = pagesUnder(top, doc.pages).map(({ id }) => id);
    return inTurn(
      takeOut(now.filter((id) => !ids.includes(id))),
      // In the order the pages have, whichever was chosen first.
      putInGroup(
        doc.pages.map(({ id }) => id).filter((id) => ids.includes(id) && !now.includes(id)),
        first,
      ),
    )(doc);
  };

/** A new page, the last one of the group of `first`. */
export const addToGroup =
  (first: string): Change<Screen> =>
  (doc) => {
    const next = addPage(doc);
    const made = next?.pages.at(-1);
    return next && made && putInGroup([made.id], first)(next);
  };

/** Where a page is let go: before that one, or behind all. `into`: in the group of that page. */
export interface Spot {
  into?: string;
  before?: string;
}

export const dropPage =
  (id: string, { into, before }: Spot): Change<Screen> =>
  (doc) => {
    const page = find(doc, id);
    if (!page || into === id) return undefined;
    const over = pageOver(page, doc.pages)?.id;
    if (into === over) return orderPage(id, before)(doc);
    if (into !== undefined) return putInGroup([id], into, before)(doc);
    return inTurn(takeOut([id]), orderPage(id, before))(doc);
  };

/** A page as it is drawn, in the order they are drawn in. */
export interface Tile {
  id: string;
  left: number;
  right: number;
  top: number;
  bottom: number;
}
/** What is seen of them in that box, and the point moved to where something is seen: beyond an end that goes on out of sight nothing is meant. */
export function seenIn(tiles: readonly Tile[], box: Omit<Tile, "id">, x: number, y: number) {
  const cut = (one: Tile): Tile => ({
    id: one.id,
    left: Math.max(one.left, box.left),
    right: Math.min(one.right, box.right),
    top: Math.max(one.top, box.top),
    bottom: Math.min(one.bottom, box.bottom),
  });
  const isMore = (is: (one: Tile) => boolean) => tiles.some(is);
  return {
    tiles: tiles.map(cut).filter((one) => one.right > one.left && one.bottom > one.top),
    x: Math.min(
      Math.max(x, isMore(({ left }) => left < box.left - 1) ? box.left : x),
      isMore(({ right }) => right > box.right + 1) ? box.right - 1 : x,
    ),
    y: Math.min(
      Math.max(y, isMore(({ top }) => top < box.top - 1) ? box.top : y),
      isMore(({ bottom }) => bottom > box.bottom + 1) ? box.bottom - 1 : y,
    ),
  };
}

/** So much of a page at each side is for what comes beside it, and the rest is the page itself. */
const SIDE = 0.25;

/** What it means to let the page `id` go there. Everywhere in a group is in the group. */
export function spotAt(pages: readonly Page[], id: string, tiles: readonly Tile[], x: number, y: number): Spot {
  const byId = (id: string | undefined) => pages.find((one) => one.id === id);
  const hit = tiles.find((one) => x >= one.left && x < one.right && y >= one.top && y < one.bottom);
  const page = byId(hit?.id);
  if (!hit || !page) {
    const next = byId(tiles.find((one) => y < one.top || (y < one.bottom && x < one.left))?.id);
    return next ? { into: pageOver(next, pages)?.id, before: next.id } : {};
  }
  const far = (x - hit.left) / (hit.right - hit.left);
  const over = pageOver(page, pages);
  const after = (among: readonly Page[]) => among[among.indexOf(page) + 1]?.id;
  if (over) return { into: over.id, before: far < 0.5 ? page.id : after(pagesUnder(over, pages)) };
  if (far < SIDE) return { before: page.id };
  const under = pagesUnder(page, pages);
  if (under.length === 0 && far > 1 - SIDE) return { before: after(listed(pages)) };
  // One that is there already becomes the first of those behind this one.
  return { into: page.id, before: under.some((one) => one.id === id) ? under[0]?.id : undefined };
}

/** How a spot is shown: a line at a side of a page or of a whole group, by its first page, and the group that it is in. */
export function marksOf(
  pages: readonly Page[],
  { into, before }: Spot,
): { line?: string; side?: "before" | "after"; into?: string } {
  if (before !== undefined) return { line: before, side: "before", into };
  const beside = listed(pages, into);
  const last = beside.at(-1);
  return { ...(last && { line: last.id, side: "after" }), into };
}
