// What fingers on a touchscreen do that Sidegrid reads over USB, as the browser would tell it of any other: as pointer events on what is
// under them, with a click after a tap and lists that scroll. The mouse and other touchscreens go on beside it. No React.
import type { Point } from "../../engine/actions/fingers.ts";
import type { Tuning } from "../../engine/actions/strokes.ts";
import type { WirePanel, WirePanelFinger } from "../../formats/types.ts";

/** Far from the numbers that browsers give, so no finger is taken for one of theirs. */
const FIRST = 1_000_000;
/** A finger that slides can lose the glass for a moment: one that comes down this soon, in ms, and this near, in px, is still that one. */
const [LOST, NEAR] = [40, 120];
/** What it was seen doing for so long says how fast it is, and after so long without a word it stands still, in ms. */
const [SEEN, STILL] = [40, 14];
/** It is never guessed further ahead than this, in px. */
const AHEAD = 48;

/** How fingers are read on this display, and how many ms ahead one is guessed where it is only drawn. */
export type Reading = Pick<Tuning, "slop" | "hold"> & { ahead: number };

interface Contact {
  pointer: number;
  isPrimary: boolean;
  target: Element;
  from: Point;
  at: Point;
  since: number;
  /** Where it was lately, and when. */
  seen: { at: Point; ms: number }[];
  isMoved: boolean;
  /** It is somewhere else than the page was told. */
  isNew: boolean;
  /** It was told further ahead than it is. */
  isAhead: boolean;
  /** The list that it scrolls: then it is nothing else any more. */
  scrolls?: Element;
  /** It slid and went. It has gone for good once this has run out. */
  going?: ReturnType<typeof setTimeout>;
}

const far = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

/** The innermost there, also in what the engine shuts off from the rest. */
function under({ x, y }: Point): Element | undefined {
  let found = document.elementFromPoint(x, y);
  for (;;) {
    const inner = found?.shadowRoot?.elementFromPoint(x, y);
    if (!inner || inner === found) return found ?? undefined;
    found = inner;
  }
}

const above = (node: Element) => node.assignedSlot ?? node.parentElement ?? (node.getRootNode() as ShadowRoot).host;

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
  reading: Reading = { slop: 12, hold: 500, ahead: 0 };
  readonly #all = new Map<number, Contact>();
  #next = FIRST;
  #frame: number | undefined;
  #size: { width?: number; height?: number } = {};

  hear({ state, width, height, fingers = [] }: WirePanel) {
    if (state) {
      this.letGo();
      this.#size = { width, height };
    }
    for (const finger of fingers) this[finger.is](finger.id, this.#place(finger));
  }

  /** Every finger is gone, and none of them has pressed anything by that. */
  letGo() {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#frame = undefined;
    const all = [...this.#all.values()];
    this.#all.clear();
    for (const contact of all) this.#cancel(contact);
  }

  /** The panel's own px are px of the monitor. Without them the page covers all of it. */
  #place({ x, y }: WirePanelFinger): Point {
    const on = (share: number, size: number | undefined, room: number) =>
      size === undefined ? Math.min(share * room, room - 1) : Math.min(share * size, size - 1) / devicePixelRatio;
    return { x: on(x, this.#size.width, innerWidth), y: on(y, this.#size.height, innerHeight) };
  }

  down(id: number, at: Point) {
    const now = performance.now();
    const back = [...this.#all].find(([, { going, at: last }]) => going !== undefined && far(last, at) <= NEAR);
    if (back) {
      const [was, contact] = back;
      clearTimeout(contact.going);
      contact.going = undefined;
      this.#all.delete(was);
      this.#all.set(id, contact);
      return this.move(id, at);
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
      since: now,
      seen: [{ at, ms: now }],
      isMoved: false,
      isNew: false,
      isAhead: false,
    };
    this.#all.set(id, contact);
    this.#send("pointerdown", contact);
  }

  move(id: number, at: Point) {
    const contact = this.#all.get(id);
    if (!contact) return;
    const ms = performance.now();
    contact.seen = [...contact.seen.filter((one) => ms - one.ms <= SEEN), { at, ms }];
    contact.at = at;
    contact.isNew = true;
    this.#soon();
  }

  up(id: number, at: Point) {
    const contact = this.#all.get(id);
    if (!contact) return;
    contact.at = at;
    contact.isNew ||= contact.isMoved;
    this.#tell();
    const ended = performance.now();
    if (!contact.isMoved) return this.#end(id, contact, ended);
    contact.going = setTimeout(() => this.#end(id, contact, ended), LOST);
  }

  #end(id: number, contact: Contact, ended: number) {
    this.#all.delete(id);
    if (contact.scrolls) return;
    this.#send("pointerup", contact, ended);
    const { target, isMoved, since, at } = contact;
    // As a browser: what was held isn't clicked.
    if (isMoved || ended - since >= this.reading.hold || !target.isConnected) return;
    const [clientX, clientY] = [at.x, at.y];
    const click = { bubbles: true, cancelable: true, composed: true, detail: 1, clientX, clientY };
    target.dispatchEvent(new MouseEvent("click", click));
  }

  #cancel(contact: Contact) {
    clearTimeout(contact.going);
    if (!contact.scrolls) this.#send("pointercancel", contact);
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
    const ahead = this.#ahead(contact);
    contact.isAhead = ahead !== undefined;
    // One that was told ahead and stands still by now is told where it is.
    if (contact.isAhead) this.#soon();
    if (isNew || !ahead) this.#send("pointermove", contact, undefined, ahead);
  }

  /** Where it is by the time it is drawn. Undefined when it stands still, or nobody wants it guessed. */
  #ahead({ seen, at }: Contact): Point | undefined {
    const [first, last] = [seen[0], seen[seen.length - 1]];
    const [ms, late] = [last.ms - first.ms, performance.now() - last.ms];
    if (this.reading.ahead === 0 || ms <= 0 || late > STILL) return undefined;
    const by = (late + this.reading.ahead) / ms;
    const [x, y] = [(last.at.x - first.at.x) * by, (last.at.y - first.at.y) * by];
    const less = Math.min(1, AHEAD / Math.max(Math.hypot(x, y), 1));
    return { x: at.x + x * less, y: at.y + y * less };
  }

  #send(name: string, contact: Contact, when?: number, ahead?: Point) {
    const { pointer: pointerId, isPrimary, target, at } = contact;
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
    // It went before it was clear that it had.
    if (when !== undefined) Object.defineProperty(event, "timeStamp", { value: when });
    // What it came down on can be gone by now, and what else it is about still has to hear of it.
    (target.isConnected ? target : document.documentElement).dispatchEvent(event);
  }
}
