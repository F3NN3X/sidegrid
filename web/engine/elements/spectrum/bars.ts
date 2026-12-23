// Sound by pitch on one canvas. A frame is a few paths on it: nothing is laid out, no node is made, and nothing is drawn while
// nobody can see it or while it would look the same.
import type { ElementStyles } from "../../../formats/types";
import type { Palette } from "../../theme/colors";
import { endsOf, isGradient, stopsOf } from "../../theme/gradient";
import { within } from "../../theme/paint";
import { Drawing, Follower, soonest } from "../sound/follow";
import { type Lately, PLAIN, placed, type Shape, shaped } from "./shape";

type Style = NonNullable<ElementStyles["spectrum"]>;

/** The fewest bars there are when nobody says how many. */
const FEWEST = 6;
/** The height of a segment with the room over it, and of what is lit of it, in px. */
const [STEP, LIT] = [5, 3];
/** A mark of the theme's falls at once, in seconds: this is as good as none and still one. */
const SOON = 0.001;
/** How often a boost goes on while the sound stays the same, in ms: as often as readings come. */
const AGAIN = 50;
/** Of the place of a bar at most this much is left free, when there are more bars than there is room for. */
const MOST_GAP = 0.35;

/** How a widget has the sound shown. */
export interface How {
  shape: Shape;
  /** Seconds. Without a hold the theme says whether there are marks. */
  rise: number;
  fall: number;
  hold?: number;
  /** With less movement a mark goes at once when its time is over. */
  drops?: boolean;
  /** How many bars. Undefined: as many as there is room for. */
  count?: number;
}
export const AS_IT_COMES: How = { shape: PLAIN, rise: 0, fall: 0 };

export class Bars {
  readonly #canvas: HTMLCanvasElement;
  #style: Style = {};
  #palette: Palette = {};
  #bands: number[] = [];
  #how = AS_IT_COMES;
  /** How high each band is to be, and each bar on its way there. */
  #levels: number[] = [];
  #bars: Follower[] = [];
  readonly #lately: Lately = { highest: 0 };
  readonly #drawing = new Drawing((now) => this.#draw(now));
  #size: [number, number] = [0, 0];
  /** The colours of what is lit and what isn't, read from the sheet once for a theme. */
  #colors: [string | CanvasGradient, string] | undefined;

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

  wear(style: Style, palette: Palette = {}) {
    [this.#style, this.#palette] = [style, palette];
    this.#colors = undefined;
    this.draw();
  }

  /** Another scale or another way to move. */
  go(how: How) {
    if (JSON.stringify(how) === JSON.stringify(this.#how)) return;
    this.#how = how;
    this.#shape();
    this.draw();
  }

  show(value: unknown) {
    const bands = Array.isArray(value) ? value.map((one) => (typeof one === "number" ? one : 0)) : [];
    if (bands.length === this.#bands.length && bands.every((one, i) => one === this.#bands[i])) return;
    this.#bands = bands;
    this.#shape();
    this.#tell(performance.now());
    this.#drawing.wake();
  }

  #shape() {
    this.#levels = shaped(this.#bands, this.#how.shape, this.#lately, performance.now());
  }

  #tell(now: number) {
    placed(this.#levels, this.#bars.length).forEach((level, i) => {
      this.#bars[i].tell(level, now);
    });
  }

  /** Draws it now, whatever of it is another. */
  draw() {
    this.#drawing.now();
  }

  close() {
    this.#drawing.close();
  }

  /** As many as there are bars. New ones are at once where they belong. */
  #have(count: number, now: number) {
    if (this.#bars.length !== count) this.#bars = Array.from({ length: count }, () => new Follower());
    this.#tell(now);
  }

  /** The gradient of the theme over all of it, or undefined for one that has a colour. */
  #gradient(context: CanvasRenderingContext2D): CanvasGradient | undefined {
    const { color } = this.#style;
    const stops = isGradient(color) ? stopsOf(color, "shape", this.#palette) : undefined;
    if (!isGradient(color) || !stops) return undefined;
    const made = context.createLinearGradient(...endsOf(color, ...this.#size));
    const { style } = this.#canvas;
    // A canvas knows no colour by its name, so each is asked for.
    for (const [name, at] of stops) {
      style.setProperty("color", name);
      made.addColorStop(at, getComputedStyle(this.#canvas).color);
    }
    style.removeProperty("color");
    return made;
  }

  #draw(now: number): number | undefined {
    const [width, height] = this.#size;
    const context = this.#canvas.getContext("2d");
    if (!context || width < 1 || height < 1 || document.hidden) return undefined;
    if (!this.#colors) {
      const { color, caretColor } = getComputedStyle(this.#canvas);
      this.#colors = [this.#gradient(context) ?? color, caretColor];
    }
    const [lit, off] = this.#colors;
    const { style = "bars" } = this.#style;
    const wanted = within(this.#style.gap ?? 3, 0, 30) ?? 3;
    const wide = within(this.#style.width ?? 14, 1, 60) ?? 14;
    const fitting = Math.min(Math.max(Math.floor(width / (wide + wanted)), FEWEST), Math.max(this.#bands.length, 32));
    const count = this.#how.count ?? fitting;
    const pitch = width / count;
    const gap = this.#how.count === undefined ? wanted : Math.min(wanted, pitch * MOST_GAP);
    const bar = Math.max(pitch - gap, 1);
    const isBoosting = this.#how.shape.isBoosted && this.#levels.some((level) => level > 0);
    if (isBoosting && !this.#lately.rests) this.#shape();
    this.#have(count, now);
    const { hold, rise, fall, drops } = this.#how;
    // A theme's marks fall as the readings come, and ask for no frame of their own.
    const isMarked = hold === undefined ? this.#style.peak === true : hold > 0;
    const isStill = hold === undefined && rise === 0 && fall === 0;
    const moves = { rise, fall, hold: isMarked ? (hold ?? SOON) : 0, drops: hold !== undefined && drops };
    const next = soonest(this.#bars.map((one) => one.step(now, moves)));
    const levels = this.#bars.map(({ level }) => level);
    // Silence holds nothing up where no frame would come to let it fall.
    if (isStill && levels.every((level) => level === 0)) for (const one of this.#bars) one.mark = 0;
    const peaks = isMarked ? this.#bars.map(({ mark }) => mark) : undefined;
    const after = soonest([isStill ? undefined : next, isBoosting && !this.#lately.rests ? AGAIN : undefined]);

    context.clearRect(0, 0, width, height);
    if (style === "line") {
      this.#line(context, levels, peaks, lit);
      return after;
    }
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
    return after;
  }

  #line(
    context: CanvasRenderingContext2D,
    levels: number[],
    peaks: number[] | undefined,
    color: string | CanvasGradient,
  ) {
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
