// Moving what is pinned to an edge, with a pointer and with keys: to another edge, and among the others there. And how large it is across.
import type { KeyboardEvent, PointerEvent } from "react";
import { flushSync } from "react-dom";
import type { Box } from "../../../engine/grid/place.ts";
import type { Card, Pinned, Screen } from "../../../formats/types.ts";
import { leastOf } from "../../draw/room.ts";
import type { Change } from "../../files/document.ts";
import { same } from "../../files/parts.ts";
import { follow, giveUp } from "../../frame/follow.ts";
import { isKey } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import { learned } from "../../frame/tip.tsx";
import type { Editing } from "../editing.ts";
import { carry, focusCard, type Placer } from "../place/drag.ts";
import { isOnScreen } from "../place/ground.ts";
import { KEYS } from "../place/keys.ts";
import type { Point, Side } from "../place/rules.ts";
import { type Shown, show } from "../place/shown.ts";
import { onItem, orderOn } from "./changes.ts";
import { acrossOf, type Edge, edgeOf, floats, isDown, layerBoxes, limitsOf, onEdge, seen } from "./items.ts";

/** The side of an item that lies towards the middle of the page. */
export const inwardOf: Record<Edge, Side> = { left: "right", right: "left", top: "below", bottom: "above" };
const EDGE_OF: Record<Side, Edge> = { left: "left", right: "right", above: "top", below: "bottom" };
/** So many px one key makes it larger. */
const STEP = 8;
const FAR = "That is as far as it goes.";
const AT: Record<Edge, string> = {
  left: "On the left",
  right: "On the right",
  top: "At the top",
  bottom: "At the bottom",
};

/** The edge that a place on the display is nearest to, for how wide and how high that is. */
export function nearest({ size }: Screen, { x, y }: Point): { edge: Edge; far: number } {
  const [across, down] = [x / size.width, y / size.height];
  const all: [Edge, number][] = [
    ["left", across],
    ["right", 1 - across],
    ["top", down],
    ["bottom", 1 - down],
  ];
  const [edge, far] = all.reduce((least, one) => (one[1] < least[1] ? one : least));
  return { edge, far };
}

/** How far a place is from an edge. */
const inside = ({ size }: Screen, edge: Edge, { x, y }: Point) =>
  ({ left: x, right: size.width - x, top: y, bottom: size.height - y })[edge];
const middle = ({ left, top, width, height }: Box): Point => ({ x: left + width / 2, y: top + height / 2 });

/** Its size there, and the one it comes before. */
function landing(edit: Editing, boxes: ReadonlyMap<string, Box>, item: Pinned, to: Point) {
  const { screen, page } = edit;
  const { edge } = nearest(screen, to);
  const least = item.widget ? leastOf(edit, item.widget) : undefined;
  const size = edge === item.edge ? (item.size ?? 0) : acrossOf(screen, edge, least, item.size);
  const others = onEdge(screen, page.id, edge, floats(item)).filter(({ id }) => id !== item.id);
  const before = others.find(({ id }) => {
    const box = boxes.get(id);
    return box && inside(screen, edge, middle(box)) > inside(screen, edge, to);
  });
  return { edge, size, before: before?.id };
}

/** What a change would do on the page that is seen. */
export function shownAfter(edit: Editing, change: Change<Screen>, id: string, words: (own: Pinned) => string): Shown {
  const { screen, page, drawn } = edit;
  const next = change(screen) ?? screen;
  const chosen = edit.picked.map((one) => one.id);
  const boxes = layerBoxes(seen(next, chosen), page.id, drawn.own.widgets);
  const was = layerBoxes(seen(screen, chosen), page.id, drawn.own.widgets);
  const others = [...boxes].flatMap(([one, box]) => (one !== id && !same(was.get(one), box) ? [box] : []));
  const own = next.pinned?.find((one) => one.id === id);
  const box = boxes.get(id);
  const at: Card["at"] = [0, 0, 1, 1];
  if (!own || !box) return { at, others: [], words: "It stays here", is: "refused" };
  return { at, others: [], boxes: { own: box, others }, words: words(own) };
}

const itemOf = ({ screen }: Editing, id: string) => screen.pinned?.find((one) => one.id === id);

/** Follows the pointer to an edge, and to a place among what is there. */
export function moveOnEdge({ now, hide }: Placer, id: string, event: PointerEvent, onStill?: () => void) {
  const from = now().desk.at(event);
  let change: Change<Screen> | undefined;
  follow(event.nativeEvent, {
    cursor: "grabbing",
    onStill,
    onBegin: () => hide(id, "both"),
    onMove(event) {
      const { edit, desk } = now();
      const item = itemOf(edit, id);
      // Somebody else can have taken it away meanwhile.
      if (!item) return giveUp();
      const to = desk.at(event);
      carry(desk.node(id), { x: to.x - from.x, y: to.y - from.y });
      const { edge, size, before } = landing(edit, desk.boxes, item, to);
      change = isOnScreen(edit, to) ? orderOn(id, { edge, size }, before) : undefined;
      show(shownAfter(edit, change ?? ((doc) => doc), id, () => (change ? AT[edge] : "It stays here")));
    },
    onEnd(isDone) {
      flushSync(() => {
        carry(now().desk.node(id));
        show(undefined);
        hide();
        if (isDone && change) now().edit.file.change(change);
      });
      if (isDone) learned("place");
      focusCard(id);
    },
  });
}

/** Another size across its edge. */
export const sizeOf = (id: string, size: number): Change<Screen> =>
  onItem(id, (item, doc) => {
    if (!item.edge) return undefined;
    const [least, most] = limitsOf(doc, item.edge);
    const next = Math.round(Math.max(least, Math.min(most, size)));
    return next === item.size ? undefined : { ...item, size: next };
  });

/** Follows the pointer with the side of it that lies towards the page. */
export function pullOnEdge({ now, hide }: Placer, id: string, _: Side, event: PointerEvent) {
  const from = now().desk.at(event);
  let change: Change<Screen> | undefined;
  const { edge, size: was = 0 } = itemOf(now().edit, id) ?? {};
  if (!edge) return;
  follow(event.nativeEvent, {
    slack: 2,
    cursor: isDown(edge) ? "ew-resize" : "ns-resize",
    onBegin: () => hide(id, "both"),
    onMove(event) {
      const { edit, desk } = now();
      if (!itemOf(edit, id)) return giveUp();
      const by = inside(edit.screen, edge, desk.at(event)) - inside(edit.screen, edge, from);
      change = sizeOf(id, was + by);
      show(shownAfter(edit, change, id, ({ size }) => `${size} px`));
    },
    onEnd(isDone) {
      flushSync(() => {
        show(undefined);
        hide();
        if (isDone && change) now().edit.file.change(change);
      });
      focusCard(id);
    },
  });
}

/** The arrows take it out and in among the others, and to the other edges. With Shift they make it larger and smaller. */
export function typedOnEdge({ now }: Placer, card: Card, event: KeyboardEvent) {
  const isMoved = isKey(event, "move");
  const to = isMoved || isKey(event, "resize") ? KEYS[event.key] : undefined;
  const { edit } = now();
  const item = itemOf(edit, card.id);
  const edge = edgeOf(card);
  if (!to || !item || !edge) return;
  event.preventDefault();
  const { id, size = 0 } = item;
  const isIn = to === inwardOf[edge];
  const does = (change: Change<Screen>, as: string) => {
    const before = edit.file.state().doc;
    flushSync(() => edit.file.change(change, { as }));
    const isDone = edit.file.state().doc !== before;
    if (!isDone) say(FAR);
    focusCard(id);
    return isDone;
  };
  if (!isMoved) {
    if (isIn || EDGE_OF[to] === edge) does(sizeOf(id, size + (isIn ? STEP : -STEP)), `size ${id}`);
    else say("It is as long as its edge. The other arrows change its size.");
    return;
  }
  const there = onEdge(edit.screen, edit.page.id, edge, floats(item));
  const at = there.findIndex((one) => one.id === id);
  if (EDGE_OF[to] === edge) {
    const before = there[at - 1];
    if (before) does(orderOn(id, { edge, size }, before.id), `move ${id}`);
    else say(FAR);
    return;
  }
  if (isIn && there[at + 1]) {
    does(orderOn(id, { edge, size }, there[at + 2]?.id), `move ${id}`);
    return;
  }
  const next = EDGE_OF[to];
  const least = item.widget ? leastOf(edit, item.widget) : undefined;
  if (does(orderOn(id, { edge: next, size: acrossOf(edit.screen, next, least, size) }, undefined), `move ${id}`))
    say(`${AT[next]}.`);
}
