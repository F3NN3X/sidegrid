// Has a graph slide on between two readings. It is drawn once, with what comes next beyond its edge, and the finished picture is moved: no line
// is drawn for that.
import { frameTime, untilNext } from "../../frames";
import { stepsOf } from "../../pace";
import { above } from "../../theme/blink";
import { sizeOf } from "../../wide";
import { isCalm } from "../sound/given";

/** So many ms it is behind: what it slides to has to be there. A graph is drawn again each second. */
export const BEHIND = 1000;
/** For so long it goes on when nothing new is drawn by then, as on a busy PC. */
export const LASTS = 1600;
/** The mark at the end of a line is told how high that is at so many moments, all as far apart. */
const LOOKS = 16;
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

/** Whether a graph of so many ms slides there now. */
export function slides(plot: Element, span: number): boolean {
  if ((sizeOf(plot).width * 1000) / span < LEAST || document.hidden || isCalm()) return false;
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
  const wanted = (STEP * span) / sizeOf(plot).width;
  // With a limit it moves only when there may be a picture, as all else does.
  const step = every > 0 ? Math.ceil(wanted / every - 0.001) * every : wanted;
  const count = Math.max(Math.floor(LASTS / step + 0.001), 1);
  const now = performance.now();
  const go = (node: Element, places: string[], easing: string) => {
    const frames = places.map((transform) => ({ transform }));
    const one = node.animate(frames, { duration: LASTS, easing, fill: "forwards" });
    if (every > 0) one.startTime = now - (every - untilNext(every, now));
    return one;
  };
  // So many steps of that length, and then it stands.
  const even = every > 0 || step > USUAL ? stepped(count, (count * step) / LASTS) : "linear";
  const all = [go(moves, ["none", `translateX(${((-100 * LASTS) / span).toFixed(4)}%)`], even)];
  for (const { node, by } of leads) {
    // It can go far up while the line hardly goes on, so it has steps of its own.
    const way = by.slice(1).reduce((sum, one, i) => sum + Math.abs(one - by[i]), 0);
    const steps = stepsOf((way / 100) * sizeOf(plot).height, LASTS);
    const places = by.map((one) => `translateY(${one.toFixed(2)}%)`);
    if (steps) all.push(go(node, places, steps));
  }
  going.set(plot, all);
}
