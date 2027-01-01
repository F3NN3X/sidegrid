// Has a graph slide on between two readings. It is drawn once, with what comes next beyond its edge, and the finished picture is moved: no line
// is drawn for that.
import { frameTime, untilNext } from "../../frames";
import { above } from "../../theme/blink";
import { isCalm } from "../sound/given";

/** So many ms it is behind: what it slides to has to be there. A graph is drawn again each second. */
export const BEHIND = 1000;
/** For so long it goes on when nothing new is drawn by then, as on a busy PC. */
const LASTS = 1600;
/** The mark at the end of a line is told how high that is at so many moments, all as far apart. */
const LOOKS = 8;
/** So much of the time is drawn beyond the edge. */
export const BEYOND = LASTS - BEHIND + 100;
/** A graph that goes less than this in a second, in px, needs no help. */
const LEAST = 0.5;
/** It goes so many px at a time: less is nothing that anybody sees. */
const STEP = 0.5;
/** Milliseconds from one picture of most monitors to the next. */
const USUAL = 1000 / 60;

/** Where the line comes to the edge at those moments, in parts of the whole graph after where it is now. */
export const ahead = (span: number) => Array.from({ length: LOOKS + 1 }, (_, i) => (i * LASTS) / LOOKS / span);

const wide = new WeakMap<Element, number>();
let looks: ResizeObserver | undefined;
/** How wide it is, in px. Asked for when it was drawn, it would have the page laid out. */
function widthOf(node: Element): number {
  if (!wide.has(node)) {
    wide.set(node, 0);
    looks ??= new ResizeObserver((all) => {
      for (const { target, contentRect } of all) wide.set(target, contentRect.width);
    });
    looks.observe(node);
  }
  return wide.get(node) ?? 0;
}

/** Whether a graph of so many ms slides there now. */
export function slides(plot: Element, span: number): boolean {
  if ((widthOf(plot) * 1000) / span < LEAST || document.hidden || isCalm()) return false;
  return above(plot, ".stage")?.matches("[data-calm], [data-dark], [data-jumps]") === false;
}

const going = new WeakMap<Element, Animation[]>();

/** It stands still from now on. */
export function stand(plot: Element) {
  for (const one of going.get(plot) ?? []) one.cancel();
  going.delete(plot);
}

/** The drawing with the mark at the end of a line: it stays at the edge and goes up and down with the line. */
export interface Lead {
  node: Element;
  /** By so many per cent of its height, at each of the moments of `ahead`. */
  by: number[];
}

/** So many steps in this share of the time, as CSS. */
const stepped = (count: number, share: number) => {
  const at = (i: number) => (i * share) / count;
  const all = Array.from({ length: count }, (_, i) => `${at(i)} ${at(i) * 100}% ${at(i + 1) * 100}%`);
  return `linear(${all.join(", ")}, ${share} ${share * 100}%, ${share} 100%)`;
};

/** Slides from where it was drawn just now. */
export function slide(plot: Element, moves: Element, span: number, leads: Lead[]) {
  stand(plot);
  const every = frameTime();
  const wanted = (STEP * span) / widthOf(plot);
  // With a limit it moves only when there may be a picture, as all else does.
  const step = every > 0 ? Math.ceil(wanted / every - 0.001) * every : wanted;
  const count = Math.max(Math.floor(LASTS / step + 0.001), 1);
  const isStepped = every > 0 || step > USUAL;
  const timing = { duration: LASTS, fill: "forwards" } as const;
  const now = performance.now();
  const go = (node: Element, places: string[]) => {
    const frames = places.map((transform) => ({ transform }));
    const one = node.animate(frames, timing);
    if (!isStepped) return one;
    // So many steps of that length, and then it stands.
    const share = (count * step) / LASTS;
    one.effect?.updateTiming({ easing: stepped(count, share) });
    if (every > 0) one.startTime = now - (every - untilNext(every, now));
    return one;
  };
  const all = [go(moves, ["none", `translateX(${((-100 * LASTS) / span).toFixed(4)}%)`])];
  for (const { node, by } of leads)
    if (by.some((one) => Math.abs(one) > 0.05))
      all.push(
        go(
          node,
          by.map((one) => `translateY(${one.toFixed(2)}%)`),
        ),
      );
  going.set(plot, all);
}
