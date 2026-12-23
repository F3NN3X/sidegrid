// Moving a card and pulling its edges with a mouse, a pen or a finger.
import type { PointerEvent } from "react";
import { flushSync } from "react-dom";
import type { Card } from "../../../formats/types.ts";
import type { How } from "../../files/document.ts";
import { follow, giveUp } from "../../frame/follow.ts";
import { say } from "../../frame/messages.tsx";
import type { DeskApi } from "../desk/api.ts";
import type { Editing } from "../editing.ts";
import { cellAt, cellsIn, groundOf, isOnScreen } from "./ground.ts";
import {
  type AllLand,
  type At,
  drop,
  dropAll,
  type Lands,
  type Lying,
  type Point,
  type Pulled,
  resize,
  type Side,
} from "./rules.ts";
import { show, shownAll, shownOf, shownPull } from "./shown.ts";

/** What moving with a pointer and with keys both need of the page. */
export interface Placer {
  /** The page as it is now: somebody else can change it in the middle of a drag. */
  now: () => { edit: Editing; desk: DeskApi };
  find: (card: string) => Card | undefined;
  /** Gives a card and others their cells. Whether anything lies somewhere else then, or is another size. */
  put: (card: string, to: { at: At; others: Lying[] }, how?: How) => boolean;
  /** The same for several that go together. */
  putAll: (to: readonly Lying[], how?: How) => boolean;
  /** What of a card, or of several, can't be seen while something is done with it. */
  hide: (card?: string | readonly string[], what?: "label" | "both") => void;
}

/** The keys go on with this card. */
export const focusCard = (card: string) =>
  document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(card)}"]`)?.focus({ preventScroll: true });

/** The card itself goes with the pointer, as it is drawn: nothing of it is drawn again. */
export function carry(node: HTMLElement | null, by?: Point) {
  if (!node) return;
  node.style.translate = by ? `${by.x}px ${by.y}px` : "";
  node.style.zIndex = by ? "3" : "";
  node.style.opacity = by ? "0.8" : "";
  node.style.willChange = by ? "translate" : "";
}

/** One that is locked stays, and so do several with one among them. That is said when somebody tries. */
export function stay(why: string, event: PointerEvent, onStill?: () => void) {
  follow(event.nativeEvent, {
    cursor: "not-allowed",
    onBegin: () => say(why),
    onMove: () => {},
    onEnd: () => {},
    onStill,
  });
}

/** Follows the pointer with several cards, as they lie to each other. The keys go on with `on`, which it was pressed on. */
export function moveAll(
  { now, find, putAll, hide }: Placer,
  ids: readonly string[],
  on: string,
  event: PointerEvent,
  onStill?: () => void,
) {
  const from = now().desk.at(event);
  let lands: AllLand | undefined;
  follow(event.nativeEvent, {
    cursor: "grabbing",
    onStill,
    onBegin: () => hide(ids, "both"),
    onMove(event) {
      const { edit, desk } = now();
      // Somebody else can have taken one of them away meanwhile, or locked it.
      if (!ids.every((id) => find(id) && !find(id)?.off && !find(id)?.locked)) return giveUp();
      const to = desk.at(event);
      const by = { x: to.x - from.x, y: to.y - from.y };
      for (const id of ids) carry(desk.node(id), by);
      const isOn = isOnScreen(edit, to);
      const { x, y } = isOn ? cellsIn(edit, desk, by) : { x: 0, y: 0 };
      const next = dropAll(groundOf(edit, desk), ids, { x: Math.round(x), y: Math.round(y) });
      const shown = shownAll(edit, next);
      lands = isOn ? next : undefined;
      show(isOn ? shown : { ...shown, words: "They stay here", is: "refused" });
    },
    onEnd(isDone) {
      flushSync(() => {
        for (const id of ids) carry(now().desk.node(id));
        show(undefined);
        hide();
        if (isDone && lands && lands.kind !== "no") putAll([...lands.to, ...lands.others]);
      });
      focusCard(on);
      if (isDone && lands?.kind === "no") say(`${lands.why}.`);
    },
  });
}

/** Follows the pointer with a card, until it is let go where the ghost is. */
export function move({ now, find, put, hide }: Placer, id: string, event: PointerEvent, onStill?: () => void) {
  const { edit, desk } = now();
  const from = desk.at(event);
  const own = find(id)?.at ?? [0, 0, 1, 1];
  const at = cellAt(edit, desk, from);
  const grip = { x: at.x - own[0], y: at.y - own[1] };
  let lands: Lands | undefined;
  follow(event.nativeEvent, {
    cursor: "grabbing",
    onStill,
    onBegin: () => hide(id, "both"),
    onMove(event) {
      const { edit, desk } = now();
      const card = find(id);
      // Somebody else can have taken it away meanwhile.
      if (!card) return giveUp();
      const to = desk.at(event);
      carry(desk.node(id), { x: to.x - from.x, y: to.y - from.y });
      const [, , w, h] = card.at;
      const point = cellAt(edit, desk, to);
      const over: At = [Math.round(point.x - grip.x), Math.round(point.y - grip.y), w, h];
      const how = { card: id, size: [w, h] as [number, number], over };
      lands = isOnScreen(edit, to) ? drop(groundOf(edit, desk), point, how) : undefined;
      show(lands ? shownOf(edit, lands, [w, h]) : { at: card.at, others: [], words: "It stays here", is: "refused" });
    },
    onEnd(isDone) {
      flushSync(() => {
        carry(now().desk.node(id));
        show(undefined);
        hide();
        if (isDone && lands && lands.kind !== "no") put(id, lands);
      });
      focusCard(id);
      if (isDone && lands?.kind === "no") say(`${lands.why}.`);
    },
  });
}

/** Follows the pointer with one of its edges. */
export function pull({ now, find, put, hide }: Placer, id: string, side: Side, event: PointerEvent) {
  const { desk } = now();
  const from = desk.at(event);
  const isAcross = side === "left" || side === "right";
  let pulled: Pulled | undefined;
  follow(event.nativeEvent, {
    slack: 2,
    cursor: isAcross ? "ew-resize" : "ns-resize",
    onBegin: () => hide(id, "both"),
    onMove(event) {
      const { edit, desk } = now();
      const card = find(id);
      if (!card) return giveUp();
      const to = desk.at(event);
      const by = cellsIn(edit, desk, { x: to.x - from.x, y: to.y - from.y });
      pulled = resize(groundOf(edit, desk), card, side, Math.round(isAcross ? by.x : by.y));
      show(shownPull(pulled));
    },
    onEnd(isDone) {
      flushSync(() => {
        show(undefined);
        hide();
        if (isDone && pulled) put(id, pulled);
      });
      focusCard(id);
    },
  });
}
