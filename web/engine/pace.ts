// How a gauge goes to its next value where movement is smooth. One that has another each second is on its way all of that second, evenly: it
// doesn't hurry there and then wait. It is drawn only as often as anybody sees that it moved.
import { frameTime } from "./frames";
import { above } from "./theme/blink";
import { sizeOf } from "./wide";

/** From one value to the next of those that come each second, in ms. */
const BEAT = 1000;
/** So far apart they are about a second. What comes sooner or later goes there as it does elsewhere. */
const [SOON, LATE] = [600, 1600];
/** Less than this, in px, is nothing that anybody sees. */
const LEAST = 0.5;
/**
 * So many pictures a second do for what goes at most so many px in one. Each count is a part of the next, or gauges beside each other would
 * have the page drawn at the moments of them all.
 *
 * Tried and dearer, both measured: to write each picture from a clock (all that a theme draws is styled anew), and to hold the browser's
 * movements and tell them where they are (it draws at each of its frames then).
 */
const COUNTS = [
  [15, 9],
  [30, 150],
  [60, Number.POSITIVE_INFINITY],
];

/** As many steps as a way of so many px needs in so many ms, as CSS. None when nobody would see that it moves. */
export function stepsOf(way: number, takes: number): string | undefined {
  if (way < LEAST) return undefined;
  const every = frameTime();
  const count = COUNTS.find(([, far]) => far * takes >= way * 1000)?.[0] ?? 0;
  const most = every > 0 ? 1000 / every : count;
  return `steps(${Math.max(Math.floor((Math.min(count, most) * takes) / 1000 + 0.001), 1)})`;
}

const ways = new WeakMap<Element, { share: number; at: number }>();

/**
 * To be called before its share is written: says how it goes there. `long` is the whole way from empty to full, in parts of the longer side of
 * `box`.
 */
export function pace(
  node: HTMLElement | SVGElement,
  share: number,
  { box = node, long, isSmooth }: { box?: Element; long: number; isSmooth: () => boolean },
) {
  const had = ways.get(node);
  if (had?.share === share) return;
  const now = performance.now();
  ways.set(node, { share, at: now });
  const apart = had ? now - had.at : 0;
  const isEven =
    had !== undefined && apart > SOON && apart < LATE && isSmooth() && !above(node, ".stage")?.matches("[data-dark]");
  const { width, height } = isEven ? sizeOf(box) : { width: 0, height: 0 };
  const steps = had && stepsOf(Math.abs(share - had.share) * Math.max(width, height) * long, BEAT);
  const put = (name: string, value: string) => {
    if (node.style.getPropertyValue(name) !== value) node.style.setProperty(name, value);
  };
  put("--glide", isEven && steps ? `${BEAT}ms` : "");
  put("--glides", (isEven && steps) || "");
}
