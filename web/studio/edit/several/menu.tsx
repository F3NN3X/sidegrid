import { type MouseEvent, type ReactNode, useState } from "react";
import type { Card } from "../../../formats/types.ts";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import type { Place } from "../../../ui/pop.tsx";
import { keysOf } from "../../frame/keys/list.ts";
import { warnMe } from "../../frame/warn.ts";
import { mainValue } from "../card/main.ts";
import { type Editing, nameOfAll } from "../editing.ts";
import { canPin, placesFor, unpinHere } from "../pinned/commands.ts";
import { isRail } from "../pinned/items.ts";
import { areAll, canMove, copy, duplicate, hide, isHeld, lock, pagesFor, paste, remove, type Way } from "./commands.ts";
import { LikeQuestion, othersLike } from "./like-question.tsx";

type Step = "all" | "like" | "pin" | Way;
interface Asked {
  by: Element | Place;
  step: Step;
}

/** Of a mouse, and of a long press (long-press.ts). The menu key has another. */
export const RIGHT = 2;

/** Where a menu opens: at the pointer or the finger, and beside what has the focus when it was asked for with a key. */
export function placeOf(event: MouseEvent): Element | Place {
  const { clientX: x, clientY: y, button, currentTarget } = event;
  if (button !== RIGHT) return currentTarget;
  return { left: x, right: x, top: y, bottom: y };
}

/** What can be done with the cards that are chosen, as a menu. `open` opens it, or one of what it leads to. */
export function useCardMenu(edit: Editing): { open: (by: Asked["by"], step?: Step) => void; menu: ReactNode } {
  const [asked, setAsked] = useState<Asked>();
  const { picked } = edit;
  const open = (by: Asked["by"], step: Step = "all") => {
    if (step === "move" && !canMove(edit, picked)) return;
    if (step === "pin" && !canPin(edit, picked)) return;
    setAsked({ by, step });
  };
  // Those it was asked about can come back, with an undo. The menu doesn't.
  if (asked && picked.length === 0) setAsked(undefined);
  if (!asked || picked.length === 0) return { open, menu: null };
  /** One that has closed says so later, when the next one can be open already. */
  const onClose = () => setAsked((now) => (now === asked ? undefined : now));
  const { by, step } = asked;
  if (step === "like")
    return { open, menu: picked[0] && <LikeQuestion edit={edit} card={picked[0]} onClose={onClose} /> };
  const all =
    step === "all"
      ? itemsFor(edit, picked, (step) => open(by, step))
      : step === "pin"
        ? placesFor(edit, picked)
        : pagesFor(edit, picked, step);
  const items = all.map((item): MenuItem => {
    if (item === "line") return item;
    const onChoose = () => {
      // First, as what is chosen can take the menu away before it says that it closed, or ask for the next one.
      setAsked(undefined);
      item.onChoose();
    };
    return { ...item, onChoose };
  });
  const labels = { all: nameOfAll(picked, edit), pin: "Pin to every page", move: "Move to", copy: "Copy to" };
  return { open, menu: <Menu key={step} label={labels[step]} by={by} items={items} onClose={onClose} /> };
}

function itemsFor(edit: Editing, cards: readonly Card[], open: (step: Step) => void): MenuItem[] {
  const isLocked = areAll(cards, "locked");
  const isOff = areAll(cards, "off");
  const [one] = cards;
  const value = one && cards.length === 1 ? mainValue(edit, one) : undefined;
  const warn: MenuItem[] =
    value === undefined ? [] : [{ id: "warn", title: "Create alert…", icon: "alert", onChoose: () => warnMe(value) }];
  const like: MenuItem = {
    id: "like",
    title: "Copy settings and style to…",
    off: !one || othersLike(edit, one).length === 0,
    onChoose: () => open("like"),
  };
  const onPage: MenuItem[] = [
    { id: "move", title: "Move to page…", onChoose: () => open("move") },
    { id: "copy to", title: "Copy to page…", onChoose: () => open("copy") },
    { id: "pin", title: "Pin to every page…", icon: "pin", onChoose: () => open("pin") },
  ];
  const pinned: MenuItem[] = [
    {
      id: "unpin",
      title: `Unpin onto ${edit.page.title}`,
      icon: "pin",
      off: cards.some(isRail),
      onChoose: () => unpinHere(edit, cards),
    },
  ];
  return [
    {
      id: "duplicate",
      title: "Duplicate",
      icon: "copy",
      keys: keysOf("duplicate"),
      onChoose: () => duplicate(edit, cards),
    },
    { id: "copy", title: "Copy", keys: keysOf("copy"), onChoose: () => copy(edit, cards) },
    { id: "paste", title: "Paste", keys: keysOf("paste"), off: !isHeld(), onChoose: () => paste(edit) },
    ...(cards.length === 1 && !edit.isLayer ? [like] : []),
    ...warn,
    "line",
    ...(edit.isLayer ? pinned : onPage),
    "line",
    {
      id: "lock",
      title: isLocked ? "Unlock" : "Lock",
      icon: isLocked ? "unlock" : "lock",
      keys: keysOf("lock"),
      onChoose: () => lock(edit, cards),
    },
    {
      id: "hide",
      title: isOff ? "Show" : "Hide",
      icon: isOff ? "eye" : "eye-off",
      keys: keysOf("hide"),
      onChoose: () => hide(edit, cards),
    },
    "line",
    {
      id: "remove",
      title: "Remove",
      icon: "trash",
      keys: keysOf("remove"),
      bad: true,
      onChoose: () => remove(edit, cards),
    },
  ];
}
