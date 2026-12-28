// The drawings of a theme. Each is read once from the server's clean copy with the XML parser, held against what a drawing may have once
// more, and its marks are made into CSS that only looks at --share and data-now. After that a value writes one number into a copy of it.
import { blink } from "./blink";
import type { Palette } from "./colors";
import { isRole, paint, within } from "./paint";
import { numbers } from "./path";
import { run } from "./stream";

const SVG = "http://www.w3.org/2000/svg";
const words = (text: string) => new Set(text.trim().split(/\s+/));

const ELEMENTS = words(
  `svg g path rect circle ellipse line polyline polygon defs linearGradient radialGradient stop pattern clipPath mask title desc`,
);
const COLORS = words("fill stroke stop-color");
const REFERS = words("clip-path mask");
const ATTRIBUTES = words(
  `id aria-hidden viewBox preserveAspectRatio transform stroke-width stroke-linecap stroke-linejoin stroke-miterlimit stroke-dasharray
  stroke-dashoffset opacity fill-opacity stroke-opacity fill-rule clip-rule paint-order vector-effect x y width height rx ry cx cy r x1 y1 x2
  y2 points d pathLength fx fy fr gradientUnits gradientTransform spreadMethod offset stop-opacity patternUnits patternContentUnits
  patternTransform clipPathUnits maskUnits maskContentUnits data-stroke data-fill data-rotate data-at data-move data-scale data-show
  data-slot data-on data-loop data-repeat data-slice data-out data-sides`,
);
const LOOPS = words("spin sway bob drift pulse breathe stream blink fall");
/** The most loops in a drawing, and the most numbers in a list of its dashes. */
const [MOST_LOOPS, MOST_DASHES] = [40, 16];
/** The shortest and the longest a round takes, in seconds. */
const [SHORTEST, LONGEST] = [1, 600];
/** The most a drawing has, and the farthest its numbers go: the checker's own limits. */
const [MOST, FARTHEST, LARGEST] = [5000, 100_000, 20_000];

/** A place in a drawing where the app writes, in the drawing's own px from its top left. */
export interface Slot {
  x: number;
  y: number;
  width: number;
  height: number;
  /** The colour it stands on, when that isn't the card's. */
  on?: string;
}

export interface Drawing {
  /** With its marks as CSS. Never put on a page itself. */
  readonly svg: SVGSVGElement;
  readonly width: number;
  readonly height: number;
  readonly slots: ReadonlyMap<string, Slot>;
  /** What is repeated along a bar. */
  readonly cell?: Element;
  /** For a frame that is cut in nine: how far in from each side its corners reach, in px, and how far it reaches out. */
  readonly frame?: { slice: number[]; out: number; isRepeated: boolean };
  /** What a copy of it costs: its nodes, and how much in it the browser moves. */
  readonly nodes: number;
  readonly moving: number;
  /** Whether something in it goes on and off. */
  readonly blinks: boolean;
}

/** Why a drawing isn't drawn. */
class Refused extends Error {}

/** The id it refers to, or undefined when it is anything else. */
const idIn = (value: string) => /^url\((["']?)#([\w.-]+)\1\)$/.exec(value.trim())?.[2];

function checkAttribute(node: Element, name: string, value: string, palette: Palette) {
  if (name === "xmlns" && value === SVG) return;
  const isColor = COLORS.has(name);
  if (!isColor && !REFERS.has(name) && !ATTRIBUTES.has(name)) throw new Refused(`it has ${name}`);
  if (name === "stroke-dasharray" && numbers(value).length > MOST_DASHES)
    throw new Refused("it has too many numbers in its dashes");
  if (value === "none" || (idIn(value) !== undefined && (isColor || REFERS.has(name)))) return;
  if (isColor) {
    // An icon is in the colour of the text beside it, whatever its file says: the checker writes it so, and lets no other drawing have it.
    if (value === "currentColor") return;
    const color = paint(value, "own", palette);
    if (!color) throw new Refused(`invalid colour ${value.slice(0, 40)}`);
    node.setAttribute(name, color);
  } else if (REFERS.has(name) || /url|[:;]|\/\//i.test(value))
    throw new Refused(`it has ${name}="${value.slice(0, 40)}"`);
  else if (name !== "id" && (value.match(/\d+(\.\d*)?(e[+-]?\d+)?/gi) ?? []).some((one) => Number(one) > FARTHEST))
    throw new Refused(`it has a number in ${name} that is too large`);
}

function read(text: string, palette: Palette): SVGSVGElement {
  // One of our own has no namespace written in it.
  const whole = /^<svg[^>]*\sxmlns=/.test(text) ? text : text.replace(/^\s*<svg/, `<svg xmlns="${SVG}"`);
  const svg = new DOMParser().parseFromString(whole, "image/svg+xml").documentElement;
  if (svg.namespaceURI !== SVG || svg.localName !== "svg" || svg.querySelector("parsererror"))
    throw new Refused("it is no drawing");
  const all = [svg, ...svg.querySelectorAll("*")];
  if (all.length > MOST) throw new Refused("it has too much in it");
  for (const node of all) {
    if (node.namespaceURI !== SVG || !ELEMENTS.has(node.localName)) throw new Refused(`it has <${node.localName}>`);
    for (const { name, value } of [...node.attributes]) checkAttribute(node, name, value, palette);
  }
  for (const node of svg.querySelectorAll("title, desc")) node.remove();
  return svg as unknown as SVGSVGElement;
}

/** Puts a group round it, for a mark that moves it: what it has as a transform itself stays. */
function wrapped(node: Element): SVGGElement {
  const group = node.ownerDocument.createElementNS(SVG, "g");
  node.replaceWith(group);
  group.append(node);
  return group;
}

/** Numbers of a mark, as many as it has to have. */
function marked(node: Element, name: string, count = 2): number[] | undefined {
  const all = numbers(node.getAttribute(name));
  return all.length === count && all.every(Number.isFinite) ? all : undefined;
}

/** From one number to another as the value goes from nothing to full. */
const along = (from: number, to: number, unit = "") => `calc(${from}${unit} + ${to - from}${unit} * var(--share, 0))`;

const DIRECTIONS: Record<string, (rest: string) => string> = {
  up: (rest) => `inset(${rest} 0 0 0)`,
  down: (rest) => `inset(0 0 ${rest} 0)`,
  left: (rest) => `inset(0 0 0 ${rest})`,
  right: (rest) => `inset(0 ${rest} 0 0)`,
};

/** The marks as CSS. `view` is what the drawing's own px begin at, and its middle. */
function moved(svg: SVGSVGElement, view: { x: number; y: number; width: number; height: number }) {
  const put = (node: Element, name: string, value: string) =>
    (node as unknown as ElementCSSInlineStyle).style.setProperty(name, value);
  const about = (node: Element, from: Element) => {
    const [x, y] = marked(from, "data-at") ?? [view.x + view.width / 2, view.y + view.height / 2];
    put(node, "transform-box", "view-box");
    put(node, "transform-origin", `${x - view.x}px ${y - view.y}px`);
  };
  for (const node of svg.querySelectorAll("[data-stroke]")) {
    node.setAttribute("pathLength", "100");
    put(node, "stroke-dasharray", `${along(0, 100, "px")} 200px`);
  }
  for (const node of svg.querySelectorAll("[data-fill]")) {
    const way = DIRECTIONS[node.getAttribute("data-fill") ?? ""];
    const group = wrapped(node);
    if (way) put(group, "clip-path", way(along(100, 0, "%")));
    group.setAttribute("data-fill", "");
    node.removeAttribute("data-fill");
  }
  for (const node of [...svg.querySelectorAll("[data-loop]")]) {
    const [kind, seconds, later] = (node.getAttribute("data-loop") ?? "").trim().split(/\s+/);
    node.removeAttribute("data-loop");
    if (!LOOPS.has(kind)) continue;
    const group = wrapped(node);
    group.setAttribute("data-loop", kind);
    // It slides by half of its own width.
    if (kind === "drift") put(group, "transform-box", "fill-box");
    else about(group, node);
    put(group, "--round", `${within(Number(seconds), SHORTEST, LONGEST) ?? 4}s`);
    const ahead = within(Number(later), 0, LONGEST);
    if (ahead) put(group, "--ahead", String(ahead));
    moveShow(node, group);
    if (kind === "fall") {
      put(group, "--far", `${view.height}px`);
      group.append(above(node, view.height));
    }
    if (kind === "stream") run(group, [view.x, view.y, view.width, view.height]);
  }
  for (const node of [...svg.querySelectorAll("[data-rotate], [data-move], [data-scale]")]) {
    const [turn, move, scale] = ["data-rotate", "data-move", "data-scale"].map((name) => marked(node, name));
    const ways = [
      move && `translate(${along(0, move[0], "px")}, ${along(0, move[1], "px")})`,
      turn && `rotate(${along(turn[0], turn[1], "deg")})`,
      scale && `scale(${along(scale[0], scale[1])})`,
    ].filter(Boolean);
    if (ways.length === 0) continue;
    const group = wrapped(node.parentElement?.hasAttribute("data-loop") ? node.parentElement : node);
    about(group, node);
    put(group, "transform", ways.join(" "));
    group.setAttribute("data-moves", "");
  }
}

/** The same once more, a whole drawing higher: what falls out below comes in again at the top. */
function above(node: Element, height: number): Element {
  const again = node.cloneNode(true) as Element;
  // What moves with the value moves the group round both.
  for (const name of ["data-rotate", "data-move", "data-scale"]) again.removeAttribute(name);
  const group = node.ownerDocument.createElementNS(SVG, "g");
  group.setAttribute("transform", `translate(0 ${-height})`);
  group.append(again);
  return group;
}

/** What is there only at times doesn't go round while it isn't. */
function moveShow(from: Element, to: Element) {
  const show = from.getAttribute("data-show");
  if (show === null) return;
  to.setAttribute("data-show", show);
  from.removeAttribute("data-show");
}

function slotsIn(svg: SVGSVGElement, left: number, top: number): Map<string, Slot> {
  const slots = new Map<string, Slot>();
  for (const node of svg.querySelectorAll("[data-slot]")) {
    const [x, y, width, height] = ["x", "y", "width", "height"].map((name) => Number(node.getAttribute(name) ?? 0));
    const name = node.getAttribute("data-slot") ?? "";
    if ([x, y, width, height].every(Number.isFinite) && width > 0 && height > 0)
      slots.set(name, { x: x - left, y: y - top, width, height, on: node.getAttribute("data-on") ?? undefined });
    node.remove();
  }
  return slots;
}

function frameOf(svg: SVGSVGElement): Drawing["frame"] {
  const slice = numbers(svg.getAttribute("data-slice"));
  if (slice.length === 0 || slice.length > 4 || !slice.every((one) => one >= 0 && one <= LARGEST)) return undefined;
  const out = within(Number(svg.getAttribute("data-out") ?? 0), 0, 200) ?? 0;
  return { slice, out, isRepeated: svg.getAttribute("data-sides") === "repeat" };
}

/** Where the browser can't move something by itself. */
const NO_LOOP = "[data-repeat][data-loop], :is([data-loop], [data-repeat], mask, clipPath, pattern, defs) [data-loop]";

/** Reads a drawing. It fails with why, in a few words, for one that can't be drawn. */
export function readDrawing(text: string, palette: Palette): Drawing {
  const svg = read(text, palette);
  const [x, y, width, height] = numbers(svg.getAttribute("viewBox"));
  if (![x, y, width, height].every(Number.isFinite) || width <= 0 || height <= 0 || Math.max(width, height) > LARGEST)
    throw new Refused("it has no size");
  const [slots, frame] = [slotsIn(svg, x, y), frameOf(svg)];
  if (svg.querySelectorAll("[data-loop]").length > MOST_LOOPS)
    throw new Refused(`it has more than ${MOST_LOOPS} loops`);
  if (svg.querySelector(NO_LOOP))
    throw new Refused("it has a loop in a loop, a cell, a mask, a clip path or a pattern");
  moved(svg, { x, y, width, height });
  svg.setAttribute("aria-hidden", "true");
  if (svg.querySelector("[data-stroke], [data-fill], [data-moves]")) svg.setAttribute("class", "moves");
  const count = (what: string) => svg.querySelectorAll(what).length;
  const [cell, nodes, moving] = [svg.querySelector("[data-repeat]") ?? undefined, count("*"), count(MOVES)];
  return { svg, width, height, slots, frame, cell, nodes, moving, blinks: svg.querySelector(BLINKS) !== null };
}

let last = 0;
/** Its ids are its own: what refers to one never finds that of another drawing. */
export function ownIds(copy: Element) {
  const named = [copy, ...copy.querySelectorAll("[id]")].filter((node) => node.id);
  if (named.length === 0) return;
  const before = `d${++last}-`;
  for (const node of named) node.id = before + node.id;
  for (const node of [copy, ...copy.querySelectorAll("*")])
    for (const name of [...COLORS, ...REFERS]) {
      const id = idIn(node.getAttribute(name) ?? "");
      if (id !== undefined) node.setAttribute(name, `url(#${before}${id})`);
    }
}

/** What the browser moves by itself. */
const MOVES = '[data-loop]:not([data-loop="stream"], [data-loop="blink"]), [data-run]';
const BLINKS = '[data-loop="blink"]';
/** The most of those on a page. Each is a layer of its own. */
const MOST_MOVES = 200;
/** The copies that have some. One that was only just made isn't on the page yet. */
let going: { copy: WeakRef<Element>; loops: number; since: number }[] = [];
const SOON = 1000;

/** Whether there is room for so many more. */
function mayGo(copy: Element, loops: number): boolean {
  const now = performance.now();
  going = going.filter(({ copy, since }) => {
    const one = copy.deref();
    return one !== undefined && (one.isConnected || now - since < SOON);
  });
  if (going.reduce((sum, one) => sum + one.loops, loops) > MOST_MOVES) return false;
  going.push({ copy: new WeakRef(copy), loops, since: now });
  return true;
}

/**
 * Where the clock of the page is in a round of each loop, so those that are as long go together, whenever they were drawn, but for as much
 * as one says that it is ahead.
 */
function begun(copy: Element) {
  const now = Number(document.timeline.currentTime ?? 0) / 1000;
  for (const node of copy.querySelectorAll<SVGElement>("[data-loop]")) {
    const round = Number.parseFloat(node.style.getPropertyValue("--round")) || 4;
    const ahead = Number.parseFloat(node.style.getPropertyValue("--ahead")) || 0;
    node.style.setProperty("--begun", `${-((now + ahead) % round).toFixed(3)}s`);
  }
}

/** A drawing on the page. How it stands in its place is as it says itself, or `fit`. */
export function copyOf({ svg, moving, blinks }: Drawing, fit?: string): SVGSVGElement {
  const copy = document.importNode(svg, true);
  ownIds(copy);
  if (blinks) blink(copy.querySelectorAll<SVGElement>(BLINKS));
  if (moving > 0) {
    begun(copy);
    copy.toggleAttribute("data-still", !mayGo(copy, moving));
    // What drifts slides out of its place, and the browser draws text beside a layer less sharp when that can reach it.
    copy.setAttribute("data-cut", "");
  }
  if (fit) copy.setAttribute("preserveAspectRatio", fit);
  if (/slice/.test(copy.getAttribute("preserveAspectRatio") ?? "")) copy.setAttribute("data-cut", "");
  return copy;
}

/** Its colours filled in, as a picture for a background: nothing in it moves. `now` are the words it is drawn for. */
export function asPicture(
  { svg, width, height }: Drawing,
  palette: Palette,
  now: string[],
  { alpha = 1, level = "lit" } = {},
) {
  const copy = svg.cloneNode(true) as SVGSVGElement;
  for (const node of copy.querySelectorAll("[data-show]"))
    if (!now.some((word) => words(node.getAttribute("data-show") ?? "").has(word))) node.remove();
  const colors: Palette = { ...palette, level: palette[level] };
  for (const node of [copy, ...copy.querySelectorAll<SVGElement>("*")]) {
    for (const name of [...node.style]) node.style.removeProperty(name);
    node.removeAttribute("class");
    for (const name of COLORS) {
      const color = plain(node.getAttribute(name), colors);
      if (color) node.setAttribute(name, color);
    }
  }
  copy.setAttribute("width", String(width));
  copy.setAttribute("height", String(height));
  if (alpha < 1) copy.setAttribute("opacity", String(alpha));
  return `url("data:image/svg+xml,${encodeURIComponent(new XMLSerializer().serializeToString(copy))}")`;
}

/** What `paint` made of a name, as the colour itself. */
function plain(value: string | null, palette: Palette): string | undefined {
  const [, name, share] = /var\(--(?:own|shape)-([a-z0-9-]+)\)(?: (\d+)%)?/.exec(value ?? "") ?? [];
  if (!name || !isRole(name)) return undefined;
  const alpha = Math.round((Number(share ?? 100) / 100) * 255);
  return `${palette[name]}${alpha.toString(16).padStart(2, "0")}`;
}
