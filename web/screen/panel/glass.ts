// What fingers on a touchscreen do that Sidegrid reads over USB, as the browser would tell it of any other: as pointer events on what is
// under them, with a click after a tap and lists that scroll. The mouse and other touchscreens go on beside it. How long something took is known
// only by the touchscreen's own clock: a busy page hears of it late, and all at once. No React.
import { type After, clocks, type Point } from "../../engine/actions/fingers.ts";
import type { Tuning } from "../../engine/actions/strokes.ts";
import type { WirePanel, WirePanelFinger } from "../../formats/types.ts";
import type { Frames } from "../frames/frames.ts";
import { above, under } from "../under.ts";

/** Far from the numbers that browsers give, so no finger is taken for one of theirs. */
const FIRST = 1_000_000;
/** A finger that slides can lose the glass for a moment: one that comes down this soon, in ms, and this near, in px, is still that one. */
const [LOST, NEAR] = [40, 120];
/** What it was seen doing for so long says how fast it is, and after so long without a word it stands still, in ms. */
const [SEEN, STILL] = [40, 14];
/** It is never guessed further ahead than this, in px. */
const AHEAD = 48;

/** How fingers are read on this display. */
export type Reading = Pick<Tuning, "slop" | "hold" | "predict" | "together"> & {
  /** A tap with three fingers does something of its own here. */
  isTapTaken?: boolean;
  /** Whether something that lies over the page takes the hold of a finger there. A finger goes through it for everything else. */
  isHoldTaken?: (at: Point) => boolean;
};

interface Contact {
  pointer: number;
  isPrimary: boolean;
  target: Element;
  from: Point;
  at: Point;
  /** When it came, and when that is where it is, by the touchscreen's clock. */
  since: number;
  ms: number;
  /** Where it was lately, and when. */
  seen: { at: Point; ms: number }[];
  isMoved: boolean;
  /** One of three that came together, where such a tap does something of its own. */
  isOfThree: boolean;
  /** It is somewhere else than the page was told. */
  isNew: boolean;
  /** It was told further ahead than it is. */
  isAhead: boolean;
  /** The list that it scrolls: then it is nothing else any more. */
  scrolls?: Element;
  /** It is on a web page in a frame, and that has it. */
  isInside: boolean;
  /** It slid and went. It has gone for good once this has run out. */
  going?: () => void;
}

const far = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

/** What a browser would scroll when a finger on this goes that way: what lies on the way can forbid it. */
function scrolled(target: Element, [x, y]: [number, number]): Element | undefined {
  const isAcross = Math.abs(x) > Math.abs(y);
  for (let node: Element | null | undefined = target; node; node = above(node)) {
    const { touchAction, overflowX, overflowY } = getComputedStyle(node);
    if (!/auto|manipulation/.test(touchAction) && !touchAction.includes(isAcross ? "pan-x" : "pan-y")) return undefined;
    if (!/auto|scroll/.test(isAcross ? overflowX : overflowY)) continue;
    const [is, most, by] = isAcross
      ? [node.scrollLeft, node.scrollWidth - node.clientWidth, -x]
      : [node.scrollTop, node.scrollHeight - node.clientHeight, -y];
    if (by < 0 ? is > 0 : is < most - 1) return node;
  }
  return undefined;
}

export class Glass {
  reading: Reading = { slop: 12, hold: 500, predict: 0, together: 120 };
  readonly #all = new Map<number, Contact>();
  #next: number;
  #frame: number | undefined;
  #size: { width?: number; height?: number } = {};
  /** What is to be done once a finger was there, or gone, until then. */
  readonly #due = new Set<{ at: number; run: () => void }>();
  /** How far the page's clock is ahead of the touchscreen's: as little as was ever between the two. */
  #ahead = Number.POSITIVE_INFINITY;
  /** Where web pages in a frame can have fingers. */
  readonly #frames?: Frames;

  /** With `first` its numbers begin there: two of these can be on one page. */
  constructor(frames?: Frames, first = FIRST) {
    [this.#frames, this.#next] = [frames, first];
  }

  hear({ state, width, height, fingers = [], ms }: WirePanel) {
    if (state) {
      this.letGo();
      this.#size = { width, height };
      this.#ahead = Number.POSITIVE_INFINITY;
    }
    // Not under a finger: how long that is there would change.
    if (ms !== undefined && this.#all.size === 0) this.#ahead = Math.min(this.#ahead, performance.now() - ms);
    for (const finger of fingers) {
      this.#until(finger.ms);
      this[finger.is](finger.id, this.#place(finger), finger.ms);
    }
    if (ms !== undefined) this.#until(ms);
  }

  /** Nothing else was until then. */
  #until(ms: number) {
    const isDue = () => [...this.#due].filter(({ at }) => at <= ms).sort((a, b) => a.at - b.at);
    if (isDue().length === 0) return;
    // One that moved off by then has to be known to.
    this.#tell();
    for (const one of isDue()) if (this.#due.delete(one)) one.run();
  }

  #after(from: number, ms: number, run: () => void) {
    const one = { at: from + ms, run };
    this.#due.add(one);
    return () => void this.#due.delete(one);
  }

  /** Every finger is gone, and none of them has pressed anything by that. */
  letGo() {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#frame = undefined;
    const all = [...this.#all.values()];
    this.#all.clear();
    for (const contact of all) this.#cancel(contact);
    this.#frames?.letGo();
    this.#due.clear();
  }

  /** The panel's own px are px of the monitor. Without them the page covers all of it. */
  #place({ x, y }: WirePanelFinger): Point {
    const on = (share: number, size: number | undefined, room: number) =>
      size === undefined ? Math.min(share * room, room - 1) : Math.min(share * size, size - 1) / devicePixelRatio;
    return { x: on(x, this.#size.width, innerWidth), y: on(y, this.#size.height, innerHeight) };
  }

  down(id: number, at: Point, ms: number) {
    const back = [...this.#all].find(([, { going, at: last }]) => going !== undefined && far(last, at) <= NEAR);
    if (back) {
      const [was, contact] = back;
      contact.going?.();
      contact.going = undefined;
      this.#all.delete(was);
      this.#all.set(id, contact);
      return this.move(id, at, ms);
    }
    const before = this.#all.get(id);
    if (before) {
      this.#all.delete(id);
      this.#cancel(before);
    }
    this.#tell();
    const target = under(at);
    if (!target) return;
    const contact: Contact = {
      pointer: this.#next++,
      isPrimary: this.#all.size === 0,
      target,
      from: at,
      at,
      since: ms,
      ms,
      seen: [{ at, ms }],
      isMoved: false,
      isOfThree: false,
      isNew: false,
      isAhead: false,
      isInside: false,
    };
    this.#all.set(id, contact);
    const near = [...this.#all.values()].filter((one) => ms - one.since <= this.reading.together);
    const isThree = near.length > 2;
    if (this.reading.isTapTaken && isThree) for (const one of near) one.isOfThree = true;
    if (isThree) this.#takeBack(near);
    // Asked before anybody hears of the finger: what is there can go with it.
    const isOurs = isThree || this.reading.isHoldTaken?.(at) === true;
    this.#send("pointerdown", contact);
    if (isOurs || !this.#frames?.down(contact.pointer, target, at)) return;
    // It was a touch, for whoever waits for one, and it presses nothing here.
    contact.isInside = true;
    this.#send("pointercancel", contact);
  }

  /** Three are for the display itself, and two of them were on a web page until now: it is as if they came down here. */
  #takeBack(all: Contact[]) {
    const inside = all.filter((one) => one.isInside && !one.going);
    if (inside.length === 0) return;
    this.#frames?.letGo();
    for (const contact of inside) {
      const { from, at, since, ms } = contact;
      Object.assign(contact, { isInside: false, isMoved: false, pointer: this.#next++, at: from, ms: since });
      this.#send("pointerdown", contact);
      Object.assign(contact, { at, ms, isNew: true });
    }
    this.#soon();
  }

  move(id: number, at: Point, ms: number) {
    const contact = this.#all.get(id);
    if (!contact) return;
    contact.seen = [...contact.seen.filter((one) => ms - one.ms <= SEEN), { at, ms }];
    [contact.at, contact.ms] = [at, ms];
    if (contact.isInside) {
      contact.isMoved ||= far(contact.from, at) > this.reading.slop;
      return this.#frames?.move(contact.pointer, at);
    }
    contact.isNew = true;
    // At once when it moves off: by the next picture it can be back where it came down.
    if (!contact.isMoved && far(contact.from, at) > this.reading.slop) this.#tell();
    else this.#soon();
  }

  up(id: number, at: Point, ms: number) {
    const contact = this.#all.get(id);
    if (!contact) return;
    [contact.at, contact.ms] = [at, ms];
    if (contact.isInside) this.#frames?.move(contact.pointer, at);
    else contact.isNew ||= contact.isMoved;
    this.#tell();
    if (!contact.isMoved) return this.#end(id, contact);
    contact.going = this.#after(ms, LOST, () => this.#end(id, contact));
  }

  #end(id: number, contact: Contact) {
    this.#all.delete(id);
    if (contact.isInside) return this.#frames?.up(contact.pointer);
    if (contact.scrolls) return;
    this.#send("pointerup", contact);
    const { target, isMoved, isOfThree, since, ms, at } = contact;
    // As a browser: what was held isn't clicked, and neither is what three are on.
    if (isMoved || isOfThree || ms - since >= this.reading.hold || !target.isConnected) return;
    const [clientX, clientY] = [at.x, at.y];
    const click = { bubbles: true, cancelable: true, composed: true, detail: 1, clientX, clientY };
    target.dispatchEvent(new MouseEvent("click", click));
  }

  #cancel(contact: Contact) {
    contact.going?.();
    if (contact.isInside) this.#frames?.letGo();
    else if (!contact.scrolls) this.#send("pointercancel", contact);
  }

  /** It moves about a hundred times a second, and the page draws less often. */
  #soon() {
    this.#frame ??= requestAnimationFrame(() => {
      this.#frame = undefined;
      this.#tell();
    });
  }

  /** Tells the page where they are now. */
  #tell() {
    for (const contact of [...this.#all.values()]) {
      const { isNew, isAhead, scrolls } = contact;
      if (!isNew && !isAhead) continue;
      contact.isNew = false;
      if (scrolls) this.#scroll(contact, scrolls);
      else this.#moved(contact, isNew);
    }
  }

  #scroll({ from, at }: Contact, list: Element) {
    list.scrollBy({ left: from.x - at.x, top: from.y - at.y, behavior: "instant" });
    [from.x, from.y] = [at.x, at.y];
  }

  #moved(contact: Contact, isNew: boolean) {
    const { from, at, target } = contact;
    if (!contact.isMoved && far(from, at) > this.reading.slop) {
      contact.isMoved = true;
      const list = scrolled(target, [at.x - from.x, at.y - from.y]);
      if (list) {
        // From here on it is the list's, and nothing it came down on is pressed.
        this.#send("pointercancel", contact);
        contact.scrolls = list;
        contact.from = { ...at };
        contact.isAhead = false;
        return;
      }
    }
    const ahead = this.#guess(contact);
    contact.isAhead = ahead !== undefined;
    // One that was told ahead and stands still by now is told where it is.
    if (contact.isAhead) this.#soon();
    if (isNew || !ahead) this.#send("pointermove", contact, ahead);
  }

  /** Where it is by the time it is drawn. Undefined when it stands still, or nobody wants it guessed. */
  #guess({ seen, at }: Contact): Point | undefined {
    const [first, last] = [seen[0], seen[seen.length - 1]];
    const [ms, late] = [last.ms - first.ms, Math.max(performance.now() - this.#ahead - last.ms, 0)];
    if (this.reading.predict === 0 || ms <= 0 || late > STILL) return undefined;
    const by = (late + this.reading.predict) / ms;
    const [x, y] = [(last.at.x - first.at.x) * by, (last.at.y - first.at.y) * by];
    const less = Math.min(1, AHEAD / Math.max(Math.hypot(x, y), 1));
    return { x: at.x + x * less, y: at.y + y * less };
  }

  #send(name: string, contact: Contact, ahead?: Point) {
    const { pointer: pointerId, isPrimary, target, at, since, ms } = contact;
    const isDown = name === "pointerdown" || name === "pointermove";
    const as = ({ x: clientX, y: clientY }: Point): PointerEventInit => ({
      bubbles: true,
      cancelable: true,
      composed: true,
      pointerId,
      pointerType: "touch",
      isPrimary,
      clientX,
      clientY,
      button: name === "pointermove" ? -1 : 0,
      buttons: isDown ? 1 : 0,
      pressure: isDown ? 0.5 : 0,
    });
    const event = new PointerEvent(name, {
      ...as(at),
      predictedEvents: ahead && [new PointerEvent(name, as(ahead))],
    });
    // When it was, and not when the page heard of it.
    Object.defineProperty(event, "timeStamp", { value: ms + this.#ahead });
    const after: After = (wait, run) => this.#after(since, wait, run);
    if (name === "pointerdown") clocks.set(event, after);
    // What it came down on can be gone by now, and what else it is about still has to hear of it.
    (target.isConnected ? target : document.documentElement).dispatchEvent(event);
  }
}
