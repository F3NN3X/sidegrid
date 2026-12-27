// The page rests: the window it is in lies wholly under others, and nobody sees it move. Unlike a page that is hidden it stays drawn, so
// Windows' small pictures of the window and whoever shares it have the last picture. For everything that asks, the page is hidden then: that
// stops what draws by itself and what is asked again and again. What moves without asking is held here.
import { rootsIn } from "./frames.ts";

let isAtRest = false;
export const isResting = () => isAtRest;

const heard = new Set<() => void>();
/** Calls it when the page goes on after a rest. */
export function onGoesOn(call: () => void): () => void {
  heard.add(call);
  return () => heard.delete(call);
}

/** Frames that were asked for meanwhile, by numbers below 0. When the page goes on each has the browser's own number. */
const frames = new Map<number, FrameRequestCallback | number>();
let last = 0;
let holds = false;
const real = { ask: globalThis.requestAnimationFrame, cancel: globalThis.cancelAnimationFrame };

function holdFrames() {
  holds = true;
  globalThis.requestAnimationFrame = (run) => {
    if (!isAtRest) return real.ask.call(globalThis, run);
    frames.set(--last, run);
    return last;
  };
  globalThis.cancelAnimationFrame = (id) => {
    const of = id < 0 ? frames.get(id) : id;
    frames.delete(id);
    if (typeof of === "number") real.cancel.call(globalThis, of);
  };
}

function giveFrames() {
  for (const [id, run] of frames)
    if (typeof run === "function")
      frames.set(
        id,
        real.ask.call(globalThis, (now) => {
          frames.delete(id);
          run(now);
        }),
      );
}

/** Not by the animations themselves: one that was paused by itself doesn't listen to its style any more. */
let still: CSSStyleSheet | undefined;
let stilled: (Document | ShadowRoot)[] = [];
let films: HTMLMediaElement[] = [];

function stand() {
  still ??= new CSSStyleSheet();
  still.replaceSync(":host, *, ::before, ::after { animation-play-state: paused !important; }");
  stilled = [document, ...rootsIn(document)];
  for (const root of stilled) root.adoptedStyleSheets = [...root.adoptedStyleSheets, still];
  films = stilled.flatMap((root) => [...root.querySelectorAll("video")]).filter((film) => !film.paused);
  for (const film of films) film.pause();
}

function goOn() {
  for (const root of stilled) root.adoptedStyleSheets = root.adoptedStyleSheets.filter((one) => one !== still);
  for (const film of films) if (film.isConnected) film.play().catch(() => {});
  [stilled, films] = [[], []];
}

/** Has the page rest, or go on. */
export function rest(is: boolean) {
  if (is === isAtRest) return;
  if (!holds) holdFrames();
  isAtRest = is;
  if (is) {
    // The page's own word goes before the browser's, until it is taken away.
    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
    stand();
  } else {
    Reflect.deleteProperty(document, "hidden");
    Reflect.deleteProperty(document, "visibilityState");
    goOn();
    giveFrames();
  }
  document.dispatchEvent(new Event("visibilitychange"));
  if (!is) for (const call of [...heard]) call();
}
