// Pictures, from the bytes that came for them. They are only ever shown as pictures: nothing in one runs, none asks for anything, and one
// that isn't a theme's stands still.
import type { Source } from "../source";
import type { Look, Readers } from "../values/readers";

export interface Held {
  /** An address in this page alone. */
  url: string;
  /** How many px it was made of. */
  pixels: number;
  /** Lets go of the bytes. */
  leave: () => void;
}

/** The value a picture's name follows, such as {media.cover} or {media.cover}.png: the ending only says what kind of file it is. */
export const valueIn = (name: string): string | undefined => /^[^{}]*\{([^{}\s]+)\}[^{}]*$/.exec(name)?.[1];

/** The widest a picture is when it is made again, in px, and how wide one that is only lines is made. */
const [WIDEST, DRAWN] = [4096, 1024];
/** What a PNG can have before its picture: more is no picture anybody made. */
const MOST_CHUNKS = 200;

/** Whether something in it can move: every kind but a JPEG, and a PNG or a WebP with one picture in it. */
async function canMove(blob: Blob): Promise<boolean> {
  const read = async (from: number, count: number) => new DataView(await blob.slice(from, from + count).arrayBuffer());
  const word = (view: DataView, at: number) =>
    at + 4 <= view.byteLength ? String.fromCharCode(...[0, 1, 2, 3].map((i) => view.getUint8(at + i))) : "";
  const head = await read(0, 24);
  if (head.byteLength > 2 && head.getUint8(0) === 0xff && head.getUint8(1) === 0xd8) return false;
  if (word(head, 0) === "RIFF" && word(head, 8) === "WEBP")
    return word(head, 12) === "VP8X" && head.byteLength > 20 && (head.getUint8(20) & 2) !== 0;
  if (word(head, 0) !== "\x89PNG") return true;
  let at = 8;
  for (let i = 0; i < MOST_CHUNKS; i++) {
    const chunk = await read(at, 8);
    if (chunk.byteLength < 8 || word(chunk, 4) === "IDAT") return false;
    if (word(chunk, 4) === "acTL") return true;
    at += chunk.getUint32(0) + 12;
  }
  return true;
}

interface Way {
  /** How strong it is, from 0 to 1. */
  alpha?: number;
  /** The checker has seen that nothing in it moves. */
  isChecked?: boolean;
}

/** A blob as a picture. Undefined when it is none. */
export async function held(
  blob: Blob | undefined,
  { alpha = 1, isChecked = false }: Way = {},
): Promise<Held | undefined> {
  if (!blob) return undefined;
  const url = URL.createObjectURL(blob);
  const leave = () => URL.revokeObjectURL(url);
  const picture = new Image();
  picture.src = url;
  try {
    await picture.decode();
    const pixels = picture.naturalWidth * picture.naturalHeight;
    if (alpha >= 1 && (isChecked || !(await canMove(blob)))) return { url, pixels, leave };
    // Drawn once it is its first picture, and a background has no way to make one of its layers weaker.
    const again = await drawnAgain(picture, alpha, blob.type.startsWith("image/svg"));
    leave();
    return await held(again, { isChecked: true });
  } catch {
    leave();
    return undefined;
  }
}

async function drawnAgain(picture: HTMLImageElement, alpha: number, isLines: boolean): Promise<Blob | undefined> {
  const { naturalWidth, naturalHeight } = picture;
  const longest = Math.max(naturalWidth, naturalHeight, 1);
  const scale = isLines ? DRAWN / longest : Math.min(1, WIDEST / longest);
  const [width, height] = [naturalWidth, naturalHeight].map((side) => Math.max(Math.round(side * scale), 1));
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d");
  if (!context) return undefined;
  context.globalAlpha = alpha;
  context.drawImage(picture, 0, 0, width, height);
  const made = await canvas.convertToBlob();
  // Its px are let go of now, and not some time.
  canvas.width = 0;
  canvas.height = 0;
  return made;
}

export const asUrl = ({ url }: Held) => `url("${url}")`;

/** Milliseconds until one from the internet is asked for again: when it is there, and when it wasn't. */
const [LATER, SOON] = [3_600_000, 60_000];

/** The picture there is now in one place. The one before stays until another has come. */
export class Shown {
  readonly #source: Source;
  readonly #changed: (now: Held | undefined, isRefused: boolean) => void;
  #asked: string | undefined;
  #now: Held | undefined;
  #stop: AbortController | undefined;
  #again: ReturnType<typeof setTimeout> | undefined;

  /** `changed`: with none there, whether that is because the one that was asked for didn't come or is no picture. */
  constructor(source: Source, changed: (now: Held | undefined, isRefused: boolean) => void) {
    [this.#source, this.#changed] = [source, changed];
  }

  /** Has it show the one of this name, or none. Nobody waits for another any more. */
  show(name: string | undefined) {
    if (name === this.#asked) return;
    this.#asked = name;
    this.#stop?.abort();
    this.#stop = undefined;
    clearTimeout(this.#again);
    if (!name) return this.#put(undefined);
    this.#stop = new AbortController();
    void this.#ask(name, this.#stop.signal, true);
  }

  async #ask(name: string, stop: AbortSignal, isFirst: boolean) {
    const next = await this.#source
      .file(name, stop)
      .then((file) => held(file))
      .catch(() => undefined);
    if (stop.aborted) return next?.leave();
    // One that is there stays when the internet is gone.
    if (next || isFirst) this.#put(next, next === undefined);
    // It can be another one at the same address by now. All others get another name then.
    if (name.startsWith("https://"))
      this.#again = setTimeout(() => void this.#ask(name, stop, false), next ? LATER : SOON);
  }

  /** Has it follow a value, or show the one of this name. Gives how to stop that. */
  follow(name: string | undefined, add: (run: (look: Look) => void) => ReturnType<Readers["add"]>): () => void {
    const inside = name && valueIn(name);
    if (inside)
      return add((look) => {
        const value = look.live(inside);
        this.show(typeof value === "string" ? value : undefined);
      });
    this.show(name);
    return () => {};
  }

  end() {
    this.show(undefined);
  }

  #put(next: Held | undefined, isRefused = false) {
    const before = this.#now;
    this.#now = next;
    this.#changed(next, isRefused);
    before?.leave();
  }
}

export interface Named {
  image: string;
  alpha: number;
}
/** The strengths a picture is made in: each is another picture. */
const STEP = 0.05;
export const keyOf = ({ image, alpha }: Named) => `${image} ${strengthOf(alpha).toFixed(2)}`;
export const strengthOf = (alpha: number) =>
  alpha <= 0 ? 0 : Math.min(Math.max(Math.round(alpha / STEP) * STEP, STEP), 1);

/** The pictures that something of a theme names, each as often as it is shown in another strength. */
export function namedIn(...all: unknown[]): Named[] {
  const found = new Map<string, Named>();
  const look = (one: unknown) => {
    if (typeof one !== "object" || one === null) return;
    const { image, alpha } = one as Record<string, unknown>;
    if (typeof image === "string") {
      const named = { image, alpha: strengthOf(typeof alpha === "number" ? alpha : 1) };
      found.set(keyOf(named), named);
    }
    Object.values(one).forEach(look);
  };
  all.forEach(look);
  return [...found.values()];
}
