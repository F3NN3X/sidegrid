// Has a graph slide on between two readings. It is drawn once, with what comes next beyond its edge, and the finished picture is moved: no line
// is drawn for that.
import { frameTime } from "../../frames";
import { above } from "../../theme/blink";
import { isCalm } from "../sound/given";

/** So many ms it is behind: what it slides to has to be there. A graph is drawn again each second. */
export const BEHIND = 1000;
/** For so long it goes on when nothing new is drawn by then, as on a busy PC. */
const LASTS = 1600;
/** So much of the time is drawn beyond the edge. */
export const BEYOND = LASTS - BEHIND + 100;
/** A graph that goes less than this in a second, in px, needs no help. */
const LEAST = 0.5;
/** It goes so many px at a time: less is nothing that anybody sees. */
const STEP = 0.5;
/** Milliseconds from one picture of most monitors to the next. */
const USUAL = 1000 / 60;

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

/** The drawing with the mark at the end of a line: it stays at the edge and goes up and down with the line, by so many per cent of its height. */
export interface Lead {
  node: Element;
  by: number;
}

/** Slides from where it was drawn just now. */
export function slide(plot: Element, moves: Element, span: number, leads: Lead[]) {
  stand(plot);
  const steps = Math.ceil((widthOf(plot) * LASTS) / span / STEP);
  const most = Math.floor(LASTS / (frameTime() || USUAL));
  const easing = steps < most || frameTime() > 0 ? `steps(${Math.min(steps, most)})` : "linear";
  const go = (node: Element, to: string) =>
    node.animate([{ transform: "none" }, { transform: to }], { duration: LASTS, easing, fill: "forwards" });
  const all = [go(moves, `translateX(${((-100 * LASTS) / span).toFixed(4)}%)`)];
  for (const { node, by } of leads) if (Math.abs(by) > 0.05) all.push(go(node, `translateY(${by.toFixed(2)}%)`));
  going.set(plot, all);
}
