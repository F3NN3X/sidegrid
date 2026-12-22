// The script of one card, on the page. It collects what the script reads, asks for a view when any of it is another, at most once a frame and
// once at a time, and hands on what is new in the answer. A card that isn't on the page has none.
import type { Element, Widget } from "../../formats/types";
import { type Get, holds } from "../logic/condition";
import { filled } from "../logic/filled";
import type { Names, Placed } from "../values/names";
import type { Look, Readers } from "../values/readers";
import type { Box, Rules, Shaped } from "./answer";
import { Known } from "./known";
import { BUILDS_IN, MOST_BUILDS, MOST_SHARE } from "./limits";
import type { Owner, Scripts } from "./scripts";
import { Slots } from "./slots";
import type { Asked, OfWidget } from "./widget";

/** What a card shows of its script. */
export interface Said {
  view?: Element;
  /** The texts of the view. */
  slots?: Slots;
  /** Why there is none, in a sentence. */
  why?: string;
  /** The widget's `needs` holds. Until it does, nothing is asked. */
  isNeeded: boolean;
}

/** A place on the card that a drawing is made for. */
export interface Canvas {
  name: string;
  /** Undefined until it is known how large it is, and what it wears. */
  now(): Omit<Asked, "key" | "name"> | undefined;
  take(picture: ImageBitmap | undefined, places: (Partial<Shaped> & { boxes: Box[] }) | undefined): void;
}

export interface Given {
  scripts: Scripts;
  readers: Readers;
  card: Placed;
  widget: Widget;
  source: string;
  names: Names;
  my: ReadonlyMap<string, unknown>;
  size: { width: number; height: number };
  say: (said: Said) => void;
}

const MINUTE = 60_000;
/** Milliseconds of rest that can be owed before the next run waits: a few short runs after each other are always fine. */
const OWED = 500;

/** What each script did, by the name of its widget. Another script is another one. */
const all = new Map<string, { source: string; known: Known }>();
function knownOf(name: string, source: string): Known {
  const had = all.get(name);
  if (had?.source === source) return had.known;
  const known = new Known();
  all.set(name, { source, known });
  return known;
}

/** Every command and screen that something in here names: the server lets a display do what stands in the files, and nothing else. */
function touchesIn(value: unknown, found: { commands: string[]; screens: string[] }) {
  if (Array.isArray(value)) for (const one of value) touchesIn(one, found);
  else if (value && typeof value === "object")
    for (const [key, one] of Object.entries(value)) {
      if (key === "do" && typeof one === "string") found.commands.push(one);
      else if (key === "screen" && typeof one === "string") found.screens.push(one);
      else touchesIn(one, found);
    }
  return found;
}

function rulesOf(widget: Widget, card: Placed): Rules {
  return {
    reads: widget.reads ?? [],
    draws: widget.draws ?? [],
    set: (widget.settings ?? []).map(({ id }) => id),
    my: Object.keys(widget.my ?? {}),
    ...touchesIn([widget, card.settings], { commands: [], screens: [] }),
  };
}

export class Script implements Owner {
  readonly #given: Given;
  readonly #known: Known;
  readonly #stopReading: () => void;
  #size: Given["size"];
  #said: Said = { isNeeded: false };
  /** The shape its view has now. */
  #shape: string | undefined;
  /** What each value it reads is, and what the worker was told of it. */
  #values = new Map<string, unknown>();
  #told = new Map<string, string>();
  /** What else the last answer was for. */
  #of = "";
  readonly #canvases = new Map<number, Canvas>();
  #last = 0;
  #hasBegun = false;
  #isAsked = false;
  #isOther = true;
  /** How to call off the next time it is asked. */
  #next: (() => void) | undefined;
  #resting: ReturnType<typeof setTimeout> | undefined;
  /** Milliseconds it has to rest for what it took, and since when. */
  #owes = { ms: 0, at: 0 };
  /** When its card was built again, the last few times. */
  #builds: number[] = [];

  constructor(given: Given) {
    [this.#given, this.#size] = [given, given.size];
    this.#known = knownOf(String(given.card.widget), given.source);
    this.#stopReading = given.readers.add(this.#read, (error) => this.#fault(String(error)));
    given.say(this.#said);
    const stopped = this.#known.stopped.get(NAME);
    const rests = this.#known.resting(NAME);
    if (stopped) this.#fault(stopped);
    else if (rests) this.#rests(rests.why, rests.ms);
    else given.scripts.add(this);
  }

  close() {
    this.#stopReading();
    this.#next?.();
    clearTimeout(this.#resting);
    this.#given.scripts.remove(this);
    this.#canvases.clear();
    this.#given.say = () => {};
  }

  size(size: Given["size"]) {
    this.#size = size;
    this.changed();
  }

  /** Takes a place to draw on. Gives how to let it go. */
  draws(canvas: Canvas): () => void {
    const key = ++this.#last;
    this.#canvases.set(key, canvas);
    this.changed();
    return () => void this.#canvases.delete(key);
  }

  /** Something it is asked with can be another. */
  changed = () => {
    this.#isOther = true;
    this.#later();
  };

  #read = (look: Look) => {
    const { widget, names, my } = this.#given;
    const get: Get = (name) => names.get(names.whole(name)(look), look);
    for (const raw of widget.reads ?? []) this.#values.set(raw, get(raw));
    for (const id of my.keys()) look.own(names.mine(id));
    const { needs } = widget;
    const isNeeded =
      needs === undefined ||
      holds(
        filled(needs, (text) => names.whole(text)(look), get),
        get,
      );
    if (isNeeded !== this.#said.isNeeded) this.#say({ ...this.#said, isNeeded });
    this.changed();
  };

  #say(said: Said) {
    this.#said = said;
    this.#given.say(said);
  }

  // ---- asking

  /** Milliseconds until it may run again. */
  #wait(): number {
    const now = performance.now();
    this.#owes = { ms: Math.max(this.#owes.ms - (now - this.#owes.at), 0), at: now };
    const isMany = this.#builds.length >= MOST_BUILDS;
    return Math.max(this.#owes.ms - OWED, isMany ? this.#builds[0] + BUILDS_IN - now : 0);
  }

  #later() {
    if (this.#next || !this.#hasBegun || this.#isAsked || !this.#isOther || !this.#said.isNeeded) return;
    // No frame comes while nobody can see the page, so nothing is asked then.
    const inFrame = () => {
      const frame = requestAnimationFrame(() => {
        this.#next = undefined;
        this.#ask();
      });
      this.#next = () => cancelAnimationFrame(frame);
    };
    const ms = this.#wait();
    if (ms <= 0) return inFrame();
    const timer = setTimeout(inFrame, ms);
    this.#next = () => clearTimeout(timer);
  }

  #ask() {
    if (!this.#hasBegun || this.#isAsked) return;
    this.#isOther = false;
    const values: Record<string, string> = {};
    for (const [name, value] of this.#values) {
      const text = JSON.stringify(value) ?? "null";
      if (this.#told.get(name) === text) continue;
      this.#told.set(name, text);
      values[name] = text;
    }
    const draws = [...this.#canvases].flatMap(([key, canvas]): Asked[] => {
      const now = canvas.now();
      return now ? [{ key, name: canvas.name, ...now }] : [];
    });
    const rest = { my: Object.fromEntries(this.#given.my), ...this.#size, draws };
    const of = JSON.stringify(rest);
    if (Object.keys(values).length === 0 && of === this.#of) return;
    this.#of = of;
    this.#isAsked = true;
    this.#given.scripts.tell(this, { widget: { is: "ask", values, ...rest } });
  }

  // ---- what comes back

  nameOf = () => `widget ${this.#given.card.widget}`;

  begin() {
    const { widget, card, source, names } = this.#given;
    [this.#hasBegun, this.#isAsked, this.#of] = [true, false, ""];
    this.#told.clear();
    const set = JSON.stringify(names.settings());
    this.#given.scripts.tell(this, { widget: { is: "start", source, set, rules: rulesOf(widget, card) } });
    this.changed();
  }

  hear(say: OfWidget | { is: "image" }) {
    if (say.is === "image") return;
    if (say.is === "stopped" || say.is === "rests")
      return say.is === "rests" ? this.rest(say.why) : this.stop(0, say.why);
    this.#isAsked = false;
    this.#owes = { ms: this.#owes.ms + say.took / MOST_SHARE, at: this.#owes.at };
    if (say.is === "wrong") this.#fault(say.why);
    else {
      this.#view(say.view);
      for (const { key, picture, places } of say.draws) {
        const canvas = this.#canvases.get(key);
        if (!canvas) picture?.close();
        else canvas.take(picture, places);
        if (canvas && places?.shape !== undefined) this.#built();
      }
    }
    this.#later();
  }

  #built() {
    this.#builds = [...this.#builds, performance.now()].slice(-MOST_BUILDS);
  }

  #view(said: Partial<Shaped> | undefined) {
    const { shape, texts = [] } = said ?? {};
    const { slots, why, isNeeded } = this.#said;
    if (shape !== undefined && shape !== this.#shape) {
      this.#shape = shape;
      this.#built();
      return this.#say({ view: JSON.parse(shape), slots: new Slots(texts), isNeeded });
    }
    if (said && slots) this.#given.readers.changed(...slots.put(texts));
    if (!this.#shape && !this.#given.widget.layouts) return this.#fault('it exports no function called "view"');
    // It is right again.
    if (why !== undefined) this.#say({ ...this.#said, why: undefined });
  }

  // ---- what goes wrong

  #fault(why: string, how = "can't be used") {
    const say = `This widget's script ${how}: ${why}.`;
    if (say === this.#said.why) return;
    console.info(`${this.#given.card.widget} on the card ${this.#given.card.id}: ${say}`);
    this.#say({ ...this.#said, why: say });
  }

  #over() {
    this.#next?.();
    [this.#next, this.#hasBegun] = [undefined, false];
    this.#given.scripts.remove(this);
  }

  stop(_: number, why: string) {
    this.#known.stopped.set(NAME, why);
    this.#over();
    this.#fault(why);
  }

  rest(why: string) {
    const minutes = this.#known.rest(NAME, why);
    this.#over();
    this.#rests(why, minutes * MINUTE);
  }

  #rests(why: string, ms: number) {
    this.#fault(why, `rests for ${Math.ceil(ms / MINUTE)} minutes`);
    this.#resting = setTimeout(() => this.#given.scripts.add(this), ms);
  }

  failed(why: string) {
    this.#hasBegun = false;
    this.#fault(why);
  }
}
const NAME = "view";
