// What it costs to draw a mark. Filling a page takes far longer than filling a dot, and the browser does it later, where nobody measures
// it: so it is reckoned before. Pure.
import { PAGE_COST } from "./limits";
import type { Mark, Paint } from "./marks";
import type { Box, Size } from "./messages";

const isGradient = (one: Paint | undefined) => one !== undefined && "stops" in one;

/** The px both of them cover, of the first and a box from edge to edge. */
const shared = ([x, y, w, h]: number[], on: Box) => {
  const across = Math.min(Math.max(x, x + w), on.x + on.w) - Math.max(Math.min(x, x + w), on.x);
  const down = Math.min(Math.max(y, y + h), on.y + on.h) - Math.max(Math.min(y, y + h), on.y);
  return Math.max(across, 0) * Math.max(down, 0);
};

function boundsOf(points: number[]): number[] {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < points.length; i += 2) {
    [left, right] = [Math.min(left, points[i]), Math.max(right, points[i])];
    [top, bottom] = [Math.min(top, points[i + 1]), Math.max(bottom, points[i + 1])];
  }
  return points.length > 0 ? [left, top, right - left, bottom - top] : [0, 0, 0, 0];
}

/** The box a mark fills at most, and how long its line is. */
function reachOf(mark: Exclude<Mark, { is: "out" }>): { box: number[]; line: number } {
  const [x, y, w, h] = mark.at;
  if (mark.is === "circle") return { box: [x - w, y - w, w * 2, w * 2], line: Math.abs(w) * 2 * Math.PI };
  if (mark.is === "ellipse") return { box: [x - w, y - h, w * 2, h * 2], line: (Math.abs(w) + Math.abs(h)) * 4 };
  if (mark.is !== "path" && mark.is !== "curve") return { box: mark.at, line: (Math.abs(w) + Math.abs(h)) * 2 };
  const { at } = mark;
  let line = 0;
  for (let i = 2; i < at.length; i += 2) line += Math.hypot(at[i] - at[i - 2], at[i + 1] - at[i - 1]);
  return { box: boundsOf(at), line: mark.look.isClosed ? line * 2 : line };
}

/** A shape is 1, and more with a gradient, a glow, and each page it fills. */
export function costOf(mark: Mark, { width, height }: Size): number {
  if (mark.is === "out") return 0;
  const page = { x: 0, y: 0, w: width, h: height };
  const all = Math.max(width * height, 1);
  const { box, line } = reachOf(mark);
  if (mark.is === "in") return 1 + (PAGE_COST * shared(box, page)) / all;
  const { fill, stroke, glow, turn, width: thick } = mark.look;
  // One that is turned can lie on the page with what stands beside it.
  const inside = turn === 0 ? shared(box, page) : Math.min(Math.abs(box[2] * box[3]), all);
  const filled = fill || mark.is === "image" ? inside : 0;
  const lined = stroke ? Math.min(line * thick, all) : 0;
  const paints = 1 + Number(isGradient(fill)) + Number(isGradient(stroke)) + glow;
  return paints * (1 + (PAGE_COST * (filled + lined)) / all);
}
