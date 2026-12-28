// Runs the effects of a page and draws them, in the worker. It keeps its own time, so the page has nothing to do for a frame: it only says what
// is on it when that is something else. Each effect is in a closed room of its own (scripts/guest.ts), what it hands out is read as a
// stranger's (marks.ts), and what is drawn is looked at in little before anybody sees it (little.ts): one that makes the page flash is over.
import type { QuickJSWASMModule } from "quickjs-emscripten-core";
import { untilNext } from "../frames";
import { type Fault, Guest, TOO_SLOW } from "../scripts/guest";
import type { Pulse } from "../scripts/pulse";
import { draw } from "./draw";
import { type Light, stacked } from "./flash";
import KIT from "./kit.js?raw";
import { COST_MS, COST_PIXELS, MOST_IMAGES, MOST_MARKS, MOVED, SCRIPT_MS } from "./limits";
import { Little } from "./little";
import { type Colors, colorsOf, type Mark, readMarks } from "./marks";
import type { CardSeen, CardTold, Happened, Layer, Moment, OfEffects, Scene, Size, Start } from "./messages";
import { Pace, Spent, Tally } from "./pace";
import { FLASH_SHARE, Flashes } from "./turns.js";

const now = () => performance.now();

const LAYERS: Layer[] = ["behind", "cards", "over"];
/** A picture may begin so many ms before its moment. */
const EARLY = 4;
/** A step of time is never longer than this, however long nothing was drawn. */
const LONGEST_STEP = 200;

/** What an effect is told for a frame. */
interface Frame {
  t: number;
  dt: number;
  size?: { w: number; h: number };
  cards?: CardSeen[];
  isNew?: boolean;
  events?: Happened[];
}

interface Running {
  script: number;
  layer: Layer;
  guest: Guest;
  marks: Mark[];
  /** What they cost to draw. */
  cost: number;
  /** The answer they were read from. */
  text: string;
  isOther: boolean;
  /** Its frames that had no time or drew too much, and those with something wrong in them. */
  late: Tally;
  odd: Tally;
  /** What it does to the light of the page, and how often that turned. */
  light: Light;
  flashes: Flashes;
  /** What it hasn't heard yet. */
  told: { hasSize: boolean; hasCards: boolean; isNew: boolean };
}

function context(canvas: OffscreenCanvas): OffscreenCanvasRenderingContext2D {
  const made = canvas.getContext("2d");
  if (!made) throw new Error("there is nothing to draw on");
  return made;
}

export class Show {
  readonly #running: Running[] = [];
  readonly #layers = new Map<Layer, OffscreenCanvasRenderingContext2D>();
  readonly #little = new Little();
  /** All of them, and those the cards hide nothing of. */
  readonly #together = new Flashes();
  readonly #above = new Flashes();
  readonly #images = new Map<string, ImageBitmap | undefined>();
  readonly #pace: Pace;
  readonly #spent = new Spent<Running>();
  readonly #pulse: Pulse;
  readonly #say: (say: OfEffects) => void;
  #size: Size = { width: 1, height: 1 };
  #colors: Colors = () => undefined;
  #cards: CardTold[] = [];
  #events: { at: number; event: Happened }[] = [];
  #isHidden = false;
  #least = 0;
  #isDirty = true;
  #t = 0;
  #last = now();
  #moved = Number.NEGATIVE_INFINITY;
  /** When the next frame is to begin. */
  #due = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** `pulse` is told whose turn it is, and `say` what becomes of them. */
  constructor(
    quickjs: QuickJSWASMModule,
    { scripts, canvases, level, options, scene }: Start,
    { pulse, say }: { pulse: Pulse; say: (say: OfEffects) => void },
  ) {
    [this.#pulse, this.#say, this.#pace] = [pulse, say, new Pace(level)];
    for (const layer of LAYERS) {
      const canvas = canvases[layer];
      if (canvas) this.#layers.set(layer, context(canvas));
    }
    this.#take(scene);
    for (const [i, { layer, source }] of scripts.entries()) {
      pulse.turn(i);
      try {
        const given = { level, options, seed: i + 1, most: MOST_MARKS };
        const guest = new Guest(quickjs, source, { kit: KIT, given });
        this.#running.push(this.#begun(i, layer, guest));
      } catch (error) {
        const { message: why, isBroken } = error as Fault;
        // That it had no time can be the PC's doing.
        say({ is: why === TOO_SLOW ? "rests" : "stopped", script: i, why });
        if (isBroken) {
          pulse.broke();
          return;
        }
      }
    }
    pulse.turn();
    this.#go();
  }

  /** It does nothing until it hears something. */
  get isIdle() {
    return this.#isHidden || this.#running.length === 0;
  }

  close() {
    clearTimeout(this.#timer);
    for (const { guest } of this.#running.splice(0)) guest.close();
  }

  /** The page itself has too much to do: values and touch come first. */
  slower = () => this.#pace.slower(now());

  #begun = (script: number, layer: Layer, guest: Guest): Running => ({
    script,
    layer,
    guest,
    marks: [],
    cost: 0,
    text: "",
    isOther: false,
    late: new Tally(),
    odd: new Tally(),
    light: new Float32Array(0),
    flashes: new Flashes(),
    told: { hasSize: false, hasCards: false, isNew: false },
  });

  hear(scene: Scene) {
    const was = this.#isHidden;
    this.#take(scene);
    if (was !== this.#isHidden) this.#go();
  }

  image(name: string, image: ImageBitmap | undefined) {
    this.#images.set(name, image);
    this.#isDirty = true;
  }

  #take({ size, palette, cards, isNew, events, moment, isHidden, least }: Scene) {
    if (size) {
      this.#size = size;
      // Another size is an empty canvas as well.
      for (const { canvas } of this.#layers.values())
        [canvas.width, canvas.height] = [size.width, size.height].map((px) => Math.round(px * size.scale));
      this.#little.size(size);
      this.#isDirty = true;
    }
    if (palette) this.#colors = colorsOf(palette);
    if (cards) this.#cards = cards;
    if (isNew) this.#events = [];
    for (const event of events ?? [])
      this.#events.push({ at: this.#t + (event.name === "arrive" ? (event.after ?? 0) : 0), event });
    if (moment) this.#count(moment);
    this.#isHidden = isHidden ?? this.#isHidden;
    this.#least = least ?? this.#least;
    for (const one of this.#running) {
      if (size) one.told.hasSize = false;
      if (cards) one.told.hasCards = false;
      if (isNew) one.told.isNew = true;
      // The same answer means other colours, other corners and another share of the page now.
      if (size || palette || cards) one.text = "";
    }
  }

  /** What the page draws by itself counts with what is drawn here. */
  #count({ at, turns }: Moment) {
    const parts = [...this.#little.under(at)];
    for (const flashes of this.#allFlashes()) flashes.also(parts, turns, now());
  }
  #allFlashes = () => [this.#together, this.#above, ...this.#running.map((one) => one.flashes)];

  #go() {
    clearTimeout(this.#timer);
    if (this.isIdle) return;
    this.#last = this.#due = now();
    this.#spent.begin(this.#last);
    this.#timer = setTimeout(this.#frame, 0);
  }

  /** Everything that is done for an effect is done in here: so it is known who takes the time. */
  #for(one: Running, run: () => void) {
    this.#pulse.turn(one.script);
    const start = now();
    run();
    if (this.#running.includes(one)) this.#spent.addFor(one, now() - start);
  }

  #frame = () => {
    if (this.#isHidden) return;
    const start = now();
    const dt = Math.min(Math.round(start - this.#last), LONGEST_STEP);
    this.#last = start;
    this.#t += dt;
    const events = this.#happened();
    if (start - this.#moved >= MOVED) {
      this.#moved = start;
      this.#little.move();
      for (const flashes of this.#allFlashes()) flashes.moved();
    }
    for (const one of [...this.#running])
      this.#for(one, () => {
        this.#run(one, dt, events);
        if (this.#running.includes(one)) this.#look(one, start);
      });
    this.#lookAtAll(start);
    const drawing = this.#show();
    this.#pulse.turn();
    const end = now();
    this.#spent.add(end - start, drawing, start - this.#due);
    this.#judge(end);
    if (this.#running.length === 0) return this.#pulse.settle();
    let wait = Math.max(this.#pace.every - (end - start), 1);
    if (this.#least > 0) wait = Math.max(wait - EARLY + untilNext(this.#least, end + wait - EARLY), 1);
    this.#due = end + wait;
    this.#timer = setTimeout(this.#frame, wait);
  };

  #happened(): Happened[] {
    const due = this.#events.filter(({ at }) => at <= this.#t);
    if (due.length > 0) this.#events = this.#events.filter(({ at }) => at > this.#t);
    return due.map(({ event }) => event);
  }

  #run(one: Running, dt: number, events: Happened[]) {
    const { told } = one;
    const { width: w, height: h } = this.#size;
    const frame: Frame = {
      t: this.#t,
      dt,
      size: told.hasSize ? undefined : { w, h },
      cards: told.hasCards ? undefined : this.#cards.map(({ round: _, ...card }) => card),
      isNew: told.isNew || undefined,
      events: events.length > 0 ? events : undefined,
    };
    const answer = one.guest.step(frame, SCRIPT_MS * this.#pace.room);
    if (answer.isBroken) {
      this.#say({ is: "stopped", script: one.script, why: String(answer.fault) });
      return this.#pulse.broke();
    }
    if (answer.fault) return this.#stop(one, answer.fault);
    // One that had no time may not have heard it, and is told again.
    if (answer.text !== undefined) one.told = { hasSize: true, hasCards: true, isNew: false };
    let [isOver, isWrong] = [answer.isOver, false];
    if (answer.text !== undefined && answer.text !== one.text) {
      const read = readMarks(answer.text, { colors: this.#colors, cards: this.#cards, size: this.#size });
      [isOver, isWrong] = [read.isOver, read.isWrong];
      one.text = isOver || isWrong ? "" : answer.text;
      one.isOther = read.marks.length > 0 || one.marks.length > 0;
      [one.marks, one.cost] = [read.marks, read.cost];
    }
    if (one.odd.add(isWrong)) return this.#stop(one, "it draws what isn't a drawing");
    if (!one.late.add(isOver)) return;
    // More time helps one that has too little of it, and not one that draws too much.
    const isLate = answer.text === undefined && this.#pace.slower(now());
    // That it has too little can be the PC's doing as well.
    if (!isLate)
      return answer.text === undefined ? this.#stop(one, TOO_SLOW, "rests") : this.#stop(one, "it draws too much");
    for (const { late } of this.#running) late.clear();
  }

  /** Looks at what one effect draws. When nothing of it is another, no light is. */
  #look(one: Running, at: number) {
    if (!one.isOther && !this.#isDirty) return;
    one.light = this.#little.lightOf(one.marks, this.#picture);
    if (one.flashes.see(one.light, at) > FLASH_SHARE) this.#stop(one, FLASHES);
  }

  /** None of them flashes alone, but two can do it together. */
  #lookAtAll(at: number) {
    if (!this.#running.some((one) => one.isOther)) return;
    const inOrder = LAYERS.flatMap((layer) => this.#running.filter((one) => one.layer === layer));
    const above = inOrder.filter(({ layer }) => layer !== "behind");
    // One behind the cards can make up for what flashes over them, but not where a card is.
    for (const [effects, flashes] of [
      [inOrder, this.#together],
      [above.length < inOrder.length ? above : [], this.#above],
    ] as const) {
      if (effects.length < 2 || flashes.see(stacked(effects.map(({ light }) => light)), at) <= FLASH_SHARE) continue;
      // Only where it flashes: one that is busy all over the page does no harm elsewhere.
      const parts = flashes.over(at);
      const [worst] = effects.toSorted((a, b) => b.flashes.turned(parts, at) - a.flashes.turned(parts, at));
      return this.#stop(worst, FLASHES);
    }
  }

  /** Gives how many milliseconds the browser will take for it, about. */
  #show(): number {
    let drawing = 0;
    for (const [layer, on] of this.#layers) {
      const effects = this.#running.filter((one) => one.layer === layer);
      if (!this.#isDirty && !effects.some((one) => one.isOther)) continue;
      const { width, height } = on.canvas;
      on.clearRect(0, 0, width, height);
      const [scale, larger] = [width / this.#size.width, Math.max((width * height) / COST_PIXELS, 1)];
      for (const one of effects) {
        this.#for(one, () => draw(on, one.marks, scale, this.#picture));
        const ms = one.cost * COST_MS * larger;
        this.#spent.addFor(one, ms);
        drawing += ms;
      }
    }
    this.#isDirty = false;
    for (const one of this.#running) one.isOther = false;
    return drawing;
  }

  /** Too much for this PC: there are fewer frames, and when there are few already the one that takes the most time rests. */
  #judge(at: number) {
    const judged = this.#spent.judge(at);
    if (!judged) return;
    if (!judged.isOver) this.#pace.well(at);
    else if (!this.#pace.slower(at) && judged.isOwn && judged.most)
      this.#stop(judged.most, "it used the most time when effects exceeded their limit", "rests");
  }

  #stop(one: Running, why: string, is: "stopped" | "rests" = "stopped") {
    const at = this.#running.indexOf(one);
    if (at < 0) return;
    this.#running.splice(at, 1);
    one.guest.close();
    this.#isDirty = true;
    // What it did is not to be laid on the others.
    this.#together.forget();
    this.#above.forget();
    this.#spent.forget(now());
    // One that rests was too much at the slowest pace: the others begin from there.
    if (is === "stopped") this.#pace.again();
    this.#say({ is, script: one.script, why });
  }

  /** One of the theme's pictures. The first time somebody wants one, it is asked for. */
  #picture = (name: string) => {
    if (!this.#images.has(name) && this.#images.size < MOST_IMAGES) {
      this.#images.set(name, undefined);
      this.#say({ is: "image", name });
    }
    return this.#images.get(name);
  };
}
const FLASHES = "it exceeded the flashing limit";
