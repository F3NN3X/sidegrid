// The page's end of the effects: it gives their scripts to the worker (scripts/scripts.ts), tells them what is on the page, and takes away what
// they drew on when they are over.
import type { WireTheme } from "../../formats/types";
import type { Known } from "../scripts/known";
import type { Owner, Scripts } from "../scripts/scripts";
import { LARGEST_IMAGE } from "./limits";
import type { Layer, Level, OfEffects, Scene, Script } from "./messages";

export interface Given {
  /** The worker of the stage. */
  worker: Scripts;
  /** What these effects are of, by a name that no others have. */
  of: string;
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

/** px of the longer side of a picture that is a drawing. */
const DRAWN = 512;
const MINUTE = 60_000;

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

export class Run implements Owner {
  readonly #given: Given;
  /** Those that aren't to run: they were stopped, or rest. */
  readonly #off = new Set<Script>();
  /** Those the worker has now. */
  #now: Script[] = [];
  #canvases: HTMLCanvasElement[] = [];
  readonly #resting = new Set<ReturnType<typeof setTimeout>>();
  #isHidden = false;

  constructor(given: Given) {
    this.#given = given;
    for (const script of given.scripts) {
      const left = given.known.resting(script.name);
      if (left) this.#leaveOut(script, left.ms);
    }
    this.#join();
  }

  /** Something on the page is another. */
  tell(scene: Scene) {
    this.#isHidden = scene.isHidden ?? this.#isHidden;
    this.#given.worker.tell(this, { effects: { is: "scene", ...scene } });
  }

  close() {
    this.#leave();
    for (const timer of this.#resting) clearTimeout(timer);
    this.#resting.clear();
  }

  /** Takes away what they drew on. */
  #clear() {
    for (const canvas of this.#canvases) canvas.remove();
    this.#canvases = [];
  }
  #leave() {
    this.#given.worker.remove(this);
    this.#clear();
  }

  #isOn = (script: Script) => !this.#off.has(script);
  /** Gives the worker all that are to run. */
  #join() {
    if (this.#given.scripts.some(this.#isOn)) this.#given.worker.add(this);
  }

  begin() {
    this.#clear();
    const { slot, level, options, worker } = this.#given;
    const scripts = this.#given.scripts.filter(this.#isOn);
    this.#now = scripts;
    if (scripts.length === 0) return this.#leave();
    const canvases: Partial<Record<Layer, OffscreenCanvas>> = {};
    for (const { layer } of scripts) {
      if (canvases[layer]) continue;
      const canvas = document.createElement("canvas");
      canvas.dataset.layer = layer;
      // Before it is in the page: there, the browser would lay all of it out for this.
      canvases[layer] = canvas.transferControlToOffscreen();
      slot.append(canvas);
      this.#canvases.push(canvas);
    }
    const scene = { ...this.#given.scene(), isHidden: this.#isHidden };
    worker.tell(this, { effects: { is: "start", scripts, canvases, level, options, scene } }, Object.values(canvases));
  }

  hear(say: OfEffects) {
    if (say.is === "image") void this.#picture(say.name);
    else if (say.is === "stopped") this.stop(say.script, say.why);
    else this.#rest(this.#now[say.script], say.why);
  }

  nameOf = (script: number) => `${this.#given.of} ${this.#now[script]?.name}`;

  stop(at: number, why: string) {
    const script = this.#now[at];
    if (!script || !this.#isOn(script)) return;
    this.#off.add(script);
    this.#given.known.stopped.set(script.name, why);
    this.#given.stopped(script, why);
    this.#left();
  }

  rest(why: string) {
    for (const one of this.#now) this.#rest(one, why);
  }

  failed(why: string) {
    this.#clear();
    this.#given.failed(why);
  }

  #rest(script: Script | undefined, why: string) {
    if (!script || !this.#isOn(script)) return;
    const minutes = this.#given.known.rest(script.name, why);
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
      this.#join();
    }, ms);
    this.#resting.add(timer);
  }

  /** The others go on. Without any there is nothing to draw on. */
  #left() {
    if (!this.#now.some(this.#isOn)) this.#leave();
  }

  async #picture(name: string) {
    const now = this.#now;
    const blob = await this.#given.image(name).catch(() => undefined);
    const image = blob && (await pictureOf(blob).catch(() => undefined));
    if (this.#now === now && image) this.#given.worker.tell(this, { effects: { is: "image", name, image } }, [image]);
    else image?.close();
  }
}
