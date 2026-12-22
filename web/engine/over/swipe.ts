// A finger that swipes: to the next page, or a pinned item in from its edge. What it swiped over isn't pressed.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Pinned } from "../../formats/types";

type Edge = NonNullable<Pinned["edge"]>;

/** How near an edge it begins, how far it goes, and how long it takes at most, in px and ms. */
const [NEAR, FAR, LONG] = [28, 60, 900];
/** How long an item that was swiped in stays without a touch. */
const STAYS = 8000;

/** How far it went into the page from each edge that it began at. */
const inward = (edge: Edge, [x, y]: [number, number], [dx, dy]: [number, number], { width, height }: DOMRect) => {
  const [from, by] = {
    left: [x, dx],
    right: [width - x, -dx],
    top: [y, dy],
    bottom: [height - y, -dy],
  }[edge];
  return from <= NEAR ? by : 0;
};

/**
 * `edges` are those with something to swipe in. `turn` is there when the pages can be swiped. `isUsed`: this
 * finger drags something, or did something already. Gives the edge that is open.
 */
export function useSwipe(
  host: Element | null,
  edges: Edge[],
  turn: ((by: 1 | -1) => void) | undefined,
  isUsed: (finger: number) => boolean,
) {
  const [open, setOpen] = useState<Edge>();
  const now = useRef({ edges, turn });
  useLayoutEffect(() => {
    now.current = { edges, turn };
  });
  const isOn = edges.length > 0 || turn !== undefined;
  useEffect(() => {
    if (!host || !isOn) return;
    const stop = new AbortController();
    const listening = { signal: stop.signal, capture: true };
    let from: { x: number; y: number; at: number; id: number } | undefined;
    let isSwiped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const close = () => setOpen(undefined);
    const stay = () => {
      clearTimeout(timer);
      timer = setTimeout(close, STAYS);
    };
    const down = ({ clientX: x, clientY: y, timeStamp: at, pointerId: id, isPrimary }: PointerEvent) => {
      if (!isPrimary) return;
      [from, isSwiped] = [{ x, y, at, id }, false];
      stay();
    };
    const up = ({ clientX, clientY, timeStamp, pointerId }: PointerEvent) => {
      if (!from || from.id !== pointerId) return;
      const [{ x, y, at }, box] = [from, host.getBoundingClientRect()];
      from = undefined;
      if (isUsed(pointerId)) return;
      const [dx, dy] = [clientX - x, clientY - y];
      if (Math.max(Math.abs(dx), Math.abs(dy)) < FAR || timeStamp - at > LONG) return;
      isSwiped = true;
      const { edges, turn } = now.current;
      const edge = edges.find((one) => inward(one, [x - box.left, y - box.top], [dx, dy], box) >= FAR);
      if (edge) setOpen(edge);
      else if (Math.abs(dx) > Math.abs(dy) * 2) turn?.(dx < 0 ? 1 : -1);
    };
    const click = (event: Event) => {
      if (!isSwiped) return;
      isSwiped = false;
      event.stopPropagation();
    };
    host.addEventListener("pointerdown", down as EventListener, listening);
    host.addEventListener("pointerup", up as EventListener, listening);
    host.addEventListener("click", click, listening);
    return () => {
      stop.abort();
      clearTimeout(timer);
      close();
    };
  }, [host, isOn, isUsed]);
  return open;
}
