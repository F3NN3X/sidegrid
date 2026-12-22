// Runs the effects of a page and draws them. It keeps its own time, so the page has nothing to do for a frame: it only says what is on it
// when that is something else. Each effect is in a closed room of its own (guest.ts), what it hands out is read as a stranger's
// (marks.ts), and what is drawn is looked at in little before anybody sees it (little.ts): one that makes the page flash is over.
//
// The server sends this file with rules of its own: it may reach nobody, and nothing but it runs here.
import variant from "@jitl/quickjs-wasmfile-release-sync";
import { newQuickJSWASMModuleFromVariant, newVariant, type QuickJSWASMModule } from "quickjs-emscripten-core";
import { draw } from "./draw";
import { type Light, stacked } from "./flash";
import { Guest, TOO_SLOW } from "./guest";
import { BEAT, COST_MS, COST_PIXELS, MOST_IMAGES, MOVED, SCRIPT_MS } from "./limits";
import { Little } from "./little";
import { type Colors, colorsOf, type Mark, readMarks } from "./marks";
import type { CardTold, FromWorker, Happened, Layer, Moment, Scene, Size, ToWorker } from "./messages";
import { Pace, Spent, Tally } from "./pace";
import { FLASH_SHARE, Flashes } from "./turns.js";

const post = (message: FromWorker, given: Transferable[] = []) =>
  (self as unknown as { postMessage(message: FromWorker, given: Transferable[]): void }).postMessage(message, given);
const now = () => performance.now();

const LAYERS: Layer[] = ["behind", "cards", "over"];
/** A step of time is never longer than this, however long nothing was drawn. */
const LONGEST_STEP = 200;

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

class Show {
  readonly #running: Running[] = [];
  readonly #layers = new Map<Layer, OffscreenCanvasRenderingContext2D>();
  readonly #little = new Little();
  /** All of them, and those the cards hide nothing of. */
  readonly #together = new Flashes();
  readonly #above = new Flashes();
  readonly #images = new Map<string, ImageBitmap | undefined>();
  readonly #pace: Pace;
  readonly #spent = new Spent<Running>();
  readonly #isWatched: boolean;
  #size: Size = { width: 1, height: 1 };
  #colors: Colors = () => undefined;
  #cards: CardTold[] = [];
  #events: { at: number; event: Happened }[] = [];
  #isHidden = false;
  #isDirty = true;
  #t = 0;
  #last = now();
  #beat = Number.NEGATIVE_INFINITY;
  #moved = Number.NEGATIVE_INFINITY;
  /** When the next frame is to begin. */
  #due = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(quickjs: QuickJSWASMModule, { scripts, canvases, level, options, scene, isWatched }: Start) {
    this.#pace = new Pace(level);
    this.#isWatched = isWatched;
    for (const layer of LAYERS) {
      const canvas = canvases[layer];
      if (canvas) this.#layers.set(layer, context(canvas));
    }
    this.#take(scene);
    for (const [i, { layer, source }] of scripts.entries()) {
      this.#turn(i);
      try {
        const guest = new Guest(quickjs, source, { level, options, seed: i + 1 });
        this.#running.push(this.#begun(i, layer, guest));
      } catch (error) {
        const why = (error as Error).message;
        // That it had no time can be the PC's doing.
        post({ is: why === TOO_SLOW ? "rests" : "stopped", script: i, why });
      }
    }
    this.#turn();
    this.#go();
  }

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
    if (scene.isBehind) this.#pace.slower(now());
    if (was !== this.#isHidden) this.#go();
  }

  image(name: string, image: ImageBitmap | undefined) {
    this.#images.set(name, image);
    this.#isDirty = true;
  }

  #take({ size, palette, cards, isNew, events, moment, isHidden }: Scene) {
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
    // Only from in here: one that is stuck before it hears that nobody looks is still waited for.
    if (this.#isHidden) return post({ is: "asleep" });
    this.#beat = Number.NEGATIVE_INFINITY;
    this.#last = this.#due = now();
    this.#spent.begin(this.#last);
    this.#timer = setTimeout(this.#frame, 0);
  }

  /** Gives a sign of life when one is due, and says whose turn it is when somebody wants to know. */
  #turn(script?: number) {
    if (this.#isWatched) post({ is: "turn", script });
    const at = now();
    if (at - this.#beat < BEAT) return;
    this.#beat = at;
    post({ is: "beat", at: performance.timeOrigin + at });
  }

  /** Everything that is done for an effect is done in here: so it is known who takes the time. */
  #for(one: Running, run: () => void) {
    this.#turn(one.script);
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
    this.#turn();
    const end = now();
    this.#spent.add(end - start, drawing, start - this.#due);
    this.#judge(end);
    if (this.#running.length === 0) return;
    const wait = Math.max(this.#pace.every - (end - start), 1);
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
    const answer = one.guest.frame(
      {
        t: this.#t,
        dt,
        size: told.hasSize ? undefined : { w, h },
        cards: told.hasCards ? undefined : this.#cards.map(({ round: _, ...card }) => card),
        isNew: told.isNew || undefined,
        events: events.length > 0 ? events : undefined,
      },
      SCRIPT_MS * this.#pace.room,
    );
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
      this.#stop(judged.most, "the effects take too much time, and it the most", "rests");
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
    post({ is, script: one.script, why });
  }

  /** One of the theme's pictures. The first time somebody wants one, it is asked for. */
  #picture = (name: string) => {
    if (!this.#images.has(name) && this.#images.size < MOST_IMAGES) {
      this.#images.set(name, undefined);
      post({ is: "image", name });
    }
    return this.#images.get(name);
  };
}
const FLASHES = "it flashes more than people can bear";

type Start = Extract<ToWorker, { is: "start" }>;
let show: Show | undefined;
/** What was said before it had begun. */
let early: Scene[] = [];

async function start(given: Start) {
  const quickjs = await newQuickJSWASMModuleFromVariant(newVariant(variant, { wasmBinary: given.wasm }));
  post({ is: "awake" });
  show = new Show(quickjs, given);
  for (const scene of early) show.hear(scene);
  early = [];
}

self.onmessage = ({ data }: MessageEvent<ToWorker>) => {
  if (data.is === "start") start(data).catch((error) => post({ is: "failed", why: String(error) }));
  else if (data.is === "image") show?.image(data.name, data.image);
  else if (show) show.hear(data);
  else early.push(data);
};
