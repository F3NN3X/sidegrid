// What fingers did, from where and when each came and went: one that taps, holds or swipes, two that swipe, or three that tap. What decides
// is set per display. No DOM and no React: what turns the page and what shows how a touch was read both ask here.
import type { TouchTuning } from "../../formats/types";
import type { Point } from "./fingers";

export type Tuning = Required<Omit<TouchTuning, "show">>;
/**
 * How far a tap may move and how long a hold is, how far a swipe is, and how fast a shorter one has to be: in px, ms, px and px a second. Then
 * within how many ms fingers have to come to be one touch, and how many ms ahead one is guessed where it is only drawn.
 */
export const USUAL: Tuning = { slop: 12, hold: 500, swipe: 60, flick: 500, together: 120, predict: 16 };
export const tuningOf = (touch: TouchTuning | undefined): Tuning => ({ ...USUAL, ...touch });

/** A swipe takes no longer than this, in ms, */
const LONG = 900;
/** unless it goes along so much of the page's width. */
const WIDE = 0.25;
/** However fast it is, one that goes less far than this is a tap that slid, in px. Less only where a swipe itself is short. */
const LEAST = 30;

export interface Stroke {
  id: number;
  from: Point;
  to: Point;
  /** When it came, and how long it was there, in ms. */
  at: number;
  ms: number;
}
export interface Read {
  is: "tap" | "hold" | "swipe" | "move";
  /** The first is the finger that came first. */
  strokes: Stroke[];
}

const gone = ({ from, to }: Pick<Stroke, "from" | "to">) => [to.x - from.x, to.y - from.y] as const;
const farOf = (stroke: Stroke) => Math.max(...gone(stroke).map(Math.abs));
/** px a second. */
export const speedOf = (stroke: Stroke) => (farOf(stroke) / Math.max(stroke.ms, 1)) * 1000;
/** Whether so many px in this time are a swipe. `width` is the page's, for one that goes along it: from a part of that it can be slow. */
export const isSwipe = (far: number, ms: number, { slop, swipe, flick }: Tuning, width = Number.POSITIVE_INFINITY) => {
  const isFlick = far >= Math.min(LEAST, swipe / 2) && (far / Math.max(ms, 1)) * 1000 >= flick;
  return far > slop && (far >= Math.max(swipe, width * WIDE) || (ms <= LONG && (far >= swipe || isFlick)));
};
/** Whether it would be one on a page of any width. */
export const isQuick = (stroke: Stroke, tuning: Tuning) => isSwipe(farOf(stroke), stroke.ms, tuning);

export type Way = "left" | "right" | "up" | "down";
/** Which way it went. Undefined: none clearly. */
export function headingOf(stroke: Pick<Stroke, "from" | "to">): Way | undefined {
  const [x, y] = gone(stroke);
  if (Math.abs(x) > Math.abs(y) * 2) return x < 0 ? "left" : "right";
  if (Math.abs(y) > Math.abs(x) * 2) return y < 0 ? "up" : "down";
  return undefined;
}

/** Which way it went along the page: 1 is on, to the left. Undefined: neither way clearly. */
export function wayOf(stroke: Pick<Stroke, "from" | "to">): 1 | -1 | undefined {
  const way = headingOf(stroke);
  return way === "left" ? 1 : way === "right" ? -1 : undefined;
}

/** What several fingers do that is for the whole display, as gestures.schema.json has it. */
export interface Gesture {
  fingers: "two" | "three";
  way: "tap" | Way;
}

/** Undefined: it is none. Two that swipe along the page turn it, and are none of these. */
export function gestureOf({ is, strokes }: Read, tuning: Tuning): Gesture | undefined {
  const fingers = ([undefined, undefined, "two", "three"] as const)[strokes.length];
  // One that went before the last one came was a touch of its own, and has pressed what it was on.
  const areTogether = Math.max(...strokes.map(({ at }) => at)) <= Math.min(...strokes.map(({ at, ms }) => at + ms));
  if (!fingers || !areTogether) return undefined;
  if (is === "tap") return fingers === "three" ? { fingers, way: "tap" } : undefined;
  const way = headingOf(strokes[0]);
  // Slowly only a page is turned: what this does isn't seen coming.
  if (is !== "swipe" || !way || !strokes.every((one) => isQuick(one, tuning))) return undefined;
  return fingers === "two" && wayOf(strokes[0]) ? undefined : { fingers, way };
}

function read(strokes: Stroke[], tuning: Tuning, width: number): Read {
  const [first] = strokes;
  const isStill = strokes.every(({ from, to }) => Math.hypot(to.x - from.x, to.y - from.y) <= tuning.slop);
  const isLong = strokes.some(({ ms }) => ms >= tuning.hold);
  if (isStill) return { is: isLong ? "hold" : "tap", strokes };
  const way = headingOf(first);
  const isOneWay = strokes.length === 1 || (way && strokes.every((one) => headingOf(one) === way));
  const isSwiped =
    isOneWay && strokes.every((one) => isSwipe(farOf(one), one.ms, tuning, wayOf(one) ? width : undefined));
  return { is: isSwiped ? "swipe" : "move", strokes };
}

export class Strokes {
  /** Those of this touch, from its first finger until none is there. */
  #all: Stroke[] = [];
  readonly #down = new Set<number>();
  /** They came one after the other: only the first one counts, as if it were alone. */
  #isApart = false;
  #isLost = false;

  /**
   * Gives how many fingers there are in this touch, when they came together. `isFirst`: no other one is there now, so what wasn't heard to
   * go is forgotten. One that isn't, and comes when none is known, is of a touch that began elsewhere: that is nothing here.
   */
  down(id: number, from: Point, at: number, { together }: Tuning, isFirst: boolean): number {
    if (isFirst) this.#down.clear();
    if (this.#down.size === 0) [this.#all, this.#isApart, this.#isLost] = [[], false, !isFirst];
    this.#down.add(id);
    if (at - (this.#all[0]?.at ?? at) > together) this.#isApart = true;
    if (!this.#isApart) this.#all.push({ id, from, to: from, at, ms: 0 });
    return this.#isApart ? 1 : this.#all.length;
  }

  /**
   * A finger went, on a page of this width. `isUsed`: it did something already, so the touch is nothing else. Gives what the touch was, once
   * that is known.
   */
  up(id: number, to: Point, at: number, tuning: Tuning, width: number, isUsed = false): Read | undefined {
    if (!this.#down.delete(id)) return undefined;
    const own = this.#all.find((one) => one.id === id);
    if (own) Object.assign(own, { to, ms: at - own.at });
    this.#isLost ||= isUsed && own !== undefined;
    const [first] = this.#all;
    if (this.#isLost || !own) return undefined;
    if (this.#isApart) return own === first ? read([first], tuning, width) : undefined;
    return this.#down.size === 0 ? read(this.#all, tuning, width) : undefined;
  }

  /** What the fingers that are down do from here on is nothing. */
  end() {
    this.#isLost = true;
  }

  /** The browser took it. */
  lose(id: number) {
    this.#down.delete(id);
    this.#isLost = true;
  }
}
