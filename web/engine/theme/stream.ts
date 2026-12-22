// The dashes that run along a line. As a line with another start for its dashes they would have the page laid out and painted at each step.
// So each straight piece of the line has dashes of its own that are moved along behind a window, and the browser does that by itself.
import { dataOf, type Point, piecesOf, straight } from "./path";

/** How far a dash runs in a round, in the drawing's own px. */
const RUN = 240;
/** Straight pieces a curve is made into, and the most pieces that dashes run along in a drawing: each is a layer. */
const [CURVE, MOST] = [8, 24];

/** What this one has, or the nearest round it that says. */
const near = (node: Element, name: string) => node.closest(`[${name}]`)?.getAttribute(name) ?? "none";

const SVG = "http://www.w3.org/2000/svg";

function made(name: string, attributes: Record<string, string | number>, ...inside: Element[]): SVGElement {
  const node = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, String(value));
  node.append(...inside);
  return node;
}

interface Straight {
  from: Point;
  long: number;
  turn: number;
  /** How far along the line it begins. */
  at: number;
  /** Whether it begins a line of its own. */
  isFirst: boolean;
}

function straightsOf(data: string): Straight[] {
  const all: Straight[] = [];
  let at = 0;
  for (const piece of piecesOf(data)) {
    let [from, { isFirst }] = [piece.from, piece];
    if (isFirst) at = 0;
    for (const to of straight(piece, CURVE)) {
      const [x, y] = [to[0] - from[0], to[1] - from[1]];
      const long = Math.hypot(x, y);
      if (long > 0) {
        all.push({ from, long, turn: Math.atan2(y, x), at, isFirst });
        isFirst = false;
      }
      at += long;
      from = to;
    }
  }
  return all;
}

/** How far two pieces reach over the corner between them, so there is no gap on the outside of it. */
function reach(one: Straight | undefined, next: Straight | undefined, wide: number): number {
  if (!one || !next || next.isFirst) return 0;
  const turn = Math.abs(Math.atan2(Math.sin(next.turn - one.turn), Math.cos(next.turn - one.turn)));
  return Math.min(Math.tan(turn / 2), 1) * (wide / 2);
}

/** Has the dashes of every shape in this loop run. `view` is the drawing's own. */
export function run(loop: Element, view: number[]) {
  const { ownerDocument } = loop;
  for (const shape of loop.querySelectorAll("path, line, polyline, polygon, circle, ellipse, rect")) {
    const data = dataOf(shape, view);
    const isDashed = near(shape, "stroke") !== "none" && near(shape, "stroke-dasharray") !== "none";
    if (data === undefined || shape.hasAttribute("data-stroke") || !isDashed) continue;
    // A window is as wide as its line, and nobody knows how wide this one is.
    if (near(shape, "vector-effect") === "non-scaling-stroke") continue;
    const wide = Math.abs(Number.parseFloat(shape.closest("[stroke-width]")?.getAttribute("stroke-width") ?? "1")) || 0;
    const all = straightsOf(data);
    if (ownerDocument.querySelectorAll("[data-run]").length + all.length > MOST)
      throw new Error(`its dashes run along more than ${MOST} pieces`);
    const windows = all.map((one, i) => {
      const [before, after] = [reach(all[i - 1], one, wide), reach(one, all[i + 1], wide)];
      // No drawing has an id that begins with a digit.
      const id = `0-${ownerDocument.querySelectorAll("clipPath").length + i}`;
      const window = { x: -before, y: -wide, width: one.long + before + after, height: wide * 2 };
      const dashes = made("path", {
        d: `M${-RUN - before} 0H${one.long + after}`,
        "stroke-dashoffset": one.at - before,
        "data-run": "",
      });
      const place = `translate(${one.from.join(" ")}) rotate(${(one.turn * 180) / Math.PI})`;
      return [
        made("clipPath", { id }, made("rect", window)),
        made("g", { transform: place, "clip-path": `url(#${id})` }, dashes),
      ];
    });
    const lines = made("g", {});
    // What the shape says of its line, and where it lies, is said of all of them.
    for (const { name, value } of shape.attributes)
      if (/^(stroke|opacity|transform|vector-effect|data-|clip-path|mask)/.test(name) && name !== "stroke-dashoffset")
        lines.setAttribute(name, value);
    const filled = shape.cloneNode(true) as Element;
    filled.setAttribute("stroke", "none");
    if (near(shape, "fill") !== "none") lines.append(filled);
    for (const { name } of [...filled.attributes])
      if (/^(opacity|transform|data-|clip-path|mask)/.test(name)) filled.removeAttribute(name);
    lines.append(...windows.flat());
    shape.replaceWith(ownerDocument.adoptNode(lines));
  }
}
