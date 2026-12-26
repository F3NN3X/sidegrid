// The meters that aren't bars, each a few paths on one canvas: two dials with a needle, two rings, cells both ways from the middle, and the
// last seconds. Nothing is laid out for a frame, and nothing is drawn while nobody can see it.
import { STEP as PASSES, Past } from "../spectrum/past";
import { type Stops, stepsOf, toneOf } from "../spectrum/tones";
import type { Face } from "./look";

type Two<T> = [left: T, right: T];

/** What it shows now. */
export interface Now {
  /** From 0 to 1, along its scale. */
  levels: Two<number>;
  /** Where each was loudest, when it has a line there. */
  marks?: Two<number>;
  /** What is written of each side. */
  said?: Two<string>;
  /** Whether its light is on. Undefined: it has none. */
  clips?: Two<boolean>;
}

/** What it is, until something of it is another. */
export interface How {
  face: Face;
  stops: Stops;
  cells?: number;
  hasSides: boolean;
  isUpright: boolean;
  /** Its numbers, and where each is. */
  numbers: { text: string; at: number }[];
  isCalm: boolean;
}

interface Colors {
  steps: string[];
  off: string;
  text: string;
  label: string;
  danger: string;
  font: string;
}
const [FULL, QUARTER] = [Math.PI * 2, Math.PI / 2];
/** A needle goes this far to each side, and swings over a little: how hard it is pulled, and how soon it rests. */
const [SWING, PULL, REST] = [(48 / 180) * Math.PI, 140, 13];
/** Of a dial, in its own measure: 84 wide and 66 high, with the needle turning about this place. */
const DIAL = { width: 84, height: 66, x: 42, y: 56 };
/** So many px across are one cell, or one moment that has gone by. */
const [CELL, MOMENT] = [7, 4];
/** Letters are never smaller, in px. */
const LEAST = 11;
const NAMES: Two<string> = ["L", "R"];

const held = (level: number) => Math.min(Math.max(level, 0), 1);

export class Drawn {
  readonly #canvas: HTMLCanvasElement;
  #how?: How;
  #colors?: Colors;
  #size: [number, number] = [0, 0];
  #scale = 1;
  readonly #needles: Two<{ at: number; speed: number }> = [
    { at: 0, speed: 0 },
    { at: 0, speed: 0 },
  ];
  readonly #pasts: Two<Past> = [new Past(), new Past()];
  readonly #shown: number[] = [];
  /** The colours of the last seconds, and what they were made for. */
  #tones?: { fill: CanvasGradient; colors: Colors; high: number };
  #last = 0;
  /** The display is dark, or something covers the card: nothing runs by itself then. */
  isAway = false;

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
  }

  size(width: number, height: number) {
    this.#scale = window.devicePixelRatio || 1;
    this.#size = [width, height];
    this.#canvas.width = Math.round(width * this.#scale);
    this.#canvas.height = Math.round(height * this.#scale);
  }

  /** Another drawing, or other colours. */
  wear(how: How) {
    [this.#how, this.#colors] = [how, undefined];
  }

  /** Its colours as the sheet has them now: asked for once, until something of it is another. */
  #dress(stops: Stops): Colors {
    const { style } = this.#canvas;
    const seen = (css: string) => {
      style.setProperty("color", css);
      return getComputedStyle(this.#canvas).color;
    };
    const steps = stepsOf(stops.map(([color, at]) => [seen(color), Math.min(at, 1)]));
    const [off, text, label, danger] = ["--own-track", "--own-text", "--own-label", "--shape-danger"].map((name) =>
      seen(`var(${name})`),
    );
    style.removeProperty("color");
    this.#colors = { steps, off, text, label, danger, font: getComputedStyle(this.#canvas).fontFamily };
    return this.#colors;
  }

  /** Gives in how many ms there is something to draw again: 0 is the next frame, and undefined never. */
  draw(now: number, shows: Now): number | undefined {
    const [context, how, [width, height]] = [this.#canvas.getContext("2d"), this.#how, this.#size];
    if (!context || !how || width < 1 || height < 1 || document.hidden) return undefined;
    const colors = this.#colors ?? this.#dress(how.stops);
    context.setTransform(this.#scale, 0, 0, this.#scale, 0, 0);
    context.clearRect(0, 0, width, height);
    context.globalAlpha = 1;
    const seconds = Math.min((now - this.#last) / 1000, 0.05);
    this.#last = now;
    if (how.face === "needle") return this.#dials(context, how, colors, shows, seconds);
    if (how.face === "ring") return this.#rings(context, how, colors, shows);
    const foot = this.#foot(context, how, colors, shows);
    if (how.face === "mirror") return this.#cells(context, how, colors, shows, foot);
    return this.#passes(context, colors, shows, foot, now);
  }

  #light(context: CanvasRenderingContext2D, { danger, off }: Colors, isOn: boolean, x: number, y: number, r: number) {
    context.beginPath();
    context.arc(x, y, r, 0, FULL);
    context.fillStyle = isOn ? danger : off;
    context.fill();
  }

  #dials(
    context: CanvasRenderingContext2D,
    how: How,
    colors: Colors,
    { levels, marks, said, clips }: Now,
    seconds: number,
  ) {
    const [width, height] = this.#size;
    const of = (across: number, down: number) =>
      Math.min(width / across / DIAL.width, height / down / DIAL.height) * 0.98;
    const isAcross = of(2, 1) >= of(1, 2);
    const size = Math.max(of(2, 1), of(1, 2));
    const place = isAcross ? [width / 2, height] : [width, height / 2];
    let next: number | undefined;
    levels.forEach((level, i) => {
      const [left, top] = isAcross ? [i * place[0], 0] : [0, i * place[1]];
      const [x0, y0] = [left + (place[0] - DIAL.width * size) / 2, top + (place[1] - DIAL.height * size) / 2];
      const [x, y] = [x0 + DIAL.x * size, y0 + DIAL.y * size];
      const turn = (at: number) => -QUARTER - SWING + at * SWING * 2;
      const line = (at: number, from: number, to: number) => {
        const [cos, sin] = [Math.cos(turn(at)), Math.sin(turn(at))];
        context.moveTo(x + cos * from * size, y + sin * from * size);
        context.lineTo(x + cos * to * size, y + sin * to * size);
      };
      context.lineCap = "butt";
      this.#arc(context, colors.steps, x, y, 47 * size, turn(0), turn(1), Math.max(2.4 * size, 1.5));
      context.strokeStyle = colors.label;
      context.lineWidth = Math.max(0.8 * size, 1);
      context.beginPath();
      for (let tick = 0; tick <= 12; tick++) line(tick / 12, tick % 2 ? 42 : 39, 44.5);
      context.stroke();
      const letters = Math.max(7 * size, LEAST);
      context.textBaseline = "alphabetic";
      if (how.numbers.length > 0 && size >= 1.2) {
        context.font = `${Math.max(6 * size, LEAST)}px ${colors.font}`;
        context.fillStyle = colors.label;
        [context.textAlign, context.textBaseline] = ["center", "middle"];
        for (const { text, at } of how.numbers)
          context.fillText(text, x + Math.cos(turn(at)) * 32 * size, y + Math.sin(turn(at)) * 32 * size);
        context.textBaseline = "alphabetic";
      }
      context.font = `600 ${letters}px ${colors.font}`;
      context.fillStyle = colors.label;
      context.textAlign = "left";
      if (how.hasSides) context.fillText(NAMES[i], x0 + 2 * size, y0 + 62 * size);
      context.textAlign = "right";
      context.fillStyle = colors.text;
      if (said) context.fillText(said[i], x0 + 82 * size, y0 + 62 * size);
      if (marks && marks[i] > 0) {
        context.beginPath();
        line(held(marks[i]), 44.5, 50);
        context.strokeStyle = colors.text;
        context.lineWidth = Math.max(1.4 * size, 1.5);
        context.stroke();
      }
      const needle = this.#needles[i];
      if (how.isCalm) [needle.at, needle.speed] = [level, 0];
      else {
        needle.speed += ((level - needle.at) * PULL - needle.speed * REST) * seconds;
        needle.at += needle.speed * seconds;
        if (Math.abs(needle.speed) < 0.01 && Math.abs(level - needle.at) < 0.002)
          [needle.at, needle.speed] = [level, 0];
        else if (!this.isAway) next = 0;
      }
      context.beginPath();
      line(Math.min(Math.max(needle.at, -0.04), 1.04), 0, 44);
      context.strokeStyle = colors.text;
      context.lineWidth = Math.max(1.3 * size, 1.5);
      context.lineCap = "round";
      context.stroke();
      context.beginPath();
      context.arc(x, y, 3.4 * size, 0, FULL);
      context.fillStyle = colors.text;
      context.fill();
      if (clips) this.#light(context, colors, clips[i], x0 + 80 * size, y0 + 7 * size, Math.max(2.6 * size, 2));
    });
    return next;
  }

  /** A line round a middle in the colours of the scale: each piece has its own. */
  #arc(
    context: CanvasRenderingContext2D,
    steps: string[],
    x: number,
    y: number,
    radius: number,
    from: number,
    to: number,
    thick: number,
    upTo = 1,
  ) {
    const pieces = steps.length - 1;
    context.lineWidth = thick;
    for (let i = 0; i < pieces; ) {
      const color = steps[i];
      const start = i;
      // Those alike are one, so that nothing shows between them.
      while (i < pieces && steps[i] === color) i++;
      if (start / pieces >= upTo) return;
      // A hair over the next one, or the card would shine through between them.
      const [a, b] = [start / pieces, Math.min(i / pieces + 0.003, upTo)];
      context.beginPath();
      context.arc(x, y, radius, from + (to - from) * a, from + (to - from) * b);
      context.strokeStyle = color;
      context.stroke();
    }
  }

  #rings(context: CanvasRenderingContext2D, how: How, colors: Colors, { levels, marks, said, clips }: Now) {
    const [width, height] = this.#size;
    const side = Math.min(width, height);
    const [x, y, thick] = [width / 2, height / 2, side * 0.085];
    levels.forEach((level, i) => {
      const radius = side * (i === 0 ? 0.45 : 0.345);
      context.lineCap = "butt";
      context.beginPath();
      context.arc(x, y, radius, 0, FULL);
      context.strokeStyle = colors.off;
      context.lineWidth = thick;
      context.stroke();
      if (level > 0)
        this.#arc(context, colors.steps, x, y, radius, -QUARTER, FULL - QUARTER, thick, Math.min(level, 0.9999));
      if (marks && marks[i] > 0) {
        const at = held(marks[i]) * FULL - QUARTER;
        context.beginPath();
        context.arc(x, y, radius, at - 1.2 / radius, at + 1.2 / radius);
        context.strokeStyle = colors.text;
        context.stroke();
      }
    });
    const inside = side * 0.29;
    const each = Math.max(Math.min(inside * 0.42, 40), LEAST);
    [context.textAlign, context.textBaseline] = ["center", "middle"];
    const lines = NAMES.map((name, i) => [how.hasSides ? name : "", said?.[i] ?? ""].filter(Boolean).join(" "));
    if (lines[0] && inside > LEAST * 1.6) {
      const isOne = !said;
      context.font = `600 ${each}px ${colors.font}`;
      context.fillStyle = colors.text;
      if (isOne) context.fillText(lines.join(" "), x, y);
      else
        lines.forEach((line, i) => {
          context.fillText(line, x, y + (i - 0.5) * each * 1.15, inside * 1.8);
        });
    }
    if (clips) {
      const r = Math.max(side * 0.025, 2.5);
      this.#light(context, colors, clips[0] || clips[1], x + side / 2 - r, y - side / 2 + r, r);
    }
    return undefined;
  }

  /** The letters, the numbers and the lights below what goes both ways. Gives how high all of it is. */
  #foot(context: CanvasRenderingContext2D, how: How, colors: Colors, { said, clips }: Now): number {
    const [width, height] = this.#size;
    if (!how.hasSides && !said && !clips) return 0;
    const letters = Math.min(Math.max(height * 0.12, LEAST), 18);
    if (height < letters * 2.4) return 0;
    const y = height - letters * 0.15;
    context.textBaseline = "alphabetic";
    context.font = `600 ${letters}px ${colors.font}`;
    const r = letters * 0.28;
    for (const i of [0, 1] as const) {
      let x = i === 0 ? 0 : width;
      const way = i === 0 ? 1 : -1;
      context.textAlign = i === 0 ? "left" : "right";
      if (how.hasSides) {
        context.fillStyle = colors.label;
        context.fillText(NAMES[i], x, y);
        x += way * letters;
      }
      if (clips) {
        this.#light(context, colors, clips[i], x + way * r, y - letters * 0.36, r);
        x += way * letters;
      }
      context.fillStyle = colors.text;
      if (said) context.fillText(said[i], x, y);
    }
    return letters * 1.35;
  }

  /** Has what comes next go along the longer way, whichever way it lies: from the left, or from the foot. */
  #turned(context: CanvasRenderingContext2D, isUpright: boolean, foot: number): [long: number, high: number] {
    const [width, height] = this.#size;
    if (!isUpright) return [width, height - foot];
    context.transform(0, -1, 1, 0, 0, height - foot);
    return [height - foot, width];
  }

  #cells(context: CanvasRenderingContext2D, how: How, colors: Colors, { levels, marks }: Now, foot: number) {
    const [long, high] = this.#turned(context, how.isUpright, foot);
    const rows = high >= 36 ? 3 : high >= 20 ? 2 : 1;
    const between = Math.min(high * 0.08, 6);
    const thick = (high - between * (rows - 1)) / rows;
    const half = long / 2 - 2;
    const count = how.cells ?? Math.min(Math.max(Math.floor(half / CELL), 6), 32);
    const pitch = half / count;
    const cell = Math.max(pitch - Math.min(pitch * 0.3, 3), 1);
    for (let row = 0; row < rows; row++) {
      // The rows below the first reach less far, so that it looks like what is thrown out from the middle.
      levels.forEach((level, side) => {
        const lit = Math.round(held(level * (1 - row * 0.18)) * count);
        const top = marks && row === 0 ? Math.ceil(held(marks[side]) * count) - 1 : -1;
        for (let i = 0; i < count; i++) {
          const x = side === 0 ? half - (i + 1) * pitch + (pitch - cell) : half + 4 + i * pitch;
          const isLit = i < lit || (i === top && i >= lit);
          context.fillStyle = isLit ? toneOf(colors.steps, i / Math.max(count - 1, 1)) : colors.off;
          context.fillRect(x, row * (thick + between), cell, thick);
        }
      });
    }
    context.fillStyle = colors.label;
    context.fillRect(half + 1.5, 0, 1, high);
    return undefined;
  }

  /** The colours of the scale lie still, from the middle out: made again only for another height or other colours. */
  #across(context: CanvasRenderingContext2D, colors: Colors, high: number): CanvasGradient {
    if (this.#tones?.colors === colors && this.#tones.high === high) return this.#tones.fill;
    const fill = context.createLinearGradient(0, 0, 0, high);
    const last = colors.steps.length - 1;
    colors.steps.forEach((color, i) => {
      fill.addColorStop(0.5 - (i / last) * 0.5, color);
      fill.addColorStop(0.5 + (i / last) * 0.5, color);
    });
    this.#tones = { fill, colors, high };
    return fill;
  }

  #passes(
    context: CanvasRenderingContext2D,
    colors: Colors,
    { levels }: Now,
    foot: number,
    now: number,
  ): number | undefined {
    // Time runs to the left, also where the others stand.
    const [long, high] = [this.#size[0], this.#size[1] - foot];
    const count = Math.min(Math.max(Math.floor(long / MOMENT), 8), 200);
    const middle = high / 2;
    const tones = this.#across(context, colors, high);
    let runs = false;
    levels.forEach((level, side) => {
      const past = this.#pasts[side];
      runs = past.on(now, [level], count) || runs;
      past.into(this.#shown, count, 0);
      const way = side === 0 ? -1 : 1;
      context.beginPath();
      context.moveTo(0, middle);
      for (let i = 0; i < count; i++)
        context.lineTo((i / (count - 1)) * long, middle + way * (0.5 + this.#shown[i] * (middle - 1)));
      context.lineTo(long, middle);
      context.closePath();
      context.fillStyle = tones;
      context.globalAlpha = side === 0 ? 1 : 0.7;
      context.fill();
    });
    context.globalAlpha = 1;
    return runs && !this.isAway ? PASSES : undefined;
  }
}
