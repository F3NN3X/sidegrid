// Sound by pitch on one canvas. A frame is a few paths on it: nothing is laid out, no node is made, and nothing is drawn while
// nobody can see it or while it would look the same.
import type { ElementStyles } from "../../../formats/types";
import { within } from "../../theme/paint";

type Style = NonNullable<ElementStyles["spectrum"]>;

/** The fewest bars, and how much of the height a held peak falls in a second. */
const [FEWEST, FALL] = [6, 0.5];
/** The height of a segment with the room over it, and of what is lit of it, in px. */
const [STEP, LIT] = [5, 3];

/** The loudest of the bands in each of `count` places, from 0 to 1. */
function levelsOf(bands: number[], count: number): number[] {
  return Array.from({ length: count }, (_, i) => {
    const from = Math.floor((i * bands.length) / count);
    const to = Math.max(Math.ceil(((i + 1) * bands.length) / count), from + 1);
    return Math.min(Math.max(Math.max(0, ...bands.slice(from, to)) / 100, 0), 1);
  });
}

export class Bars {
  readonly #canvas: HTMLCanvasElement;
  #style: Style = {};
  #bands: number[] = [];
  #peaks: number[] = [];
  #size: [number, number] = [0, 0];
  /** The colours of what is lit and what isn't, read from the sheet once for a theme. */
  #colors: [string, string] | undefined;
  #at = 0;

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
  }

  size(width: number, height: number) {
    const scale = window.devicePixelRatio || 1;
    this.#size = [width, height];
    this.#canvas.width = Math.round(width * scale);
    this.#canvas.height = Math.round(height * scale);
    this.#canvas.getContext("2d")?.setTransform(scale, 0, 0, scale, 0, 0);
    this.#colors = undefined;
    this.draw();
  }

  wear(style: Style) {
    this.#style = style;
    this.#colors = undefined;
    this.draw();
  }

  show(value: unknown) {
    const bands = Array.isArray(value) ? value.map((one) => (typeof one === "number" ? one : 0)) : [];
    if (bands.length === this.#bands.length && bands.every((one, i) => one === this.#bands[i])) return;
    this.#bands = bands;
    this.draw();
  }

  draw() {
    const [width, height] = this.#size;
    const context = this.#canvas.getContext("2d");
    if (!context || width < 1 || height < 1 || document.hidden) return;
    if (!this.#colors) {
      const { color, caretColor } = getComputedStyle(this.#canvas);
      this.#colors = [color, caretColor];
    }
    const [lit, off] = this.#colors;
    const { style = "bars" } = this.#style;
    const gap = within(this.#style.gap ?? 3, 0, 30) ?? 3;
    const wide = within(this.#style.width ?? 14, 1, 60) ?? 14;
    const count = Math.min(Math.max(Math.floor(width / (wide + gap)), FEWEST), Math.max(this.#bands.length, 32));
    const pitch = width / count;
    const bar = Math.max(pitch - gap, 1);
    const levels = levelsOf(this.#bands, count);
    const peaks = this.#held(levels);

    context.clearRect(0, 0, width, height);
    if (style === "line") return this.#line(context, levels, peaks, lit);
    const [on, rest] = [new Path2D(), new Path2D()];
    const isStepped = style === "segments" || style === "dots";
    const step = style === "dots" ? Math.min(bar + gap, height) : STEP;
    const steps = Math.max(Math.floor(height / step), 1);
    const put = (path: Path2D, x: number, y: number, high: number) => {
      if (style !== "dots") return path.rect(x, y, bar, high);
      const radius = Math.min(bar, step) / 2;
      path.moveTo(x + bar / 2 + radius, y + high / 2);
      path.arc(x + bar / 2, y + high / 2, radius, 0, Math.PI * 2);
    };
    levels.forEach((level, i) => {
      const x = i * pitch + gap / 2;
      if (isStepped) {
        const [full, peak] = [Math.round(level * steps), Math.round((peaks?.[i] ?? 0) * steps) - 1];
        const high = style === "dots" ? step : LIT;
        for (let k = 0; k < steps; k++) put(k < full || k === peak ? on : rest, x, height - k * step - high, high);
        return;
      }
      const high = Math.max(level * height, 1);
      const y = style === "mirror" ? (height - high) / 2 : height - high;
      if (this.#style.off !== undefined) rest.rect(x, 0, bar, height);
      on.rect(x, y, bar, high);
      const top = peaks?.[i] ?? 0;
      if (top > level && style === "mirror") {
        on.rect(x, (height - top * height) / 2, bar, 2);
        on.rect(x, (height + top * height) / 2 - 2, bar, 2);
      } else if (top > level) on.rect(x, height - top * height, bar, 2);
    });
    context.fillStyle = off;
    context.fill(rest);
    context.fillStyle = lit;
    context.fill(on);
  }

  /** Where the highest of each place was lately, for a theme that shows it. Silence holds nothing up. */
  #held(levels: number[]): number[] | undefined {
    if (!this.#style.peak) return undefined;
    const now = performance.now();
    const fallen = (Math.min(now - this.#at, 1000) / 1000) * FALL;
    this.#at = now;
    const isSilent = levels.every((level) => level === 0);
    this.#peaks = levels.map((level, i) => (isSilent ? 0 : Math.max(level, (this.#peaks[i] ?? 0) - fallen)));
    return this.#peaks;
  }

  #line(context: CanvasRenderingContext2D, levels: number[], peaks: number[] | undefined, color: string) {
    const [width, height] = this.#size;
    const x = (i: number) => (i / Math.max(levels.length - 1, 1)) * width;
    const y = (level: number) => height - 1 - level * (height - 2);
    const line = new Path2D();
    levels.forEach((level, i) => {
      if (i === 0) line.moveTo(x(i), y(level));
      else line.lineTo(x(i), y(level));
    });
    context.strokeStyle = color;
    context.lineWidth = Math.min(within(this.#style.width ?? 2, 1, 60) ?? 2, 4);
    context.lineJoin = "round";
    context.stroke(line);
    const area = new Path2D(line);
    area.lineTo(width, height);
    area.lineTo(0, height);
    context.fillStyle = color;
    context.globalAlpha = 0.16;
    context.fill(area);
    context.globalAlpha = 1;
    for (const [i, top] of (peaks ?? []).entries()) if (top > levels[i]) context.fillRect(x(i) - 3, y(top) - 1, 6, 2);
  }
}
