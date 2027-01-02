// How the screen lies on the canvas: as large as there is room for, or zoomed and moved by the user.
import { type RefObject, useCallback, useMemo, useState } from "react";
import type { Box, Size } from "../../../engine/grid/place.ts";
import { type Free, fitted, useFree } from "../../draw/free.ts";

/** How much smaller it is shown, and where its top left is. */
interface View {
  k: number;
  x: number;
  y: number;
}

const STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
const [LEAST, MOST] = [0.1, 3];
/** How high the label of a card is, and how far it stays from what is round the canvas. */
const [LABEL, RIM] = [32, 4];
/** What is seen on purpose stays so far from the bars. */
const APART = 8;
/** Less than so much is too little for the screen: what would stand beside it lies over it then. */
const LEFT = 300;
/** So much of it always stays in view. */
const [ACROSS, DOWN] = [80, 60];

const between = (least: number, one: number, most: number) => Math.max(least, Math.min(most, one));

function laid(free: Free, size: Size, beside: number): View {
  const { k, left: x, top: y } = fitted(free, size, beside);
  return { k, x, y };
}

const inView = ({ k, x, y }: View, { left, top, right, bottom }: Free, size: Size): View => ({
  k,
  x: between(left + ACROSS - size.width * k, x, right - ACROSS),
  y: between(top + DOWN - size.height * k, y, bottom - DOWN),
});

/** Where a label can be, in px from the top left of the screen: beside the dock, under the pages and over the bars. */
const labelsIn = ({ x, y }: View, { left, top, right, bottom }: Free, beside: number) => ({
  "--label-from": `${left + beside - x}px`,
  "--label-to": `${right - x}px`,
  "--label-top": `${top + RIM - y}px`,
  "--label-low": `${bottom - RIM - LABEL - y}px`,
});

interface Round {
  /** What the screen lies on. */
  box: RefObject<HTMLElement | null>;
  /** The bars at the top and at the bottom. */
  above: HTMLElement | null;
  under: HTMLElement | null;
  /** So much would like to stand at its left side. */
  wide: number;
}

/**
 * Without a zoom of the user's own it is always as large as there is room for. `beside` is how much of `wide` has room there: all or
 * nothing.
 */
export function useView({ box, above, under, wide }: Round, { width, height }: Size) {
  const free = useFree(box, above, under);
  const [own, setOwn] = useState<View>();
  const size = useMemo(() => ({ width, height }), [width, height]);
  const beside = free && free.right - free.left - wide >= LEFT ? wide : 0;
  const now = free && (own ? inView(own, free, size) : laid(free, size, beside));

  /** Changes it from how it is now. */
  const change = useCallback(
    (next: (view: View, free: Free) => View) =>
      free && setOwn((before) => next(before ? inView(before, free, size) : laid(free, size, beside), free)),
    [free, size, beside],
  );
  /** What is at this place stays there. Left out, it is the middle. */
  const zoom = useCallback(
    (to: (k: number) => number, at?: { x: number; y: number }) =>
      change((view, { left, top, right, bottom }) => {
        const k = between(LEAST, to(view.k), MOST);
        const { x, y } = at ?? { x: (left + beside + right) / 2, y: (top + bottom) / 2 };
        return { k, x: x - ((x - view.x) * k) / view.k, y: y - ((y - view.y) * k) / view.k };
      }),
    [change, beside],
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
      free &&
      setOwn((before) => {
        if (!before) return before;
        const { k, x, y } = inView(before, free, size);
        const into = (at: number, long: number, from: number, to: number) =>
          at < from || long > to - from ? from - at : Math.min(0, to - at - long);
        const across = into(x + box.left * k, box.width * k, free.left + beside + APART, free.right - APART);
        const down = into(y + box.top * k, box.height * k, free.top + APART, free.bottom - APART);
        return across === 0 && down === 0 ? before : { k, x: x + across, y: y + down };
      }),
    [free, size, beside],
  );
  return {
    view: now,
    labels: now && labelsIn(now, free, beside),
    /** Where it is free under the bar at the top. */
    top: free && free.top + APART,
    /** How wide it is between the bars. */
    room: free && free.right - free.left,
    beside,
    isFitted: own === undefined,
    zoom,
    step,
    move,
    fit,
    see,
  };
}
