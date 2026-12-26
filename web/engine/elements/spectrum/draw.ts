// Each way to draw sound by pitch. They draw into the path of the canvas and make nothing that stays. The pitches go from left to right and
// the foot is below, whichever way it is turned.
import type { SoundEnds, SoundStyle } from "../../../formats/types";
import { type Tones, toneOf } from "./tones";

export interface Drawn {
  width: number;
  height: number;
  /** How high each is, from 0 to 1. */
  levels: number[];
  /** Where each was highest, when there are marks. */
  marks?: number[];
  /** From one bar to the next, and how much of that is the bar, in px. */
  pitch: number;
  bar: number;
  ends?: SoundEnds;
  /** A line goes in a curve. */
  isSmooth: boolean;
  /** How thick a line is, in px. */
  thick: number;
  /** What isn't lit is seen too. */
  hasOff: boolean;
  tones: Tones;
}
type Draw = (context: CanvasRenderingContext2D, drawn: Drawn) => void;

/** The height of a segment with the room over it, and of what is lit of it, in px. */
const [STEP, LIT] = [5, 3];
/** How high a mark is, in px. */
const MARK = 2;
const FULL = Math.PI * 2;

/** The four corners of a bar, from the top left on: one for all of them. */
const corners = [0, 0, 0, 0];

/** Puts a bar into the path. `isBoth`: it grows both ways, so both its ends are free. */
function put(context: CanvasRenderingContext2D, x: number, y: number, high: number, drawn: Drawn, isBoth = false) {
  const { bar, ends } = drawn;
  if (ends === undefined || ends === "square") return context.rect(x, y, bar, high);
  const isPill = isBoth || ends === "pill";
  const radius = Math.min(bar / 2, isPill ? high / 2 : high);
  [corners[0], corners[1]] = [radius, radius];
  corners[2] = corners[3] = isPill ? radius : 0;
  context.roundRect(x, y, bar, high, corners);
}

/** Fills what `add` puts into the path for each bar: all at once, or each in the colour of how loud it is. */
function fillEach(
  context: CanvasRenderingContext2D,
  lit: Tones["lit"],
  steps: string[] | undefined,
  levels: number[],
  add: (level: number, i: number) => void,
) {
  if (!steps) {
    context.beginPath();
    levels.forEach(add);
    context.fillStyle = lit;
    context.fill();
    return;
  }
  for (let i = 0; i < levels.length; i++) {
    context.beginPath();
    add(levels[i], i);
    context.fillStyle = toneOf(steps, levels[i]);
    context.fill();
  }
}

const barsOf =
  (isBoth: boolean): Draw =>
  (context, drawn) => {
    const { height, levels, marks, pitch, bar, hasOff, tones } = drawn;
    const at = (i: number) => i * pitch + (pitch - bar) / 2;
    if (hasOff) {
      context.beginPath();
      for (let i = 0; i < levels.length; i++) put(context, at(i), 0, height, drawn, isBoth);
      context.fillStyle = tones.off;
      context.fill();
    }
    const mark = (top: number, i: number) => {
      if (top <= levels[i]) return;
      if (!isBoth) return context.rect(at(i), height - top * height, bar, MARK);
      context.rect(at(i), (height - top * height) / 2, bar, MARK);
      context.rect(at(i), (height + top * height) / 2 - MARK, bar, MARK);
    };
    const isOne = !tones.mark && !tones.steps;
    fillEach(context, tones.lit, tones.steps, levels, (level, i) => {
      const high = Math.max(level * height, 1);
      put(context, at(i), isBoth ? (height - high) / 2 : height - high, high, drawn, isBoth);
      if (marks && isOne) mark(marks[i], i);
    });
    if (marks && !isOne) fillEach(context, tones.mark ?? tones.lit, tones.mark ? undefined : tones.steps, marks, mark);
  };

const steppedOf =
  (isDots: boolean): Draw =>
  (context, { height, levels, marks, pitch, bar, tones }) => {
    const step = isDots ? Math.min(pitch, height) : STEP;
    const high = isDots ? step : LIT;
    const steps = Math.max(Math.floor(height / step), 1);
    const radius = Math.min(bar, step) / 2;
    // What isn't lit, what is, and the marks when they have a colour of their own.
    for (const part of tones.mark && marks ? [0, 1, 2] : [0, 1]) {
      context.beginPath();
      for (let i = 0; i < levels.length; i++) {
        const [full, peak] = [Math.round(levels[i] * steps), Math.round((marks?.[i] ?? 0) * steps) - 1];
        for (let k = 0; k < steps; k++) {
          const isMark = k === peak && k >= full;
          const is = k < full || (isMark && !tones.mark) ? 1 : isMark ? 2 : 0;
          if (is !== part) continue;
          const [x, y] = [i * pitch + pitch / 2, height - k * step - high];
          if (isDots) {
            context.moveTo(x + radius, y + high / 2);
            context.arc(x, y + high / 2, radius, 0, FULL);
          } else context.rect(x - bar / 2, y, bar, high);
        }
      }
      context.fillStyle = part === 0 ? tones.off : part === 1 ? tones.lit : (tones.mark as string);
      context.fill();
    }
  };

/** Goes from level to level, `y` being where one is: straight, or as a smooth curve through all of them. */
function trace(
  context: CanvasRenderingContext2D,
  levels: number[],
  width: number,
  y: (level: number) => number,
  isSmooth: boolean,
) {
  const last = levels.length - 1;
  const step = width / Math.max(last, 1);
  const at = (i: number) => y(levels[Math.min(Math.max(i, 0), last)]);
  context.moveTo(0, at(0));
  // A single one is as loud all the way.
  if (last < 1) context.lineTo(width, at(0));
  for (let i = 0; i < last; i++) {
    if (!isSmooth) context.lineTo((i + 1) * step, at(i + 1));
    else
      context.bezierCurveTo(
        (i + 1 / 3) * step,
        at(i) + (at(i + 1) - at(i - 1)) / 6,
        (i + 2 / 3) * step,
        at(i + 1) - (at(i + 2) - at(i)) / 6,
        (i + 1) * step,
        at(i + 1),
      );
  }
}

const line: Draw = (context, { width, height, levels, marks, isSmooth, thick, tones }) => {
  // A thin one may reach over the edge by a hair, so that silence lies on the foot.
  const inside = thick > 4 ? thick / 2 : 1;
  const y = (level: number) => height - inside - level * (height - inside * 2);
  context.beginPath();
  trace(context, levels, width, y, isSmooth);
  context.strokeStyle = tones.lit;
  context.lineWidth = thick;
  [context.lineJoin, context.lineCap] = ["round", "butt"];
  context.stroke();
  context.lineTo(width, height);
  context.lineTo(0, height);
  context.fillStyle = tones.lit;
  context.globalAlpha *= 0.16;
  context.fill();
  context.globalAlpha /= 0.16;
  if (tones.mark) context.fillStyle = tones.mark;
  const step = width / Math.max(levels.length - 1, 1);
  marks?.forEach((top, i) => {
    if (top > levels[i]) context.fillRect(i * step - 3, y(top) - 1, 6, MARK);
  });
};

/** How high each of the three curves is, how much of it is seen, and how thick it is, in parts of the first. */
const CURVES = [
  [0.45, 0.3, 0.6],
  [0.7, 0.55, 0.8],
  [1, 1, 1],
];

const wave: Draw = (context, { width, height, levels, thick, tones }) => {
  const [middle, most] = [height / 2, Math.max(height / 2 - thick, 1)];
  context.strokeStyle = tones.lit;
  [context.lineJoin, context.lineCap] = ["round", "butt"];
  const { globalAlpha } = context;
  for (const [high, seen, wide] of CURVES) {
    context.beginPath();
    trace(context, levels, width, (level) => middle - level * most * high, true);
    trace(context, levels, width, (level) => middle + level * most * high, true);
    context.globalAlpha = globalAlpha * seen;
    context.lineWidth = thick * wide;
    context.stroke();
  }
  context.globalAlpha = globalAlpha;
};

const middleOf = (levels: number[]) => levels.reduce((sum, level) => sum + level, 0) / Math.max(levels.length, 1);

/** Where the spokes begin and how long they get, and how large the disc is, in parts of the smaller side. */
const [HUB, SPOKE] = [0.24, 0.24];
/** No spoke is thicker than this, in the same parts: its round ends would leave it no way to go. */
const THICKEST = 0.06;

const radial: Draw = (context, { width, height, levels, ends, pitch, bar, tones }) => {
  const [x, y, side] = [width / 2, height / 2, Math.min(width, height)];
  const [hub, turn] = [side * HUB, FULL / levels.length];
  const thick = Math.max(Math.min(hub * turn * (bar / pitch), side * THICKEST), 1);
  const cap = ends === "square" ? 0 : thick / 2;
  const spoke = (level: number, i: number) => {
    const [cos, sin] = [Math.cos(i * turn - FULL / 4), Math.sin(i * turn - FULL / 4)];
    const [from, to] = [hub + cap, hub + cap + Math.max(level * (side * SPOKE + hub * 0.08 - cap * 2), 1)];
    context.moveTo(x + cos * from, y + sin * from);
    context.lineTo(x + cos * to, y + sin * to);
  };
  context.lineCap = ends === "square" ? "butt" : "round";
  context.lineWidth = thick;
  if (tones.steps)
    levels.forEach((level, i) => {
      context.beginPath();
      spoke(level, i);
      context.strokeStyle = toneOf(tones.steps as string[], level);
      context.stroke();
    });
  else {
    context.beginPath();
    levels.forEach(spoke);
    context.strokeStyle = tones.lit;
    context.stroke();
  }
  const { globalAlpha } = context;
  context.beginPath();
  context.arc(x, y, hub * (0.7 + middleOf(levels) * 0.24), 0, FULL);
  context.fillStyle = tones.lit;
  context.globalAlpha = globalAlpha * 0.3;
  context.fill();
  context.globalAlpha = globalAlpha;
};

/** How large each of the shapes in each other is: together they are soft at the edge and full in the middle. */
const SHAPES = [1, 0.8, 0.6, 0.4];
/** Which of five parts of the pitches each bulge of one side follows: deep ones lie beside high ones, or it would only be a drop. */
const PARTS = [0, 3, 1, 4, 2];
/** How far each of them reaches: as loud as its pitches are together. One list for all of them. */
const bulges = [0, 0, 0, 0, 0];

const blob: Draw = (context, { width, height, levels, tones }) => {
  const [x, y, side] = [width / 2, height / 2, Math.min(width, height)];
  // The pitches go down both sides from the top, so that the deepest and the highest never meet.
  const [half, count] = [bulges.length, bulges.length * 2];
  for (let i = 0; i < half; i++) {
    const from = Math.floor((PARTS[i] * levels.length) / half);
    const to = Math.max(Math.ceil(((PARTS[i] + 1) * levels.length) / half), from + 1);
    bulges[i] = 0;
    for (let k = from; k < to; k++) bulges[i] += levels[k] / (to - from);
  }
  const reach = (i: number) => side * (0.18 + 0.32 * bulges[i < half ? i : count - 1 - i]);
  const across = (i: number, by: number) => x + Math.sin(((i + 0.5) / count) * FULL) * by;
  const down = (i: number, by: number) => y - Math.cos(((i + 0.5) / count) * FULL) * by;
  const { globalAlpha } = context;
  context.fillStyle = tones.lit;
  context.globalAlpha = globalAlpha * 0.4;
  for (const size of SHAPES) {
    context.beginPath();
    for (let i = 0; i <= count; i++) {
      const [now, next] = [i % count, (i + 1) % count];
      const [by, then] = [reach(now) * size, reach(next) * size];
      const [toX, toY] = [(across(now, by) + across(next, then)) / 2, (down(now, by) + down(next, then)) / 2];
      if (i === 0) context.moveTo(toX, toY);
      else context.quadraticCurveTo(across(now, by), down(now, by), toX, toY);
    }
    context.fill();
  }
  context.globalAlpha = globalAlpha;
};

export const DRAW: Record<SoundStyle, Draw> = {
  bars: barsOf(false),
  mirror: barsOf(true),
  scroll: barsOf(false),
  segments: steppedOf(false),
  dots: steppedOf(true),
  line,
  wave,
  radial,
  blob,
};
