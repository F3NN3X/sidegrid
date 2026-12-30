// A value under a finger: which one that is, what is sent of it, and what is shown until the server says the same. No React.
import type { Went } from "../source";
import { type End, type Fingers, type Point, type Press, pressed, type Touched } from "./fingers";
import { Marks } from "./marks";
import { type Ring, SWEEP, Turn } from "./turn";

/** Milliseconds between two that are sent. */
const EVERY = 100;
/** How long what was set is shown after it was taken, when the server doesn't say it itself. */
const SETTLES = 1500;
/** So far along it, or this long still, and the finger is meant for it. Across it, it swipes. */
const [MEANT, RESTS] = [4, 150];

/** Sends the newest value: one at a time, no more than so many a second, and always the last one. */
export class Sending {
  readonly #told: (went: Went, isLast: boolean) => void;
  #next: (() => Promise<Went>) | undefined;
  #isBusy = false;
  #at = Number.NEGATIVE_INFINITY;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(told: (went: Went, isLast: boolean) => void) {
    this.#told = told;
  }

  /** `send` knows its value and whom it is for: that can be somebody else by the time it goes out. */
  put(send: () => Promise<Went>) {
    this.#next = send;
    this.#go();
  }

  /** Nobody drags any more: what is left goes out at once, or after the one that is on its way. */
  finish() {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#at = Number.NEGATIVE_INFINITY;
    this.#go();
  }

  /** What wasn't sent yet isn't sent any more. Whether there was any. */
  drop(): boolean {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    const had = this.#next !== undefined;
    this.#next = undefined;
    return had;
  }

  #go() {
    if (this.#isBusy || this.#timer !== undefined || this.#next === undefined) return;
    const left = this.#at + EVERY - performance.now();
    if (left > 0) {
      this.#timer = setTimeout(() => {
        this.#timer = undefined;
        this.#go();
      }, left);
      return;
    }
    const send = this.#next;
    this.#next = undefined;
    this.#isBusy = true;
    this.#at = performance.now();
    void send().then((went) => {
      this.#isBusy = false;
      // One that is refused takes those after it along.
      if (!went.isDone) this.drop();
      this.#told(went, this.#next === undefined);
      this.#go();
    });
  }
}

/** The scale it is dragged on, in the unit that is shown, and how many of the source's own go into one of that. */
export interface Scale {
  low: number;
  high: number;
  step: number;
  /** The source says itself what it goes in: where that is counted from, and its own ends, which may be no whole step. */
  own?: { from: number; ends: number[] };
  /** So near to what was set, it is that. */
  near: number;
  times: number;
}

/** A step that can be seen: as fine as the value is written, or a hundredth of its scale. */
export function stepOf(low: number, high: number, format: string | undefined): number {
  const places = /^\d$/.test(format ?? "") ? Number(format) : format === "int" ? 0 : undefined;
  if (places !== undefined) return 10 ** -places;
  return high - low >= 20 ? 1 : 10 ** Math.floor(Math.log10((high - low) / 100 || 1));
}

/** So little of a step beside a whole one is how a computer or a device counts: 20.999999 is 21. */
const NOTHING = 0.01;

/** So many of the source's own steps up or down. From between two of them, the first goes to the next one. */
export function onward(value: number, by: number, { low, step, own }: Scale): number {
  const first = own?.from ?? low;
  const at = (value - first) / step;
  const from = by > 0 ? Math.floor(at + NOTHING) : Math.ceil(at - NOTHING);
  return first + (from + by) * step;
}

/** On a step of the source's own, or on one of its own ends: whichever is nearest of those on the scale. */
function onOwn(value: number, { low, high, step }: Scale, { from, ends }: { from: number; ends: number[] }): number {
  const within = Math.min(Math.max(value, low), high);
  const at = Math.round((within - from) / step);
  const all = [...ends, ...[at - 1, at, at + 1].map((steps) => Number((from + steps * step).toFixed(6)))];
  const fit = all.filter((one) => one >= low && one <= high);
  return fit.reduce((a, b) => (Math.abs(b - within) < Math.abs(a - within) ? b : a), fit[0] ?? within);
}

export function stepped(value: number, scale: Scale): number {
  const { low, high, step, own } = scale;
  if (own) return Number(onOwn(value, scale, own).toFixed(6));
  const at = low + Math.round((value - low) / step) * step;
  // Not 0.30000000000000004.
  return Number(Math.min(Math.max(at, low), high).toFixed(6));
}

interface Dragged {
  node: HTMLElement;
  fingers: Fingers;
  isUpright: boolean;
  /** Undefined: nobody knows its value or its ends, so it can't be moved. */
  scale: () => Scale | undefined;
  /** The px of the page its lowest and its highest stand at, along the way it is dragged. */
  ends: () => [number, number];
  /** The ring it is turned along, for one that is turned and not slid. */
  ring?: () => Ring | undefined;
  /** What is shown now, in the unit of the scale. */
  current?: () => number | undefined;
  /** What sends one, in the source's own unit, to whom it is for now. */
  ready: (value: number) => () => Promise<Went>;
  /** What is shown is another one now. */
  changed: () => void;
}

export class Drag implements Touched {
  readonly #given: Dragged;
  readonly #marks: Marks;
  readonly #sending: Sending;
  /** What a finger set, in the source's own unit, for as long as it is shown in place of what the server says. */
  #mine: number | undefined;
  #isHeld = false;
  #isSent = true;
  #isOver = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(given: Dragged) {
    this.#given = given;
    this.#marks = new Marks(given.node, given.fingers);
    this.#sending = new Sending((went, isLast) => this.#told(went, isLast));
  }

  get mine() {
    return this.#mine;
  }
  get isHeld() {
    return this.#isHeld;
  }

  /** The server says this now. Once it is what was set, there is nothing to wait for. */
  hears(value: unknown) {
    if (this.#mine === undefined || this.#isHeld || !this.#isSent || typeof value !== "number") return;
    const { near, times } = this.#given.scale() ?? { near: 0, times: 1 };
    if (Math.abs(value - this.#mine) * Math.abs(times) <= near) this.#settle();
  }

  /** It goes. Where a finger let it go is still sent. One that is held was dropped with its press. */
  close() {
    this.#isOver = true;
    clearTimeout(this.#timer);
    this.#sending.finish();
    this.#marks.clear();
    this.#mine = undefined;
  }

  /** With the keyboard: a value in the unit that is shown. */
  type(value: number) {
    const scale = this.#given.scale();
    if (scale) this.#set(stepped(value, scale), scale);
  }

  #set(value: number, { times }: Scale) {
    const own = Number((value / times).toFixed(6));
    if (own === this.#mine) return;
    clearTimeout(this.#timer);
    this.#mine = own;
    this.#isSent = false;
    this.#marks.clear();
    this.#given.changed();
    this.#sending.put(this.#given.ready(own));
  }

  #settle() {
    clearTimeout(this.#timer);
    this.#mine = undefined;
    this.#given.changed();
  }

  #told(went: Went, isLast: boolean) {
    if (this.#isOver) return;
    if (!went.isDone) {
      this.#isSent = true;
      this.#marks.show("failed", {
        say: went.why ?? (went.asks ? "This can't be dragged." : "Action failed. Check the connection."),
      });
      if (this.#mine !== undefined) this.#settle();
    } else if (isLast) {
      this.#isSent = true;
      clearTimeout(this.#timer);
      if (!this.#isHeld) this.#timer = setTimeout(() => this.#settle(), SETTLES);
    }
  }

  start(from: Point, isTyped: boolean): Press | undefined {
    if (isTyped || !this.#given.scale()) return undefined;
    const { node, isUpright, ends, fingers } = this.#given;
    const ring = this.#given.ring?.();
    const turn = ring && new Turn(ring, from);
    // The middle of a dial, and what is beside it, are for what the dial stands on.
    if (turn && !turn.isOn) return undefined;
    /** How far a dial is turned, also between two steps. */
    let turned: number | undefined;
    let [at, isMeant] = [from, false];
    let along: [number, number] | undefined;
    pressed(node, true);
    const put = () => {
      const scale = this.#given.scale();
      if (!scale) return;
      const long = scale.high - scale.low;
      const to = (share: number) => scale.low + Math.min(Math.max(share, 0), 1) * long;
      if (turn) {
        const by = turn.by(at);
        if (by === 0) return;
        // Asked at the first turn: under a finger that only rests, something else may still change it.
        turned ??= this.#given.current?.();
        if (turned === undefined) return;
        // Where it ends it stays, and goes back with the finger at once.
        turned = to((turned - scale.low) / long + by / SWEEP);
        return this.#set(stepped(turned, scale), scale);
      }
      along ??= ends();
      const share = ((isUpright ? at.y : at.x) - along[0]) / (along[1] - along[0] || 1);
      this.#set(stepped(to(share), scale), scale);
    };
    const begin = () => {
      leave?.();
      // What was set before stays under the finger, however long that holds still.
      clearTimeout(this.#timer);
      isMeant = true;
      this.#isHeld = true;
      follow(node, true);
      put();
    };
    const leave = fingers.isHoldTaken ? undefined : fingers.after(RESTS, begin);
    return {
      isUsed: () => isMeant,
      move: (to) => {
        at = to;
        if (isMeant) put();
        else {
          const [x, y] = [Math.abs(to.x - from.x), Math.abs(to.y - from.y)];
          const [own, across] = turn ? turn.ways(to) : isUpright ? [y, x] : [x, y];
          if (own >= MEANT && own >= across) begin();
          else if (across > fingers.tuning.slop) return false;
        }
        return true;
      },
      end: (how: End, say?: string) => {
        leave?.();
        // A tap says where a slider is to stand. A dial would jump.
        if (how === "up" && !isMeant && !turn) begin();
        pressed(node, false);
        follow(node, false);
        this.#isHeld = false;
        if (!isMeant) return;
        if (how !== "up") {
          // Nobody knows where it was meant to end, so it stays where it was sent last.
          this.#sending.drop();
          this.#isSent = true;
          this.#settle();
          if (say) this.#marks.show("failed", { say });
        } else if (this.#isSent && this.#mine !== undefined) this.#timer = setTimeout(() => this.#settle(), SETTLES);
        this.#given.changed();
      },
    };
  }
}

/** What follows a finger doesn't glide after it. */
const follow = (node: HTMLElement, isHeld: boolean) => node.toggleAttribute("data-dragged", isHeld);
