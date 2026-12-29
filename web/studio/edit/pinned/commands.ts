// What can be done with what is pinned, and pinning itself: the same by a key, the right button and the panel. What can't be done is said.
import { flushSync } from "react-dom";
import type { Card, Pinned, Screen } from "../../../formats/types.ts";
import type { MenuItem } from "../../../ui/menu.tsx";
import { boxesOn } from "../../draw/boxes.ts";
import { leastOf, roomOn, usualSize } from "../../draw/room.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { say } from "../../frame/messages.tsx";
import type { Thing } from "../../pick/widget/thing.ts";
import { type Editing, nameOfAll, titleOf } from "../editing.ts";
import { settingsOfNew } from "../place/changes.ts";
import { focusCard } from "../place/drag.ts";
import type { Lying } from "../place/rules.ts";
import { comeOn, MOST_CARDS } from "../several/changes.ts";
import { areLocked, run } from "../several/commands.ts";
import {
  addItems,
  type Begins,
  bare,
  inTurn,
  MOST,
  moveTo,
  pinCards,
  railItem,
  removeItems,
  secondRail,
  showItems,
  unpin,
  unwaiting,
  type Where,
} from "./changes.ts";
import { acrossOf, EDGES, type Edge, edgeOf, firstRailOf, floats, inWayOf, isRail, railOf } from "./items.ts";

type Cards = readonly Card[];
const BACK = "Press Ctrl+Z to undo.";
export const ON: Record<Edge, string> = {
  left: "on the left",
  right: "on the right",
  top: "at the top",
  bottom: "at the bottom",
};

/** Where a widget goes on an edge, as large as it needs to be there. */
export const onThe = (edit: Editing, edge: Edge, widget: string | undefined): Where => ({
  edge,
  size: acrossOf(edit.screen, edge, widget === undefined ? undefined : leastOf(edit, widget)),
});

/** Says which of these have a swipe or a condition that they lose when they are pinned. */
function lost(edit: Editing, cards: Cards): string {
  const whose = (what: string, those: Cards) =>
    cards.length === 1 ? `its ${what}` : `the ${what} of ${those.map((card) => titleOf(card, edit)).join(", ")}`;
  const swiped = cards.filter(({ swipe }) => typeof swipe === "object");
  const waiting = cards.filter(({ when }) => when !== undefined);
  return [
    swiped.length > 0 && `Pinning removes ${whose("swipe", swiped)}. Pinned items don't support swipe actions.`,
    waiting.length > 0 && `Pinning removes ${whose("condition", waiting)}. Pinned items are always shown.`,
  ]
    .filter(Boolean)
    .join(" ");
}

/** Pins cards of the page to an edge, or where they lie, and goes on with them there. */
function pin(edit: Editing, cards: Cards, to: Edge | undefined) {
  const { screen, page } = edit;
  const ids = cards.map(({ id }) => id);
  const where = new Map(cards.map((card) => [card.id, to ? onThe(edit, to, card.widget) : { at: card.at }] as const));
  const change = pinCards(page.id, where);
  const next = change(screen);
  if (!next) return say(`There is no room for that. A screen has ${MOST} pinned items at most.`);
  const isOver = next.pinned?.some((item) => ids.includes(item.id) && item.at && floats(item));
  const how = to ? ON[to] : "in place";
  const over = isOver ? " Overlaps widgets on other pages." : "";
  const less = lost(edit, cards);
  if (run(edit, change, `${nameOfAll(cards, edit)} pinned ${how}, on every page.${over}${less && ` ${less}`} ${BACK}`))
    edit.toLayer(true, ids);
}

/** Whether they can be pinned at all: when not, that is said. */
export const canPin = (edit: Editing, cards: Cards) => !areLocked(edit, cards, "pinned");

/** Where cards of the page can be pinned. */
export const placesFor = (edit: Editing, cards: Cards): MenuItem[] => [
  ...EDGES.map(({ value, title }) => ({ id: value, title, onChoose: () => pin(edit, cards, value) })),
  "line",
  { id: "place", title: "Current position", onChoose: () => pin(edit, cards, undefined) },
];

/** As cards of a page: a rail can't be one, and what was on an edge has the size of its widget there. */
export function asPageCards(edit: Editing, cards: Cards): Card[] {
  const boxes = boxesOn(edit);
  return cards
    .filter((card) => !isRail(card))
    .map((card) => {
      const [w, h] = usualSize(edit, boxes, card.widget);
      return { ...bare(card as unknown as Pinned), at: edgeOf(card) ? [0, 0, w, h] : card.at } as unknown as Card;
    });
}

/** Puts pinned widgets onto the page that is seen, and goes on with them there. */
export function unpinHere(edit: Editing, cards: Cards) {
  const { screen, page } = edit;
  const name = nameOfAll(cards, edit);
  if (cards.some(isRail)) return say("A page rail can only be pinned. Ctrl+H hides it.");
  if (cards.length === 0 || areLocked(edit, cards, "unpinned")) return;
  const ids = cards.map(({ id }) => id);
  const without = removeItems(ids)(screen) ?? screen;
  const come = asPageCards(edit, cards);
  const found = comeOn(without, page, come);
  let to: Lying[] | undefined = "to" in found ? found.to : undefined;
  const [one] = come;
  if (to) to = come.map(({ id, at }) => to?.find((lying) => lying.id === id) ?? { id, at });
  else if (one && come.length === 1 && page.cards.length < MOST_CARDS) {
    const at = roomOn({ ...edit, screen: without }, boxesOn({ ...edit, screen: without }), page, one.widget);
    if (at) to = [{ id: one.id, at }];
  }
  if (!to) return say(`There is no room for ${name} on ${page.title}. Go to another page, and unpin it there.`);
  if (run(edit, unpin(page.id, to, MOST_CARDS), `${name} is only on ${page.title} now. ${BACK}`))
    edit.toLayer(false, ids);
}

/** An item from what was copied, or from a card that was. */
function asItem(card: Card, { pages }: Screen): Pinned {
  const item = unwaiting(card) as unknown as Pinned;
  let own = item.edge ? put(item, "at", undefined) : item;
  if (item.rail) own = put(own, "widget", undefined);
  for (const key of ["off", "locked"] as const) own = put(own, key, undefined);
  own = put(own as Pinned & Pick<Card, "swipe">, "swipe", undefined);
  const on = item.pages?.filter((page) => pages.some(({ id }) => id === page));
  return put(own, "pages", on?.length ? (on as Pinned["pages"]) : undefined);
}

/** Pins copies, and goes on with those. */
export function bringPinned(edit: Editing, cards: Cards) {
  const words = [cards.length > 1 && `${cards.length} widgets are pinned.`, lost(edit, cards)]
    .filter(Boolean)
    .join(" ");
  choose(edit, addItems(cards.map((card) => asItem(card, edit.screen))), words && `${words} ${BACK}`);
}

/** Does it, and chooses what is new. */
function choose(edit: Editing, change: Change<Screen>, words: string): string | undefined {
  const { file, screen } = edit;
  const before = new Set(screen.pinned?.map(({ id }) => id));
  if (!change(screen)) {
    say(`There is no room for it among what is pinned. A screen has ${MOST} pinned items at most.`);
    return undefined;
  }
  if (!run(edit, change, words)) return undefined;
  const made = file.state().doc?.pinned?.flatMap(({ id }) => (before.has(id) ? [] : [id])) ?? [];
  flushSync(() => edit.pick(made));
  if (made[0]) focusCard(made[0]);
  return made[0];
}

const nameFor = (widget: string) => widget.split("/").at(-1) ?? widget;

/** A new item for a widget, wherever it is put. */
export const itemOf = ({ widget, settings = settingsOfNew(widget), connection }: Thing, where: Where): Pinned =>
  ({
    id: nameFor(widget),
    widget,
    ...(settings && { settings }),
    ...(connection && { connection }),
    ...where,
  }) as Pinned;

/** Pins something new. `instead`: what goes for it. Its id, when it was done. */
export function pinNew(
  edit: Editing,
  item: Pinned,
  { instead, before }: { instead?: string; before?: Change<Screen> } = {},
) {
  const change = inTurn(
    before ?? ((doc) => doc),
    instead === undefined ? (doc) => doc : removeItems([instead]),
    addItems([item]),
  );
  return choose(edit, change, "");
}

/** The page rail: a new one, or the one there is, shown again. */
export function pinRail(edit: Editing) {
  const rail = railOf(edit.screen);
  if (!rail) return pinNew(edit, railItem);
  if (rail.off) run(edit, showItems([rail.id]), "The page rail is shown again.");
  flushSync(() => edit.choose(rail.id));
  focusCard(rail.id);
  return rail.id;
}

/** One more rail, opposite the page rail. */
export const pinSecond = (edit: Editing, begins: Begins) =>
  pinNew(edit, secondRail(firstRailOf(edit.screen), edit.page.id, begins));

/** To an edge or into cells, from the panel. In place it is as large as its widget usually is, or a rail as it was. */
export function putWhere(edit: Editing, item: Pinned, to: Edge | undefined) {
  if (to) {
    const least = item.widget ? leastOf(edit, item.widget) : undefined;
    return edit.file.change(
      moveTo(item.id, {
        edge: to,
        size: item.edge ? acrossOf(edit.screen, to, least, item.size) : acrossOf(edit.screen, to, least),
      }),
    );
  }
  const { columns, rows } = edit.screen.grid;
  const isFlat = item.edge === "top" || item.edge === "bottom";
  const [w, h] = item.widget
    ? usualSize(edit, boxesOn(edit), item.widget)
    : isFlat
      ? [Math.ceil(columns / 2), Math.ceil(rows / 6)]
      : [Math.ceil(columns / 12), Math.ceil(rows / 2)];
  if (!run(edit, moveTo(item.id, { at: [0, 0, w, h] }), "")) return;
  const now = edit.file.state().doc?.pinned?.find(({ id }) => id === item.id);
  if (now && floats(now) && !floats(item)) say("No free space across pages. This overlaps existing widgets.");
}

/** What is in the way of an item, in words. Undefined: nothing is. */
export function whyNot(edit: Editing, item: Pinned): string | undefined {
  const [first] = inWayOf(edit.screen, item);
  if (!first) return undefined;
  if ("item" in first) return `${titleOf(first.item as unknown as Card, edit)} is pinned there`;
  return `${titleOf(first.card, edit)} on ${first.page.title} is there`;
}
