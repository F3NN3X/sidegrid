// The page's end of the worker. It starts one with the scripts, tells it what is on the page, and ends it when it is silent. Which script
// made it silent isn't known then, so from now on the worker says whose turn it is, and the next time it is.
import wasmAddress from "@jitl/quickjs-wasmfile-release-sync/wasm?url";
import type { WireTheme } from "../../formats/types";
import { LARGEST_IMAGE, LONGEST_REST, PATIENCE, REST, SILENCE, TIMES } from "./limits";
import type { FromWorker, Layer, Level, Scene, Script, ToWorker } from "./messages";
import type { Known } from "./plan";

export interface Given {
  /** Where its canvases go. */
  slot: HTMLElement;
  scripts: Script[];
  level: Level;
  options: WireTheme["options"];
  /** What these scripts did before, on this page. What they do now is written down there too. */
  known: Known;
  /** A picture of the theme, by its name in images/. */
  image: (name: string) => Promise<Blob | undefined>;
  /** Everything there is to say of the page, for a worker that has heard nothing yet. */
  scene: () => Scene;
  /** This one is over, for good. */
  stopped: (script: Script, why: string) => void;
  /** This one is over for so many minutes. */
  rests: (script: Script, why: string, minutes: number) => void;
  /** None of them can run. */
  failed: (why: string) => void;
}

/** Late by so many milliseconds, a sign of life says that the page itself has too much to do. That often within so many of them. */
const [LATE, LATE_TIMES, LATE_OF] = [60, 3, 10];
/** A page that was busy itself looks once more, after what has come meanwhile was read. */
const ONCE_MORE = 100;
/** px of the longer side of a picture that is a drawing. */
const DRAWN = 512;
/** Milliseconds after which a silence doesn't count any more. */
const FORGOTTEN = 3_600_000;
/** So often a script has to be silent in its own turn: a PC that is busy can make any of them so once. */
const GUILTY = 2;
const MINUTE = 60_000;

let isSaid = false;
/** Whether this browser can draw in a worker. It is said once when it can't. */
export function canRun(): boolean {
  const can =
    typeof Worker !== "undefined" &&
    typeof OffscreenCanvas !== "undefined" &&
    typeof WebAssembly !== "undefined" &&
    "transferControlToOffscreen" in HTMLCanvasElement.prototype;
  if (!can && !isSaid) console.info("This browser is too old for the effects of themes, so there are none.");
  isSaid ||= !can;
  return can;
}

/** A picture ready to be drawn, no larger than there is any use for. */
async function pictureOf(blob: Blob): Promise<ImageBitmap> {
  const image = new Image();
  const address = URL.createObjectURL(blob);
  try {
    image.src = address;
    await image.decode();
    const longer = Math.max(image.naturalWidth, image.naturalHeight, 1);
    // A drawing has no size of its own, so it is made large enough for most.
    const scale = blob.type.startsWith("image/svg") ? DRAWN / longer : Math.min(LARGEST_IMAGE / longer, 1);
    const [width, height] = [image.naturalWidth, image.naturalHeight].map((px) => Math.max(Math.round(px * scale), 1));
    // Not createImageBitmap: Chrome makes an empty one of an SVG that says no width, and doesn't tell.
    const canvas = new OffscreenCanvas(width, height);
    canvas.getContext("2d")?.drawImage(image, 0, 0, width, height);
    return canvas.transferToImageBitmap();
  } finally {
    URL.revokeObjectURL(address);
  }
}

export class Run {
  readonly #given: Given;
  /** Those that aren't to run: they were stopped, or rest. */
  readonly #off = new Set<Script>();
  /** Those the worker has now. */
  #now: Script[] = [];
  #worker: Worker | undefined;
  #canvases: HTMLCanvasElement[] = [];
  #watch: ReturnType<typeof setTimeout> | undefined;
  #next: ReturnType<typeof setTimeout> | undefined;
  readonly #resting = new Set<ReturnType<typeof setTimeout>>();
  #isAwake = false;
  #isHidden = false;
  /** Whether the worker says whose turn it is, and whose it is. */
  #isWatched: boolean;
  #turn: Script | undefined;
  /** How often it couldn't begin. */
  #broken = 0;
  /** The least a sign of life has been under way, and how late the last ones were. */
  #way = Number.POSITIVE_INFINITY;
  #late: boolean[] = [];

  constructor(given: Given) {
    this.#given = given;
    this.#isWatched = given.known.silences.length > 0;
    for (const script of given.scripts) {
      const left = (given.known.rests.get(script.name)?.until ?? 0) - performance.now();
      if (left > 0) this.#leaveOut(script, left);
    }
    this.#begin();
  }

  /** Something on the page is another. */
  tell(scene: Scene) {
    if (scene.isHidden !== undefined && scene.isHidden !== this.#isHidden) {
      this.#isHidden = scene.isHidden;
      [this.#way, this.#late] = [Number.POSITIVE_INFINITY, []];
      // One that is to sleep says so. Until then it has to give signs of life: it may be stuck.
      if (this.#isAwake && !this.#isHidden) this.#expect(SILENCE);
    }
    this.#send({ is: "scene", ...scene });
  }

  close() {
    this.#clear();
    for (const timer of this.#resting) clearTimeout(timer);
    this.#resting.clear();
  }

  /** Ends the worker, and takes away what it drew on. */
  #clear() {
    clearTimeout(this.#watch);
    clearTimeout(this.#next);
    this.#worker?.terminate();
    this.#worker = undefined;
    for (const canvas of this.#canvases) canvas.remove();
    this.#canvases = [];
  }

  #send(message: ToWorker, given: Transferable[] = []) {
    this.#worker?.postMessage(message, given);
  }

  /** Starts a worker with all that are to run. */
  #begin() {
    this.#clear();
    const scripts = this.#given.scripts.filter((one) => !this.#off.has(one));
    [this.#now, this.#isAwake, this.#turn] = [scripts, false, undefined];
    [this.#way, this.#late] = [Number.POSITIVE_INFINITY, []];
    if (scripts.length === 0) return;
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module", name: "effects" });
    this.#worker = worker;
    worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
      if (this.#worker === worker) this.#hear(data);
    };
    worker.onerror = (event) => {
      event.preventDefault();
      if (this.#worker === worker) this.#fails(event.message || "the worker can't be loaded");
    };
    this.#expect(PATIENCE);
    void this.#start(worker, scripts);
  }

  async #start(worker: Worker, scripts: Script[]) {
    try {
      // A file of the app's own, which the browser keeps.
      const answer = await fetch(wasmAddress);
      if (!answer.ok) throw new Error(`the server says ${answer.status}`);
      const wasm = await answer.arrayBuffer();
      if (this.#worker !== worker) return;
      const canvases: Partial<Record<Layer, OffscreenCanvas>> = {};
      for (const { layer } of scripts) {
        if (canvases[layer]) continue;
        const canvas = document.createElement("canvas");
        canvas.dataset.layer = layer;
        this.#given.slot.append(canvas);
        this.#canvases.push(canvas);
        canvases[layer] = canvas.transferControlToOffscreen();
      }
      const { level, options } = this.#given;
      const scene = { ...this.#given.scene(), isHidden: this.#isHidden };
      const isWatched = this.#isWatched;
      const start: ToWorker = { is: "start", wasm, scripts, canvases, level, options, scene, isWatched };
      this.#send(start, [wasm, ...Object.values(canvases)]);
    } catch (error) {
      if (this.#worker === worker) this.#fails(String(error));
    }
  }

  #hear(message: FromWorker) {
    if (message.is === "beat") this.#beats(message.at);
    else if (message.is === "turn") {
      this.#turn = message.script === undefined ? undefined : this.#now[message.script];
      this.#expect(SILENCE);
    } else if (message.is === "awake") {
      this.#isAwake = true;
      this.#expect(SILENCE);
    } else if (message.is === "asleep") clearTimeout(this.#watch);
    else if (message.is === "stopped") this.#stop(this.#now[message.script], message.why);
    else if (message.is === "rests") this.#rest(this.#now[message.script], message.why);
    else if (message.is === "image") void this.#picture(message.name);
    else this.#fails(message.why);
  }

  #beats(at: number) {
    this.#expect(SILENCE);
    const way = performance.timeOrigin + performance.now() - at;
    this.#way = Math.min(this.#way, way);
    this.#late.push(way - this.#way > LATE);
    if (this.#late.length > LATE_OF) this.#late.shift();
    if (this.#late.filter(Boolean).length < LATE_TIMES) return;
    // Values and touch come first.
    this.#late = [];
    this.#send({ is: "scene", isBehind: true });
  }

  /** Waits for the next sign of life. */
  #expect(ms: number) {
    clearTimeout(this.#watch);
    this.#watch = setTimeout(() => {
      this.#watch = setTimeout(() => this.#silence(), ONCE_MORE);
    }, ms - ONCE_MORE);
  }

  #silence() {
    if (!this.#isAwake) return this.#fails("the worker doesn't begin");
    const [at, script, { known }] = [performance.now(), this.#turn, this.#given];
    known.silences = [...known.silences.filter((one) => at - one.at < FORGOTTEN), { name: script?.name, at }];
    const times = known.silences.filter(({ name }) => name === script?.name).length;
    // It is ended by then, so all of them begin again.
    this.#isWatched = true;
    if (script && times >= GUILTY) this.#stop(script, "it doesn't answer");
    else if (!script && times > TIMES) {
      known.silences = [];
      for (const one of this.#now) this.#rest(one, "they don't answer, and it isn't known why");
    }
    this.#begin();
  }

  #stop(script: Script | undefined, why: string) {
    if (!script || this.#off.has(script)) return;
    this.#off.add(script);
    this.#given.known.stopped.add(script.name);
    this.#given.stopped(script, why);
    this.#left();
  }

  /** It does no harm, so it is tried again after some minutes, and each time after more. */
  #rest(script: Script | undefined, why: string) {
    if (!script || this.#off.has(script)) return;
    const { rests } = this.#given.known;
    const last = rests.get(script.name);
    const after = (times: number) => Math.min(REST * 2 ** times, LONGEST_REST);
    // One that went well for longer than it rested begins with short rests again.
    const wentWell = last && performance.now() - last.until > after(last.times - 1) * MINUTE;
    const before = wentWell ? 0 : (last?.times ?? 0);
    const minutes = after(before);
    rests.set(script.name, { times: before + 1, until: performance.now() + minutes * MINUTE });
    this.#leaveOut(script, minutes * MINUTE);
    this.#given.rests(script, why, minutes);
    this.#left();
  }

  /** Leaves it out for so many milliseconds. */
  #leaveOut(script: Script, ms: number) {
    this.#off.add(script);
    const timer = setTimeout(() => {
      this.#resting.delete(timer);
      this.#off.delete(script);
      this.#begin();
    }, ms);
    this.#resting.add(timer);
  }

  /** The others go on in the worker there is. Without any it has nothing to do. */
  #left() {
    if (this.#now.every((one) => this.#off.has(one))) this.#clear();
  }

  #fails(why: string) {
    if (++this.#broken >= TIMES) {
      this.close();
      return this.#given.failed(why);
    }
    this.#clear();
    this.#next = setTimeout(() => this.#begin(), 1000 * this.#broken);
  }

  async #picture(name: string) {
    const worker = this.#worker;
    const blob = await this.#given.image(name).catch(() => undefined);
    const image = blob && (await pictureOf(blob).catch(() => undefined));
    if (this.#worker === worker && image) this.#send({ is: "image", name, image }, [image]);
    else image?.close();
  }
}
