// What can be done with the cards that are chosen: the same by a key, the right button, the label and the panel. What can't be done is
// said, and then nothing of it is.
import { flushSync } from "react-dom";
import type { Card, Screen } from "../../../formats/types.ts";
import type { MenuItem } from "../../../ui/menu.tsx";
import { boxesOn } from "../../draw/boxes.ts";
import { roomFor } from "../../draw/cards.ts";
import { hasLeast, leastOf } from "../../draw/room.ts";
import type { Change } from "../../files/document.ts";
import { same } from "../../files/parts.ts";
import { say } from "../../frame/messages.tsx";
import { type Editing, nameOfAll, shownOn } from "../editing.ts";
import { addPage, MOST_PAGES } from "../pages/changes.ts";
import { removeItems, showItems } from "../pinned/changes.ts";
import { asPageCards, bringPinned } from "../pinned/commands.ts";
import { focusCard } from "../place/drag.ts";
import {
  comeOn,
  copyCards,
  hideCards,
  lockCards,
  MOST_CARDS,
  moveCards,
  onNewPage,
  removeCards,
  showCards,
  showOn,
} from "./changes.ts";

type Cards = readonly Card[];
const idsOf = (cards: Cards) => cards.map(({ id }) => id);
const them = (cards: Cards) => (cards.length === 1 ? "it" : "them");
const BACK = "Ctrl+Z takes it back.";

/** What was copied, for as long as the window is there: it can be put on another screen too. */
let held: { cards: Cards; from: Pick<Screen, "grid" | "size"> } | undefined;
export const isHeld = () => held !== undefined;

const GONE = "The page isn't as it was any more, so nothing was done.";

/**
 * Does it, and says so. Whether it was done: somebody else can have changed the page since it was said what this does. `already`: what is
 * said when all of it is there and is like that already.
 */
export function run({ file }: Editing, change: Change<Screen>, words: string, already = GONE): boolean {
  const before = file.state().doc;
  file.change(change);
  const isDone = file.state().doc !== before;
  say(isDone ? words : before && change(before) ? already : GONE);
  return isDone;
}

/** Whether one of them is locked. Then that is said, and what is asked for isn't done with any. */
export function areLocked(edit: Editing, cards: Cards, done: string): boolean {
  const locked = cards.filter((card) => card.locked);
  if (locked.length === 0) return false;
  const isAre = locked.length === 1 ? "is" : "are";
  const so = cards.length === 1 ? `it isn't ${done}` : `none is ${done}`;
  say(`${nameOfAll(locked, edit)} ${isAre} locked, so ${so}. Ctrl+L unlocks.`);
  return true;
}

/** Puts copies on the page that is shown, and goes on with those. One alone can become smaller for it. */
function bring(edit: Editing, cards: Cards) {
  if (edit.isLayer) return bringPinned(edit, cards);
  const { file, screen, page } = edit;
  let come = cards.map((card): Card => ({ ...card, off: undefined }));
  const found = comeOn(screen, page, come);
  if (!("to" in found)) {
    const [one] = come;
    const isFull = page.cards.length + come.length > MOST_CARDS;
    const boxes = boxesOn(edit);
    // Of one that doesn't say its least nobody knows whether it would still show something.
    const fits = (w: number, h: number) =>
      one !== undefined && leastOf(edit, one.widget) !== undefined && hasLeast(edit, boxes, one.widget, [0, 0, w, h]);
    const at = one && come.length === 1 && !isFull && roomFor(screen, page, [one.at[2], one.at[3]], fits);
    if (!at)
      return say(
        isFull
          ? `A page has ${MOST_CARDS} widgets at most. There is room for ${found.fit}, so none was put here.`
          : come.length === 1
            ? "There is no room for a copy on this page."
            : `Only ${found.fit} of the ${come.length} have room on this page, so none was put here.`,
      );
    come = [{ ...one, at }];
  }
  const before = new Set(idsOf(page.cards));
  const words = cards.length === 1 ? "" : `${cards.length} widgets are put here. ${BACK}`;
  if (!run(edit, copyCards(page.id, come), words)) return;
  const now = file.state().doc?.pages.find(({ id }) => id === page.id)?.cards ?? [];
  const made = idsOf(now).filter((id) => !before.has(id));
  flushSync(() => edit.pick(made));
  // The keys go on with the new ones.
  if (made[0]) focusCard(made[0]);
}

/** Every card that is seen. What is locked is there for the others to lie beside, so it isn't meant, unless all are. */
export function chooseAll(edit: Editing) {
  const { cards, pick } = edit;
  const shown = shownOn(edit, cards);
  const free = shown.filter(({ locked }) => !locked);
  const ids = idsOf(free.length > 0 ? free : shown);
  pick(ids);
  return ids;
}

export const duplicate = (edit: Editing, cards: Cards) => cards.length > 0 && bring(edit, cards);

export function copy(edit: Editing, cards: Cards) {
  if (cards.length === 0) return;
  held = { cards, from: { grid: edit.screen.grid, size: edit.screen.size } };
  say(`${nameOfAll(cards, edit)} copied. Ctrl+V puts ${them(cards)} on any page, of another screen too.`);
}

/** On a screen with other cells they are about as large as they were, and never too small to show something. */
function sized(edit: Editing, cards: Cards, from: Pick<Screen, "grid" | "size">): Card[] {
  const { grid, size } = edit.screen;
  if (same(grid, from.grid) && same(size, from.size)) return [...cards];
  const across = size.width / grid.columns / (from.size.width / from.grid.columns);
  const down = size.height / grid.rows / (from.size.height / from.grid.rows);
  const boxes = boxesOn(edit);
  return cards.map((card) => {
    // On an edge.
    if (card.at[2] === 0) return card;
    let w = Math.max(1, Math.min(grid.columns, Math.round(card.at[2] / across)));
    let h = Math.max(1, Math.min(grid.rows, Math.round(card.at[3] / down)));
    while (!hasLeast(edit, boxes, card.widget, [0, 0, w, h]) && (w < grid.columns || h < grid.rows))
      [w, h] = [Math.min(grid.columns, w + 1), Math.min(grid.rows, h + 1)];
    const x = Math.min(grid.columns - w, Math.round(card.at[0] / across));
    return { ...card, at: [x, Math.min(grid.rows - h, Math.round(card.at[1] / down)), w, h] };
  });
}

export function paste(edit: Editing) {
  if (!held) return say("Nothing is copied yet. Choose a widget and press Ctrl+C.");
  const cards = edit.isLayer ? held.cards : asPageCards(edit, held.cards);
  if (cards.length === 0) return say("A page rail can only be pinned. Go to Pinned, and put it there.");
  bring(edit, sized(edit, cards, held.from));
}

export function remove(edit: Editing, cards: Cards) {
  if (cards.length === 0 || areLocked(edit, cards, "removed")) return;
  run(
    edit,
    edit.isLayer ? removeItems(idsOf(cards)) : removeCards(edit.page.id, idsOf(cards)),
    `${nameOfAll(cards, edit)} removed. Ctrl+Z brings ${them(cards)} back.`,
  );
}

export const areAll = (cards: Cards, what: "locked" | "off") => cards.length > 0 && cards.every((card) => card[what]);

export function lock(edit: Editing, cards: Cards) {
  if (cards.length === 0) return;
  const isLocked = !areAll(cards, "locked");
  const words = isLocked ? "locked: not moved, sized or removed by accident" : "unlocked";
  run(edit, lockCards(idsOf(cards), isLocked), `${nameOfAll(cards, edit)} ${words}.`);
}

export function unlock(edit: Editing, cards: Cards) {
  const locked = cards.filter((card) => card.locked);
  run(edit, lockCards(idsOf(locked), false), `${nameOfAll(locked, edit)} unlocked.`);
}

export function hide(edit: Editing, cards: Cards) {
  if (cards.length === 0) return;
  const name = nameOfAll(cards, edit);
  if (!areAll(cards, "off"))
    return run(
      edit,
      hideCards(idsOf(cards)),
      `${name} hidden. “${edit.isLayer ? "Pinned" : "On page"}” has ${them(cards)}, and shows ${them(cards)} again.`,
    );
  if (edit.isLayer) return run(edit, showItems(idsOf(cards)), `${name} shown.`);
  const found = showOn(edit.screen, edit.page, cards);
  if ("to" in found) {
    const moved = cards.filter(({ id, at }) => !same(at, found.to.find((one) => one.id === id)?.at)).length;
    const now = cards.length === 1 ? "It lies" : moved === 1 ? "1 of them lies" : `${moved} of them lie`;
    const where = moved > 0 ? ` ${now} elsewhere now, because there was no room in the old place.` : "";
    return run(edit, showCards(edit.page.id, idsOf(cards)), `${name} shown.${where}`);
  }
  if ("taken" in found) {
    const [isAre, its] = found.taken.length === 1 ? ["is", "its place isn't"] : ["are", "their places aren't"];
    const so = cards.length === 1 ? "it isn't shown" : "none is shown";
    return say(`${nameOfAll(found.taken, edit)} ${isAre} locked and ${its} free, so ${so}. Ctrl+L unlocks.`);
  }
  say(
    cards.length === 1
      ? `There is no room for ${name} on the page now.`
      : `Only ${found.fit} of the ${cards.length} have room on the page now, so none is shown.`,
  );
}

export type Way = "move" | "copy";

/** Each page they can go to. Where not all have room, how many do is said here, before anything is changed. */
export function pagesFor(edit: Editing, cards: Cards, way: Way): MenuItem[] {
  const { screen, page } = edit;
  const come = way === "copy" ? cards.map((card): Card => ({ ...card, off: undefined })) : cards;
  const done = way === "move" ? "moved" : "copied";
  const change = (to: string) => (way === "move" ? moveCards(page.id, to, idsOf(cards)) : copyCards(to, come));
  const name = nameOfAll(cards, edit);
  const others = screen.pages.filter(({ id }) => id !== page.id);
  const items = others.map((one): MenuItem => {
    const found = comeOn(screen, one, come);
    const isOff = !("to" in found);
    return {
      id: one.id,
      title: one.title,
      off: isOff,
      keys: isOff ? (cards.length === 1 ? "no room" : `${found.fit} of ${cards.length} fit`) : undefined,
      onChoose: () => run(edit, change(one.id), `${name} ${done} to ${one.title}. ${BACK}`),
    };
  });
  const isFull = screen.pages.length >= MOST_PAGES;
  const title = isFull ? "" : (addPage(screen)?.pages.at(-1)?.title ?? "");
  const onNew: MenuItem = {
    id: "new page",
    title: "A new page",
    icon: "plus",
    off: isFull,
    onChoose: () => run(edit, onNewPage(change), `${name} ${done} to ${title}. ${BACK}`),
  };
  return [...items, ...(items.length > 0 ? (["line"] as const) : []), onNew];
}

/** Whether they can be moved at all: when not, that is said. */
export const canMove = (edit: Editing, cards: Cards) => !areLocked(edit, cards, "moved");
