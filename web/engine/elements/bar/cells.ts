// A bar made of cells, as a theme draws one: the cell it draws is repeated along the bar. Those that are alike are one path with a pattern
// each, so a long bar has no more nodes than a short one, and a value only moves where one kind ends and the next begins.
import type { Palette } from "../../theme/colors";
import { asPicture, type Drawing, ownIds } from "../../theme/drawing";
import { underOf } from "../../theme/under";
import { mark } from "../../write";

const SVG = "http://www.w3.org/2000/svg";
/** The fewest cells a bar has, and how much of the bar its highest one falls with each new value. */
const [FEWEST, FALLS] = [3, 0.03];
/** The kinds of cells, from the start of the bar. */
const KINDS = ["full", "part", "rest", "peak", "after"] as const;

let last = 0;
const made = (name: string, attributes: Record<string, string | number>) => {
  const node = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, String(value));
  return node;
};

/** One cell as a picture, as it stands in the bar. `now` are the words it is drawn for, and `level` the role of what is lit. */
export function cellPicture(
  { svg, width, height, ...drawing }: Drawing,
  palette: Palette,
  now: string[],
  isUpright: boolean,
  level?: string,
): string {
  const [x = 0, y = 0] = (svg.getAttribute("viewBox") ?? "").split(/[\s,]+/).map(Number);
  const whole = made("svg", {
    viewBox: isUpright ? `0 0 ${height} ${width}` : `0 0 ${width} ${height}`,
    preserveAspectRatio: "none",
  }) as SVGSVGElement;
  const turned = `${isUpright ? `translate(0 ${width}) rotate(-90) ` : ""}translate(${-x} ${-y})`;
  const inside = made("g", { transform: turned });
  inside.append(...svg.cloneNode(true).childNodes);
  whole.append(inside);
  const size = isUpright ? { width: height, height: width } : { width, height };
  return asPicture({ ...drawing, ...size, svg: whole }, palette, now, { level });
}

export class Cells {
  readonly #bar: HTMLElement;
  readonly #isUpright: boolean;
  /** How many there are, when the widget says so. */
  readonly #blocks?: number;
  readonly #sizes: ResizeObserver;
  #drawing: Drawing | undefined;
  /** The theme's colours, when lit cells are cut out of the fill: see data-reveal in bar.css. */
  #palette: Palette | undefined;
  #size = { width: 0, height: 0 };
  #count = 0;
  #now = { share: 0, words: ["unlit"] };
  #peak = 0;
  #kinds = new Map<string, { pattern: SVGElement; place: Element }>();

  constructor(bar: HTMLElement, isUpright: boolean, blocks?: number) {
    [this.#bar, this.#isUpright, this.#blocks] = [bar, isUpright, blocks];
    this.#sizes = new ResizeObserver(([{ contentRect }]) => {
      this.#size = contentRect;
      this.#lay();
    });
  }

  /** Draws with this, or with nothing: then the bar is only filled. */
  wear(drawing: Drawing | undefined, palette: Palette | undefined) {
    if (drawing === this.#drawing && palette === this.#palette) return;
    [this.#drawing, this.#palette] = [drawing, palette];
    this.#count = 0;
    this.#bar.toggleAttribute("data-cells", drawing !== undefined);
    if (!drawing) {
      this.#sizes.disconnect();
      underOf(this.#bar)?.drawing.replaceChildren();
    } else if (this.#size.width > 0) this.#lay();
    if (drawing) this.#sizes.observe(this.#bar);
  }

  /** `words` are what the value means, or missing. */
  show(share: number, words: string[]) {
    this.#now = { share, words };
    this.#peak = Math.max(share, this.#peak - FALLS);
    if (this.#count > 0) this.#put();
  }

  close() {
    this.#sizes.disconnect();
  }

  /** As many cells as go into its length, in the shape they were drawn. */
  #lay() {
    const drawing = this.#drawing;
    const { width, height } = this.#size;
    const [long, high] = this.#isUpright ? [height, width] : [width, height];
    if (!drawing?.cell || long === 0 || high === 0) return;
    const count = this.#blocks ?? Math.max(FEWEST, Math.floor(long / ((high * drawing.width) / drawing.height)));
    if (count === this.#count) return;
    this.#count = count;
    this.#draw(drawing, drawing.cell);
    if (this.#palette) {
      this.#bar.style.setProperty("--cell", cellPicture(drawing, this.#palette, ["lit", "normal"], this.#isUpright));
      this.#bar.style.setProperty("--count", String(count));
    }
    this.#put();
  }

  #draw({ svg, width, height }: Drawing, cell: Element) {
    const [long, isUp] = [this.#count * width, this.#isUpright];
    const all = made("svg", {
      viewBox: isUp ? `0 0 ${height} ${long}` : `0 0 ${long} ${height}`,
      preserveAspectRatio: "none",
      "aria-hidden": "true",
    });
    const places = made("g", isUp ? { transform: `translate(0 ${long}) rotate(-90)` } : {});
    const defs = made("defs", {});
    const [x = 0, y = 0] = (svg.getAttribute("viewBox") ?? "").split(/[\s,]+/).map(Number);
    this.#kinds.clear();
    // The ids of a drawing get another beginning: see ownIds.
    const ids = `cells${++last}-`;
    for (const kind of KINDS) {
      const pattern = made("pattern", { patternUnits: "userSpaceOnUse", width, height });
      const inside = made("g", { transform: `translate(${-x} ${-y})` });
      inside.append(document.importNode(cell, true));
      pattern.append(inside);
      const place = made("rect", { y: 0, height, width: 0 });
      defs.append(pattern);
      places.append(place);
      this.#kinds.set(kind, { pattern, place });
    }
    // What the cell itself refers to.
    for (const node of svg.querySelectorAll("defs > *")) defs.append(document.importNode(node, true));
    all.append(defs, places);
    ownIds(all);
    for (const [kind, { pattern, place }] of this.#kinds) {
      pattern.setAttribute("id", ids + kind);
      place.setAttribute("fill", `url(#${ids}${kind})`);
    }
    underOf(this.#bar)?.drawing.replaceChildren(all);
  }

  #put() {
    const [count, { share, words }] = [this.#count, this.#now];
    const isKnown = !words.includes("missing");
    const filled = isKnown ? share * count : 0;
    // Few blocks say too little when each is lit or not: the last one is cut where the value ends.
    if (this.#blocks) {
      this.#kind("full", 0, filled, ["lit", ...(words.length > 0 ? words : ["normal"])], 1);
      this.#kind("rest", filled, count, isKnown ? ["unlit"] : ["missing", "unlit"], 0);
      return;
    }
    const full = Math.floor(filled + 0.001);
    const part = filled - full > 0.001 ? filled - full : 0;
    const from = full + (part > 0 ? 1 : 0);
    if (this.#palette) this.#bar.style.setProperty("--lit", String((full + (part >= 0.5 ? 1 : 0)) / count));
    const top = Math.ceil(this.#peak * count - 0.001) - 1;
    const hasPeak = isKnown && top >= from;
    const meant = words.length > 0 ? words : ["normal"];
    this.#kind("full", 0, full, ["lit", ...meant], 1);
    this.#kind("part", full, from, part >= 0.5 ? ["lit", ...meant] : ["part", "unlit"], part);
    this.#kind("rest", from, hasPeak ? top : count, isKnown ? ["unlit"] : ["missing", "unlit"], 0);
    this.#kind("peak", top, hasPeak ? top + 1 : top, ["unlit", "peak"], 0);
    this.#kind("after", top + 1, hasPeak ? count : top + 1, ["unlit"], 0);
  }

  #kind(kind: (typeof KINDS)[number], from: number, to: number, now: string[], share: number) {
    const found = this.#kinds.get(kind);
    const width = this.#drawing?.width ?? 0;
    if (!found) return;
    mark(found.place, "x", String(Math.max(from, 0) * width));
    mark(found.place, "width", String(Math.max(to - from, 0) * width));
    mark(found.pattern, "data-now", now.join(" "));
    found.pattern.style.setProperty("--share", share.toFixed(3));
  }
}
