// How a gauge goes to its next value where movement is smooth. One that has another each second is on its way all of that second, evenly: it
// doesn't hurry there and then wait. So is one whose values come every few seconds, as those of a server do. It is drawn only as often as anybody sees that it moved.
import { isCalm } from "./elements/sound/given";
import { frameTime } from "./frames";
import { above } from "./theme/blink";
import { sizeOf } from "./wide";

/** Values that come so far apart have a beat, in ms. Others go there as they do elsewhere. */
const [SOON, LATE] = [600, 7000];
/** A way takes as long as the beat, and between these: one that is longer behind its number would be wrong. */
const [SHORT, LONG] = [1000, 5000];
/** The beat is the shortest of so many times between two values. The last alone says little: one may have stayed the same for a while. */
const TIMES = 4;
/** As the sheets have it, for who has movement off in Windows and on here. */
const USUAL = "0.4s";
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

const ways = new WeakMap<Element, { share: number; at: number; times: number[] }>();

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
  const times = had ? [...had.times, now - had.at].slice(-TIMES) : [];
  ways.set(node, { share, at: now, times });
  const moves = isSmooth() && !above(node, ".stage")?.matches("[data-dark], [data-jumps]");
  const beat = Math.min(...times);
  let steps: string | undefined;
  const takes = Math.round(Math.min(Math.max(beat, SHORT), LONG));
  if (had && moves && times.length > 1 && beat > SOON && beat < LATE) {
    const { width, height } = sizeOf(box);
    steps = stepsOf(Math.abs(share - had.share) * Math.max(width, height) * long, takes);
  }
  const put = (name: string, value: string) => {
    if (node.style.getPropertyValue(name) !== value) node.style.setProperty(name, value);
  };
  put("--glide", steps ? `${takes}ms` : moves && isCalm() ? USUAL : "");
  put("--glides", steps ?? "");
}
