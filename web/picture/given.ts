// What the command `sidegrid picture` gives this page, and what the page tells it. There is no server and nobody to ask: everything it draws
// is in the page itself, and what it has to say goes to the console, where the command reads it. The tests give none of this.
import type { Source, ThemeAsked } from "../engine/source";
import type { Screen, Source as SourceFile, ThemeChoice, Widget, WireTheme } from "../formats/types";
import type { Sample } from "./samples";

/** One of the pictures that are drawn beside and below each other. */
export interface Frame {
  title: string;
  width: number;
  height: number;
  sample: Sample;
  /** With the effects of the theme. */
  effects?: boolean;
  /** Left out: that of the screen. */
  theme?: ThemeChoice;
  /** The widget that is on it, by name; or a screen with the page of it; or neither: the page with every element. */
  widget?: string;
  /** Those of the widget, where they aren't its defaults. */
  settings?: Record<string, unknown>;
  screen?: Screen;
  page?: string;
  /** The details of the widget are open. */
  open?: boolean;
}

/** One widget at many sizes, once for each of its presets. Nothing of it is a picture. */
export interface Sweep {
  widget: string;
  theme: ThemeChoice;
  presets: { title: string; settings: Record<string, unknown> }[];
  widths: number[];
  heights: number[];
  /** The size the widget usually has. */
  usual: [width: number, height: number];
}

export interface Given {
  rows: Frame[][];
  widgets: Record<string, Widget>;
  /** The view.js of those that have one. */
  scripts: Record<string, string>;
  sources: SourceFile[];
  /** What the plugins give for their saved answers, by the name of the value. It is on the pictures with the usual values. */
  examples: Record<string, unknown>;
  /** Those that come with Sidegrid, each file as it is written, when that is what is drawn. */
  own: string[];
  /** By name, each by its palettes. */
  themes: Record<string, Record<string, WireTheme>>;
  /** Those with options, as a screen asks for them. */
  chosen: { asked: ThemeAsked; theme: WireTheme }[];
  /** Fonts and pictures as `data:` addresses: of a theme as `<theme>/fonts/<file>`, and else as they are named. */
  files: Record<string, string>;
  /** The theme that this is about. */
  about?: string;
  sweep?: Sweep;
}

const node = document.getElementById("given");
export const given: Given | undefined = node ? JSON.parse(node.textContent ?? "") : undefined;
node?.remove();

export async function fileOf(name: string): Promise<Blob | undefined> {
  const address = given && Object.hasOwn(given.files, name) ? given.files[name] : undefined;
  return address === undefined ? undefined : (await fetch(address)).blob();
}

/** The theme as a screen asks for it, when it has options. */
export const chosenOf = ({ use, palette, options }: ThemeAsked): ReturnType<Source["theme"]> | undefined => {
  const as = (one: ThemeAsked) => JSON.stringify([one.use, one.palette, one.options]);
  const found = given?.chosen.find(({ asked }) => as(asked) === as({ use, palette, options }));
  return found && Promise.resolve(found.theme);
};

const write = (kind: "at" | "said", what: string) => console.info(`picture-${kind} ${encodeURIComponent(what)}`);
/** What is being done now: when nothing comes after it, that is what hangs. */
export const at = (what: string) => given && write("at", what);

/** How often it is said that something still goes on, and until when, in ms. */
const [AGAIN, GOES_ON] = [5000, 120_000];
/** For something that takes a frame after the other: says it again while those come, so a busy PC isn't taken for one that hangs. */
export function goesOn(what: string): () => void {
  const from = performance.now();
  let last = from;
  return () => {
    const now = performance.now();
    if (now - last < AGAIN || now - from > GOES_ON) return;
    last = now;
    at(what);
  };
}

/** What the effects of a theme and the theme itself said while they were drawn. */
export const heard: string[] = [];

/** Has the browser wait with its picture until this is done, and tells the command what came of it. */
export function tell(done: Promise<unknown>) {
  // A page isn't loaded while a frame in it is still written.
  const frame = document.createElement("iframe");
  frame.hidden = true;
  document.body.append(frame);
  frame.contentDocument?.open();
  const end = (said: object) => {
    write("said", JSON.stringify(said));
    // `sidegrid preview` has the page in a frame. Nothing of it is a secret: all values are made up.
    if (parent !== window) parent.postMessage({ said: JSON.stringify({ ...said, heard }) }, "*");
    frame.contentDocument?.close();
  };
  done.then(
    (problems) => end({ problems }),
    (error) => end({ failed: String(error) }),
  );
}

/** The worker of the effects is in the page too, since there is nowhere to load it from. */
function takeWorker() {
  const code = document.getElementById("worker");
  if (!code) return;
  const address = URL.createObjectURL(new Blob([code.textContent ?? ""], { type: "text/javascript" }));
  code.remove();
  const Real = globalThis.Worker;
  globalThis.Worker = class extends Real {
    constructor() {
      super(address);
    }
  };
}

if (given) {
  takeWorker();
  const say = console.info;
  console.info = (...all: unknown[]) => {
    const line = String(all[0]);
    if (!line.startsWith("picture-")) heard.push(line);
    say(...all);
  };
}
