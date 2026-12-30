// A finger that swipes: to the next page, a pinned item in from its edge, or what it began on does something of its own. What it swiped
// over isn't pressed. Two fingers turn the page everywhere, and what else several do is set per display.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Fingers, Swiped } from "../actions/fingers";
import { gestureOf, isQuick, isSwipe, type Stroke, Strokes, wayOf } from "../actions/strokes";
import { EDGES, type Edge, isNear } from "./edges";

/** How long an item that was swiped in stays without a touch. */
const STAYS = 8000;

/** How far it went into the page from each edge that it began at. */
const inward = (edge: Edge, from: [number, number], [dx, dy]: [number, number], box: DOMRect) =>
  isNear(edge, from, box) ? { left: dx, right: -dx, top: dy, bottom: -dy }[edge] : 0;

/**
 * `edges` are those with something to swipe in. `turn` goes to the next page: for one finger only where `hasOne`. `fingers` knows which
 * finger drags something or did something already, and where a swipe isn't the display's. While `isHeld`, as when one of its cards fills the display, what was swiped in
 * stays, and its time begins again after that. With another `page` than `turn` says it goes to, a finger that is down swipes no more. Gives
 * the edge that is open.
 */
export function useSwipe(
  host: Element | null,
  edges: Edge[],
  { turn, hasOne }: { turn: (by: 1 | -1) => string | undefined; hasOne: boolean },
  page: string,
  fingers: Fingers,
  isHeld: boolean,
) {
  const [open, setOpen] = useState<Edge>();
  const now = useRef({ edges, turn, hasOne, isHeld });
  const again = useRef(() => {});
  const strokes = useMemo(() => new Strokes(), []);
  /** The page that a swipe asked for: who swipes once more before it is there means the one after it. */
  const asked = useRef<string>(undefined);
  useLayoutEffect(() => {
    if (asked.current !== page) strokes.end();
    asked.current = undefined;
  }, [page, strokes]);
  useLayoutEffect(() => {
    now.current = { edges, turn, hasOne, isHeld };
    host?.setAttribute(EDGES, edges.join(" "));
  });
  useLayoutEffect(() => {
    if (!isHeld) again.current();
  }, [isHeld]);
  useEffect(() => {
    if (!host) return;
    const stop = new AbortController();
    const listening = { signal: stop.signal, capture: true };
    /** What a swipe of the first finger is for, when that is a card. */
    let own: Swiped | undefined;
    let isSwiped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const close = () => setOpen(undefined);
    const stay = () => {
      clearTimeout(timer);
      timer = setTimeout(() => now.current.isHeld || close(), STAYS);
    };
    again.current = stay;
    const down = (event: PointerEvent) => {
      const { clientX: x, clientY: y, timeStamp, pointerId } = event;
      const count = strokes.down(pointerId, { x, y }, timeStamp, fingers.tuning, event.isPrimary);
      if (event.isPrimary) {
        isSwiped = false;
        own = fingers.swiped(event.composedPath().find((one) => one instanceof Element));
        stay();
      }
      if (count < 3) return;
      // Three are for the display itself: none of them presses anything.
      fingers.letGo();
      event.stopPropagation();
    };
    const swiped = (stroke: Stroke) => {
      const { from, to, ms } = stroke;
      const [box, { edges, turn, hasOne }] = [host.getBoundingClientRect(), now.current];
      const far = (one: Edge) =>
        inward(one, [from.x - box.left, from.y - box.top], [to.x - from.x, to.y - from.y], box);
      const along = (one: Edge) => (one === "left" || one === "right" ? box.width : undefined);
      const edge = edges.find((one) => isSwipe(far(one), ms, fingers.tuning, along(one)));
      const by = wayOf({ from, to });
      if (edge) setOpen(edge);
      else if (by && own) {
        // Slowly only a page is turned: what a card does isn't seen coming, and the page isn't meant here.
        if (isQuick(stroke, fingers.tuning)) own.run(by);
      } else if (by && hasOne) asked.current = turn(by) ?? asked.current;
    };
    const up = ({ clientX: x, clientY: y, timeStamp, pointerId }: PointerEvent) => {
      const { width } = host.getBoundingClientRect();
      const read = strokes.up(pointerId, { x, y }, timeStamp, fingers.tuning, width, fingers.isUsed(pointerId));
      const gesture = read && gestureOf(read, fingers.tuning);
      if (gesture && fingers.does?.(gesture)) isSwiped = true;
      if (read?.is !== "swipe" || isSwiped) return;
      isSwiped = true;
      const [first] = read.strokes;
      const by = wayOf(first);
      if (read.strokes.length === 1) swiped(first);
      else if (read.strokes.length === 2 && by) asked.current = now.current.turn(by) ?? asked.current;
    };
    const click = (event: Event) => {
      if (!isSwiped) return;
      isSwiped = false;
      event.stopPropagation();
    };
    host.addEventListener("pointerdown", down as EventListener, listening);
    // On the document: a finger can go outside the stage, or what it came down on is gone. After the window, where the fingers hear first
    // what it did.
    document.addEventListener("pointerup", up, listening);
    document.addEventListener("pointercancel", ({ pointerId }) => strokes.lose(pointerId), listening);
    host.addEventListener("click", click, listening);
    return () => {
      stop.abort();
      clearTimeout(timer);
      again.current = () => {};
      close();
    };
  }, [host, fingers, strokes]);
  return open;
}
