// What is done with several cards at once. Each is one change, so one undo takes all of it back, and each is done whole or not at all: it
// looks at the page as it is then, because somebody else can have changed that since.
import type { Card, Page, Pinned, Screen } from "../../../formats/types.ts";
import { onPage, pinnedOn } from "../../draw/cards.ts";
import { idsOf, newId } from "../../draw/ids.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { same } from "../../files/parts.ts";
import { addPage } from "../pages/changes.ts";
import { lyingOf } from "../place/ground.ts";
import { comeAll, type Lying } from "../place/rules.ts";

/** As many as a page can have. */
export const MOST_CARDS = 80;

/** Where these cards would lie on a page, or how many of them have room there. One that isn't shown needs none. */
export function comeOn(screen: Screen, page: Page, cards: readonly Card[]): { to: Lying[] } | { fit: number } {
  const free = MOST_CARDS - page.cards.length;
  const shown = cards.filter((card) => !card.off);
  const ground = {
    ...screen.grid,
    cards: page.cards.filter((card) => !card.off).map(lyingOf),
    pinned: pinnedOn(screen, page),
    works: () => true,
  };
  const found = comeAll(ground, shown.map(lyingOf));
  if ("to" in found && cards.length <= free) return found;
  const fit = ("to" in found ? found.to.length : found.fit) + cards.length - shown.length;
  return { fit: Math.max(0, Math.min(fit, free)) };
}

const withPlaces = (cards: readonly Card[], to: readonly Lying[]): Card[] =>
  cards.map((card) => ({ ...card, at: to.find(({ id }) => id === card.id)?.at ?? card.at }));

/** To another page, with their ids and all that was chosen. */
export const moveCards =
  (from: string, page: string, ids: readonly string[]): Change<Screen> =>
  (doc) => {
    const cards = doc.pages.find(({ id }) => id === from)?.cards.filter(({ id }) => ids.includes(id)) ?? [];
    const target = doc.pages.find(({ id }) => id === page);
    if (from === page || !target || cards.length < ids.length || cards.some(({ locked }) => locked)) return undefined;
    const found = comeOn(doc, target, cards);
    if (!("to" in found)) return undefined;
    const come = withPlaces(cards, found.to);
    const pages = doc.pages.map((one) => {
      if (one === target) return { ...one, cards: [...one.cards, ...come] };
      return one.id === from ? { ...one, cards: one.cards.filter(({ id }) => !ids.includes(id)) } : one;
    });
    return { ...doc, pages: pages as Screen["pages"] };
  };

/** Others like these, each with an id of its own on the whole screen. A copy is seen and can be moved, whatever the first one is. */
export const copyCards = (page: string, cards: readonly Card[]): Change<Screen> =>
  onPage(page, (there, doc, own) => {
    const taken = idsOf(doc, "cards");
    const copies = cards.map(({ locked: _, off: __, ...card }) => {
      const id = taken.has(card.id) ? newId(card.id, taken) : card.id;
      taken.add(id);
      return { ...card, id };
    });
    const found = comeOn(doc, own, copies);
    return "to" in found && copies.length > 0 ? [...there, ...withPlaces(copies, found.to)] : undefined;
  });

/** A new page behind the others, and this done with it. */
export const onNewPage =
  (change: (page: string) => Change<Screen>): Change<Screen> =>
  (doc) => {
    const next = addPage(doc);
    const page = next?.pages.at(-1);
    return next && page && change(page.id)(next);
  };

/** What somebody else took away meanwhile is away. One that was locked meanwhile stays, and so do all. */
export const removeCards = (page: string, ids: readonly string[]): Change<Screen> =>
  onPage(page, (cards) => {
    const own = cards.filter(({ id }) => ids.includes(id));
    return own.length === 0 || own.some(({ locked }) => locked)
      ? undefined
      : cards.filter((card) => !own.includes(card));
  });

/** Changes each of these, on whatever page it is, or pinned. */
export const onCards =
  (ids: readonly string[], change: (card: Card) => Card): Change<Screen> =>
  (doc) => {
    const isPinned = doc.pinned?.some(({ id }) => ids.includes(id));
    if (!isPinned && !doc.pages.some(({ cards }) => cards.some(({ id }) => ids.includes(id)))) return undefined;
    const pinned = doc.pinned?.map((one) =>
      ids.includes(one.id) ? (change(one as unknown as Card) as unknown as Pinned) : one,
    );
    const pages = doc.pages.map((page) =>
      page.cards.some(({ id }) => ids.includes(id))
        ? { ...page, cards: page.cards.map((card) => (ids.includes(card.id) ? change(card) : card)) }
        : page,
    );
    return { ...doc, pages: pages as Screen["pages"], ...(isPinned && { pinned }) };
  };

export const lockCards = (ids: readonly string[], isLocked: boolean) =>
  onCards(ids, (card) => put(card, "locked", isLocked || undefined));

/** They leave their room to others. */
export const hideCards = (ids: readonly string[]) => onCards(ids, (card) => ({ ...card, off: true }));

/**
 * Where hidden cards of a page would lie: where they were, or where there is room now. A locked one only where it was, and `taken` are
 * those that can't lie there. Or how many have room.
 */
export function showOn(
  screen: Screen,
  page: Page,
  cards: readonly Card[],
): { to: Lying[] } | { fit: number } | { taken: Card[] } {
  const come = cards.map((card) => put(card, "off", undefined));
  const there = page.cards.filter(({ id }) => !cards.some((one) => one.id === id));
  const [locked, free] = [come.filter((card) => card.locked), come.filter((card) => !card.locked)];
  const taken: Card[] = [];
  for (const card of locked) {
    const found = comeOn(screen, { ...page, cards: there }, [card]);
    if ("to" in found && same(found.to[0]?.at, card.at)) there.push(card);
    else taken.push(card);
  }
  if (taken.length > 0) return { taken };
  const found = comeOn(screen, { ...page, cards: there }, free);
  return "to" in found ? { to: [...locked.map(lyingOf), ...found.to] } : { fit: locked.length + found.fit };
}

/** They are where `showOn` says. */
export const showCards = (page: string, ids: readonly string[]): Change<Screen> =>
  onPage(page, (cards, doc, own) => {
    const come = cards.filter(({ id, off }) => off && ids.includes(id));
    const found = showOn(doc, own, come);
    if (come.length === 0 || !("to" in found)) return undefined;
    const shown = withPlaces(come, found.to).map((card) => put(card, "off", undefined));
    return cards.map((card) => shown.find(({ id }) => id === card.id) ?? card);
  });
