// The scripts of widgets, in the worker. Each card's is in a closed room of its own, runs only when it is asked, one at a time and between two
// frames of the effects. What it answers is held to the format here, before the page has it, and its drawings are made here.
import type { QuickJSWASMModule } from "quickjs-emscripten-core";
import { draw } from "../effects/draw";
import { MOST_MARKS } from "../effects/limits";
import { type Colors, colorsOf, readMarks } from "../effects/marks";
import { ROLES, readPlaces, readView, type Shaped } from "./answer";
import { type Fault, Guest, TOO_SLOW } from "./guest";
import KIT from "./kit.js?raw";
import { LONGEST_ANSWER, TIMES, VIEW_MS } from "./limits";
import type { Heart, Pulse } from "./pulse";
import { isThing, short, Wrong } from "./shape";
import type { Asked, Drawing, OfWidget, ToWidget } from "./widget";

type Ask = Extract<ToWidget, { is: "ask" }>;
type Start = Extract<ToWidget, { is: "start" }>;

/** What there is of a part already. */
interface Had {
  shape?: string;
  texts?: string;
  boxes?: string;
  /** What its picture was made of. */
  marks?: string;
}

interface One {
  start: Start;
  pulse: Pulse;
  guest?: Guest;
  /** What it is to answer, and undefined once it did. */
  ask?: Ask;
  /** Values it may not have heard, because it had no time. */
  unheard: Record<string, string>;
  /** How often in a row it had no time. */
  late: number;
  view: Had;
  draws: Map<number, Had>;
}

/** Leaves out what is as it was. Undefined when all of it is. */
function news(had: Had, { shape, texts }: Shaped): Partial<Shaped> | undefined {
  const text = JSON.stringify(texts);
  const isOther = had.shape !== shape;
  if (!isOther && had.texts === text) return undefined;
  [had.shape, had.texts] = [shape, text];
  return isOther ? { shape, texts } : { texts };
}

/** The colours of the theme by their roles, and nothing else. */
function rolesOf(palette: Record<string, string>): Colors {
  const colors = colorsOf(palette);
  return (name) => {
    if (!ROLES.has(name.split("/")[0])) throw new Wrong(`it draws with "${short(name)}", which is no role of a colour`);
    return colors(name);
  };
}

export class Widgets {
  readonly #quickjs: QuickJSWASMModule;
  readonly #heart: Heart;
  readonly #say: (of: number, say: OfWidget, given?: Transferable[]) => void;
  readonly #all = new Map<number, One>();
  /** Those that are to run, the next one first. */
  #waiting: number[] = [];
  #timer: ReturnType<typeof setTimeout> | undefined;
  #canvas: OffscreenCanvas | undefined;

  constructor(
    quickjs: QuickJSWASMModule,
    heart: Heart,
    say: (of: number, say: OfWidget, given?: Transferable[]) => void,
  ) {
    [this.#quickjs, this.#heart, this.#say] = [quickjs, heart, say];
  }

  get isIdle() {
    return this.#waiting.length === 0;
  }

  hear(of: number, say: ToWidget) {
    if (say.is === "start") {
      const one = { start: say, pulse: this.#heart.of(of), unheard: {}, late: 0, view: {}, draws: new Map() };
      this.#all.set(of, one);
      return;
    }
    const one = this.#all.get(of);
    if (!one) return;
    one.ask = say;
    Object.assign(one.unheard, say.values);
    this.#wait(of);
  }

  end(of: number) {
    this.#all.get(of)?.guest?.close();
    this.#all.delete(of);
    this.#waiting = this.#waiting.filter((one) => one !== of);
  }

  #wait(of: number) {
    if (!this.#waiting.includes(of)) this.#waiting.push(of);
    this.#timer ??= setTimeout(this.#next, 0);
  }

  #next = () => {
    this.#timer = undefined;
    const of = this.#waiting.shift();
    const one = of === undefined ? undefined : this.#all.get(of);
    if (of !== undefined && one?.ask) {
      one.pulse.turn(0);
      this.#run(of, one, one.ask);
      one.pulse.turn();
    }
    if (this.#waiting.length > 0) this.#timer ??= setTimeout(this.#next, 0);
    else this.#heart.settle();
  };

  /** Is over, for good or for a while. */
  #stop(of: number, why: string, is: "stopped" | "rests" = "stopped") {
    this.end(of);
    this.#say(of, { is, script: 0, why });
  }

  /** It took the sandbox along. Nothing is closed any more: that would fail as well. */
  #broke(of: number, one: One, why: string) {
    this.#say(of, { is: "stopped", script: 0, why });
    this.#waiting = [];
    one.pulse.broke();
  }

  #run(of: number, one: One, ask: Ask) {
    const start = performance.now();
    if (!one.guest) {
      const { source, set, rules } = one.start;
      try {
        const given = { set, reads: rules.reads, most: MOST_MARKS };
        one.guest = new Guest(this.#quickjs, source, { kit: KIT, given });
      } catch (error) {
        const { message: why, isBroken } = error as Fault;
        if (isBroken) return this.#broke(of, one, why);
        return this.#stop(of, why, why === TOO_SLOW ? "rests" : "stopped");
      }
    }
    const { my, width, height } = ask;
    const draws = ask.draws.map(({ key, name, w, h }) => ({ key, name, w, h }));
    const told = { values: one.unheard, my, width, height, draws };
    const answer = one.guest.step(told, VIEW_MS * 2 ** one.late, LONGEST_ANSWER);
    const took = () => performance.now() - start;
    if (answer.isBroken) return this.#broke(of, one, String(answer.fault));
    if (answer.isLate) {
      // It can be the PC that has no time, so it has more of it the next time.
      if (++one.late < TIMES) return this.#wait(of);
      return this.#stop(of, TOO_SLOW, "rests");
    }
    one.ask = undefined;
    [one.unheard, one.late] = [{}, 0];
    if (answer.fault === "it takes too much memory") return this.#stop(of, answer.fault);
    const wrong = (why: string) => this.#say(of, { is: "wrong", took: took(), why });
    if (answer.fault) return wrong(answer.fault);
    if (answer.text === undefined) return wrong("its answer is too long");
    const given: Transferable[] = [];
    try {
      const { view, draws } = JSON.parse(answer.text) as { view: unknown; draws: Record<string, unknown> };
      const read = view === null ? undefined : readView(view, one.start.rules);
      const made = ask.draws.map((asked) => this.#draw(one, asked, draws[asked.key], given));
      // Only now: what was wrong halfway was not heard by the page.
      for (const key of one.draws.keys()) if (!ask.draws.some((asked) => asked.key === key)) one.draws.delete(key);
      this.#say(of, { is: "answer", took: took(), view: read && news(one.view, read), draws: made }, given);
    } catch (error) {
      for (const picture of given) (picture as ImageBitmap).close();
      one.draws.clear();
      // Something so odd that our own code fails on it is wrong as well.
      wrong(error instanceof Wrong ? error.message : "its answer can't be read");
    }
  }

  #draw(one: One, { key, name, w, h, scale, palette }: Asked, answer: unknown, given: Transferable[]): Drawing {
    const had = one.draws.get(key) ?? {};
    one.draws.set(key, had);
    if (!isThing(answer)) throw new Wrong(`the drawing "${name}" gave nothing`);
    const { boxes, ...places } = readPlaces(answer.places, name, one.start.rules);
    const other = news(had, places);
    const text = JSON.stringify(boxes);
    const isMoved = had.boxes !== text;
    had.boxes = text;
    const drawing: Drawing = { key };
    if (other || isMoved) drawing.places = { ...other, boxes };
    const marks = JSON.stringify(answer.marks);
    const of = JSON.stringify([w, h, scale, palette, marks]);
    if (of === had.marks) return drawing;
    const read = readMarks(marks, { colors: rolesOf(palette), cards: [], size: { width: w, height: h } });
    if (read.isOver) throw new Wrong(`the drawing "${name}" draws too much`);
    if (read.isWrong || read.marks.some(({ is }) => is === "image" || is === "in"))
      throw new Wrong(`the drawing "${name}" draws what isn't a drawing`);
    had.marks = of;
    const [width, height] = [w, h].map((px) => Math.max(Math.round(px * scale), 1));
    this.#canvas ??= new OffscreenCanvas(1, 1);
    [this.#canvas.width, this.#canvas.height] = [width, height];
    const on = this.#canvas.getContext("2d");
    if (!on) throw new Wrong("there is nothing to draw on");
    draw(on, read.marks, scale, () => undefined);
    drawing.picture = this.#canvas.transferToImageBitmap();
    given.push(drawing.picture);
    return drawing;
  }
}
