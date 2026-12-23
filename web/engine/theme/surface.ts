// The surface of a box that CSS has nothing for, as nodes: each part of it follows the outline at the size the box has. Colours are those of
// the sheet, by name.
import type { Box, LineStyle, Shadow } from "../../formats/types";
import { boxRules, isDrawn, type Painting, type Rules, styled } from "./box";
import { firstOf, gradientNode, isGradient } from "./gradient";
import { paint, within } from "./paint";
import { type Corner, cornersOf, grown, outline, type Size } from "./shape";

const SVG = "http://www.w3.org/2000/svg";
/** Further than this from a box nothing of it is seen, in px: the largest shadow with its blur. */
const FAR = 700;

export function node(name: string, rules: Rules = {}, ...inside: Element[]): HTMLElement {
  const made = document.createElement("i");
  made.className = name;
  for (const [property, value] of Object.entries(rules)) made.style.setProperty(property, value);
  made.append(...inside);
  return made;
}

/** One path, in a drawing as large as the box. */
function drawn(path: string, attributes: Record<string, string | undefined>, blur = 0): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  const line = document.createElementNS(SVG, "path");
  line.setAttribute("d", path);
  for (const [name, value] of Object.entries(attributes)) if (value !== undefined) line.setAttribute(name, value);
  if (blur > 0) svg.style.setProperty("filter", `blur(${blur}px)`);
  svg.append(line);
  return svg;
}

const clip = (path: string): Rules => ({ "clip-path": `path(evenodd, "${path}")` });
const round = ({ width, height }: Size, by: number) => `M${-by} ${-by}H${width + by}V${height + by}H${-by}Z`;

interface Sized {
  x: number;
  y: number;
  blur: number;
  spread: number;
  color: string;
}

function sized({ x, y, blur, spread, color }: Shadow, { palette }: Painting): Sized[] {
  const found = paint(color, "own", palette);
  const [across, down] = [within(x ?? 0, -200, 200), within(y ?? 0, -200, 200)];
  const [soft, more] = [within(blur ?? 0, 0, 200), within(spread ?? 0, -100, 100)];
  if (!found || across === undefined || down === undefined || soft === undefined || more === undefined) return [];
  return [{ x: across, y: down, blur: soft, spread: more, color: found }];
}

interface Outlined {
  size: Size;
  corners: Corner[];
  hand: number;
  seed: number;
  /** The outline itself. */
  edge: string;
}

/** What falls outside the box, and none of it under the box: that can be seen through. The first one lies on top. */
function outside(all: Sized[], { size, corners, hand, seed, edge }: Outlined): HTMLElement[] {
  if (all.length === 0) return [];
  const shadows = all.toReversed().map(({ x, y, blur, spread, color }) => {
    const larger = { width: size.width + spread * 2, height: size.height + spread * 2 };
    const path = outline(larger, grown(corners, spread), { hand, seed, from: [x - spread, y - spread] });
    return drawn(path, { fill: color }, blur / 2);
  });
  return [node("outside", clip(`${round(size, FAR)}${edge}`), ...shadows)];
}

/** What falls inward: all round a hole that is as much smaller as it spreads. */
function inside(all: Sized[], { size, corners, hand, seed, edge }: Outlined, under: number): HTMLElement[] {
  if (all.length === 0) return [];
  const shadows = all.toReversed().map(({ x, y, blur, spread, color }) => {
    const by = spread + under;
    const smaller = { width: Math.max(size.width - by * 2, 0), height: Math.max(size.height - by * 2, 0) };
    const hole = outline(smaller, grown(corners, -by), { hand, seed, from: [x + by, y + by] });
    return drawn(`${round(size, FAR)}${hole}`, { fill: color, "fill-rule": "evenodd" }, blur / 2);
  });
  return [node("inside", clip(edge), ...shadows)];
}

/** How long the parts of a broken line are, by how wide it is. */
const DASHES: Record<string, (width: number) => Record<string, string>> = {
  dashed: (width) => ({ "stroke-dasharray": `${Math.max(3, width * 4)} ${Math.max(3, width * 3)}` }),
  dotted: (width) => ({ "stroke-dasharray": `0 ${Math.max(2, width * 2.6)}`, "stroke-linecap": "round" }),
};

function line({ color, width, style = "solid", sides }: LineStyle, of: Outlined, { palette }: Painting): Element[] {
  const { size, corners, hand, seed } = of;
  const wide = within(width ?? 1, 0, 40);
  const gradient = isGradient(color) ? gradientNode(color, size, "own", palette) : undefined;
  const stroke = gradient?.url ?? paint(firstOf(color), "own", palette);
  if (!stroke || !wide) return [];
  // Whatever of it is drawn is in the same root, so all of it finds the gradient.
  const defs = gradient ? [document.createElementNS(SVG, "svg")] : [];
  if (gradient) defs[0].append(gradient.node);
  const about = {
    fill: "none",
    stroke,
    "stroke-width": String(wide),
    "stroke-linejoin": "miter",
    ...DASHES[style]?.(wide),
  };
  const along = (inset: number) => drawn(outline(size, corners, { inset, hand, seed }), about);
  if (sides && new Set(sides).size < 4) {
    const [half, { width: w, height: h }] = [wide / 2, size];
    const all = {
      top: `M0 ${half}H${w}`,
      right: `M${w - half} 0V${h}`,
      bottom: `M0 ${h - half}H${w}`,
      left: `M${half} 0V${h}`,
    };
    return [...defs, node("lines", clip(of.edge), drawn(sides.map((side) => all[side] ?? "").join(""), about))];
  }
  if (style !== "double") return [...defs, along(wide / 2)];
  // Two lines with as much between them, in the width of one.
  const third = wide / 3;
  const lines = [third / 2, wide - third / 2].map((inset) => {
    const one = along(inset);
    one.firstElementChild?.setAttribute("stroke-width", String(third));
    return one;
  });
  return [...defs, ...lines];
}

/** Two numbers are the ends between which each box has a turn of its own. */
function turned(turn: Box["turn"], seed: number): Rules {
  const all = [turn ?? 0].flat().map((one) => within(one, -3, 3) ?? 0);
  const [from, to = from] = all;
  const degrees = from + (to - from) * (((seed * 37) % 100) / 100);
  return degrees === 0 ? {} : { transform: `rotate(${degrees.toFixed(2)}deg)` };
}

/** The surface of a box of this size. `seed` gives each its own unsteady hand. */
export function surface(box: Box, size: Size, given: Painting & { seed: number }): HTMLElement {
  const fields = ["fill", "glass"].filter((field) => Object.hasOwn(box, field));
  const corners = cornersOf(box);
  if (!isDrawn(box) || !corners) return node("fill", boxRules(box, [...Object.keys(box), "line"], given));
  const { seed, palette } = given;
  const hand = within(box.hand, 0, 3) ?? 0;
  const of: Outlined = { size, corners, hand, seed, edge: outline(size, corners, { hand, seed }) };
  const edge = box.line ? styled(box.line) : null;
  const isAllRound = !edge?.sides || new Set(edge.sides).size === 4;
  const shadows = [box.shadow ?? []].flat();
  const glow = box.glow ? [{ color: box.glow.color, blur: box.glow.size }] : [];
  const all = (isInside: boolean) =>
    shadows.filter((one) => Boolean(one.inside) === isInside).flatMap((one) => sized(one, { palette }));
  return node(
    "surface",
    turned(box.turn, seed),
    ...outside([...all(false), ...glow.flatMap((one) => sized(one, { palette }))], of),
    node("fill", { ...boxRules(box, fields, given), ...clip(of.edge) }),
    ...inside(all(true), of, isAllRound ? (within(edge?.width ?? (edge ? 1 : 0), 0, 40) ?? 0) : 0),
    ...(edge ? line(edge, of, given) : []),
  );
}
