// How the screen lies on the canvas: as large as there is room for, or zoomed and moved by the user.
import { type RefObject, useCallback, useLayoutEffect, useMemo, useState } from "react";
import type { Box, Size } from "../../../engine/grid/place.ts";

/** How much smaller it is shown, and where its top left is. */
interface View {
  k: number;
  x: number;
  y: number;
}

/** Where the pages end that lie over the canvas. */
const UNDER_PAGES = 56;
const STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
const [LEAST, MOST] = [0.1, 3];
/** What a fitted screen leaves free: round it, for the dock, for the pages with its name under them, and for the bars at the bottom. */
const [ROUND, DOCK, HIGH, LOW] = [24, 64, 92, 84];
/** How high the label of a card is, and how far it stays from the window's edge. */
const [LABEL, RIM] = [30, 8];
/** Less than so much is too little for the screen: what would stand beside it lies over it then. */
const LEFT = 300;
/** So much of it always stays in view. */
const [ACROSS, DOWN] = [80, 60];

const between = (least: number, one: number, most: number) => Math.max(least, Math.min(most, one));

function fitted(room: Size, size: Size, beside: number, under: number): View {
  const from = DOCK + beside;
  const [width, height] = [room.width - from - ROUND * 2, room.height - HIGH - LOW - under];
  const k = between(LEAST, Math.min(width / size.width, height / size.height), 1);
  const x = from + (room.width - from - size.width * k) / 2;
  return { k, x, y: HIGH + (height - size.height * k) / 2 };
}

const inView = ({ k, x, y }: View, room: Size, size: Size): View => ({
  k,
  x: between(ACROSS - size.width * k, x, room.width - ACROSS),
  y: between(DOWN - size.height * k, y, room.height - DOWN * 2),
});

/** Where a label can be, in px from the top left of the screen: beside the dock, under the pages and over the bars. */
const labelsIn = ({ x, y }: View, room: Size, beside: number, under: number) => ({
  "--from": `${DOCK + beside + RIM - x}px`,
  "--to": `${room.width - RIM - x}px`,
  "--free": `${UNDER_PAGES - y}px`,
  "--low": `${room.height - LOW - under - LABEL - y}px`,
});

/**
 * `box` is what the screen lies on. Without a zoom of the user's own it is always as large as there is room for. `wide` is what would like
 * to stand at its left side, and `beside` how much of that has room there: all or nothing. `under` is what lies over the bars at the bottom.
 */
export function useView(box: RefObject<HTMLElement | null>, { width, height }: Size, wide: number, under = 0) {
  const [room, setRoom] = useState<Size>();
  const [own, setOwn] = useState<View>();
  useLayoutEffect(() => {
    const node = box.current as HTMLElement;
    const look = () => setRoom({ width: node.clientWidth, height: node.clientHeight });
    look();
    const observer = new ResizeObserver(look);
    observer.observe(node);
    return () => observer.disconnect();
  }, [box]);
  const size = useMemo(() => ({ width, height }), [width, height]);
  const beside = room && room.width - DOCK - wide - ROUND * 2 >= LEFT ? wide : 0;
  const now = room && (own ? inView(own, room, size) : fitted(room, size, beside, under));

  /** Changes it from how it is now. */
  const change = useCallback(
    (next: (view: View, room: Size) => View) =>
      room && setOwn((before) => next(before ? inView(before, room, size) : fitted(room, size, beside, under), room)),
    [room, size, beside, under],
  );
  /** What is at this place stays there. Left out, it is the middle. */
  const zoom = useCallback(
    (to: (k: number) => number, at?: { x: number; y: number }) =>
      change((view, room) => {
        const k = between(LEAST, to(view.k), MOST);
        const { x, y } = at ?? { x: room.width / 2, y: (room.height + HIGH - LOW) / 2 };
        return { k, x: x - ((x - view.x) * k) / view.k, y: y - ((y - view.y) * k) / view.k };
      }),
    [change],
  );
  const step = useCallback(
    (by: 1 | -1) =>
      zoom((k) => (by > 0 ? STEPS.find((s) => s > k + 0.005) : STEPS.findLast((s) => s < k - 0.005)) ?? k),
    [zoom],
  );
  const move = useCallback(
    (by: { x: number; y: number }) => change(({ k, x, y }) => ({ k, x: x + by.x, y: y + by.y })),
    [change],
  );
  const fit = useCallback(() => setOwn(undefined), []);
  /** Moves a view of the user's own so far that this can be seen, in px of the display. One that is fitted shows everything. */
  const see = useCallback(
    (box: Box) =>
      room &&
      setOwn((before) => {
        if (!before) return before;
        const { k, x, y } = inView(before, room, size);
        const into = (at: number, long: number, from: number, to: number) =>
          at < from || long > to - from ? from - at : Math.min(0, to - at - long);
        const across = into(x + box.left * k, box.width * k, DOCK + beside + ROUND, room.width - ROUND);
        const down = into(y + box.top * k, box.height * k, UNDER_PAGES, room.height - LOW - under);
        return across === 0 && down === 0 ? before : { k, x: x + across, y: y + down };
      }),
    [room, size, beside, under],
  );
  return {
    view: now,
    labels: now && labelsIn(now, room, beside, under),
    beside,
    isFitted: own === undefined,
    zoom,
    step,
    move,
    fit,
    see,
  };
}
