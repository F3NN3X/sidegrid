// A graph with another scale than before comes to it, and doesn't jump there. It is drawn for the new one at once, and squeezed or stretched
// so that it begins as it was. One that slides is behind, so that is done before a new peak is seen.

import { onTime } from "../../frames";
import { stepsOf } from "../../pace";
import { sizeOf } from "../../wide";

/** The ends of a scale as they are drawn: of a logarithmic one these are the logarithms. */
export interface Ends {
  low: number;
  high: number;
}
/** Where a line grows from in the drawing, and how far up that goes, or down when it is less than 0. */
export interface Ground {
  foot: number;
  reach: number;
}

/** So many ms it takes: less than a graph is behind. */
const TAKES = 600;
/** In so many straight parts. */
const PARTS = 8;

/** So many times the height it is drawn at, and so much more, is where something stands in a scale with the ends `seen`. Pure. */
export function squeezed(seen: Ends, drawn: Ends, { foot, reach }: Ground): [times: number, by: number] {
  const whole = seen.high - seen.low || 1;
  const times = (drawn.high - drawn.low) / whole;
  return [times, foot * (1 - times) - (reach * (drawn.low - seen.low)) / whole];
}

/** The scale of one graph, and how far it has come to it. */
export class Rescale {
  #was: Ends | undefined;
  #now: Ends | undefined;
  #began = 0;
  #going: Animation[] = [];

  /** The ends that are seen so many ms from now. */
  #seen(after: number): Ends | undefined {
    const [was, now] = [this.#was, this.#now];
    const share = (performance.now() + after - this.#began) / TAKES;
    return was && now && share < 1 ? between(was, now, share) : now;
  }

  /** The graph is drawn for these from now on. `isSeen`: it comes to them, each of `lines` from its own ground. */
  to(now: Ends, isSeen: boolean, plot: Element, lines: [node: Element, ground: Ground][]) {
    const was = isSeen ? this.#seen(0) : undefined;
    if (was && this.#now?.low === now.low && this.#now.high === now.high) return;
    for (const one of this.#going) one.cancel();
    [this.#was, this.#now, this.#began, this.#going] = [was, now, performance.now(), []];
    if (!was) return;
    for (const [node, ground] of lines) {
      const [times, by] = squeezed(was, now, ground);
      const ends = [ground.foot, ground.foot - ground.reach].map((at) => Math.abs(at * times + by - at));
      const way = (Math.max(...ends) / 100) * sizeOf(plot).height;
      const easing = stepsOf(way, TAKES);
      if (!easing) continue;
      const frames = Array.from({ length: PARTS + 1 }, (_, i) => {
        const [times, by] = squeezed(between(was, now, i / PARTS), now, ground);
        return { transform: `matrix(1, 0, 0, ${times.toFixed(4)}, 0, ${by.toFixed(3)})` };
      });
      const one = node.animate(frames, { duration: TAKES, easing });
      onTime(one);
      this.#going.push(one);
    }
  }

  /** Where a height of the drawing is seen so many ms from now. */
  at(high: number, after: number, ground: Ground): number {
    const [seen, now] = [this.#seen(after), this.#now];
    if (!seen || !now || seen === now) return high;
    const [times, by] = squeezed(seen, now, ground);
    return high * times + by;
  }
}

/** Fast at first: a peak that comes in right away is never higher than the graph. */
function between(was: Ends, now: Ends, share: number): Ends {
  const on = 1 - (1 - share) ** 3;
  return { low: was.low + (now.low - was.low) * on, high: was.high + (now.high - was.high) * on };
}
