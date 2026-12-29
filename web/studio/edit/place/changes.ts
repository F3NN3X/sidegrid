// What a drop does to the document. It is only done when nothing lies on another after it: somebody else can have changed the page since.
import { own } from "../../../engine/own.ts";
import type { Card, Page, Screen } from "../../../formats/types.ts";
import { goesOut, meets, onPage, pinnedOn } from "../../draw/cards.ts";
import { idsOf, newId } from "../../draw/ids.ts";
import { WEB_PAGE } from "../../editor.ts";
import type { Change } from "../../files/document.ts";
import { addPage } from "../pages/changes.ts";
import type { At, Lying } from "./rules.ts";

/** Whether none of these cards lies on anything now, or sticks out of the page further than it did. */
function areFree(screen: Screen, was: Page, cards: Card[], ids: string[]): boolean {
  const shown = cards.filter((card) => !card.off);
  const pinned = pinnedOn(screen, was);
  return ids.every((id) => {
    const card = shown.find((one) => one.id === id);
    const others = shown.filter((one) => one !== card).map(({ at }) => at);
    if (!card || goesOut(screen.grid, card.at, was.cards.find((one) => one.id === id)?.at)) return false;
    return ![...others, ...pinned].some((at) => meets(at, card.at));
  });
}

/** The page's cards with these in their new cells, when each of them is there and none is locked. */
function withPlaces(cards: Card[], to: readonly Lying[]): Card[] | undefined {
  const places = new Map(to.map(({ id, at }) => [id, at]));
  if (!to.every(({ id }) => cards.some((card) => card.id === id && !card.locked))) return undefined;
  return cards.map((card) => {
    const at = places.get(card.id);
    return at ? { ...card, at } : card;
  });
}

/** Gives cards other cells, all in one. */
export const placeCards = (page: string, to: readonly Lying[]): Change<Screen> =>
  onPage(page, (cards, doc, own) => {
    const next = withPlaces(cards, to);
    const ids = to.map(({ id }) => id);
    return next && areFree(doc, own, next, ids) ? next : undefined;
  });

interface Added extends Pick<Card, "settings" | "connection"> {
  widget: string;
  at: At;
  /** The cards that make room for it. */
  others?: readonly Lying[];
  /** The card whose place it takes. */
  instead?: string;
}

/** What a new card has that one from before doesn't get by itself: that would put something on it nobody asked for. */
const ON_NEW: Readonly<Record<string, Card["settings"]>> = { [WEB_PAGE]: { full: true } };
export const settingsOfNew = (widget: string): Card["settings"] => own(ON_NEW, widget);

/** Puts a new card on a page, the last one of its cards. */
export const addCard = (
  page: string,
  { widget, at, others = [], instead, settings = settingsOfNew(widget), connection }: Added,
): Change<Screen> =>
  onPage(page, (cards, doc, was) => {
    const placed = withPlaces(cards, others);
    if (!placed || (instead !== undefined && !placed.some(({ id, locked }) => id === instead && !locked)))
      return undefined;
    const name = widget.split("/").at(-1) ?? widget;
    const taken = idsOf(doc, "cards");
    const id = taken.has(name) ? newId(name, taken) : name;
    const card: Card = { id, widget, at, ...(settings && { settings }), ...(connection && { connection }) };
    const next = [...placed.filter(({ id }) => id !== instead), card];
    const ids = [card.id, ...others.map(({ id }) => id)];
    return areFree(doc, was, next, ids) ? next : undefined;
  });

/** The same on a new page behind the others. */
export const onNewPage =
  (card: Added): Change<Screen> =>
  (doc) => {
    const next = addPage(doc);
    const id = next?.pages.at(-1)?.id;
    return next && id ? addCard(id, card)(next) : undefined;
  };
