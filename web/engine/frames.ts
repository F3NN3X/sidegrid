// How many pictures a second a display draws at most. No browser has a limit for that, so all that moves by itself asks here: what draws
// asks when its next one is due, and the browser's own animations go in as many steps. The steps of all of them are at the same moments, or
// two that take turns would make twice as many pictures.

/** Milliseconds from one picture to the next. 0: as often as the display shows one. */
let every = 0;
/** What was asked for, in pictures a second. 0: no limit. */
let most = 0;
/** Milliseconds from one picture of the monitor to the next. Until that is known it is what most have. */
let pace = 1000 / 60;
let looked = Number.NEGATIVE_INFINITY;
/** So many pictures tell how fast the monitor is, and after so many ms that is looked at again: a window can go to another one. */
const [LOOKS, AGAIN] = [13, 60_000];

/** What `every` is. On a monitor that is hardly faster than the limit nothing is held back: its pictures would only come late. */
export const everyOf = (fps: number, pace: number) => (fps > 0 && 1000 / pace > fps * 1.05 ? 1000 / fps : 0);

/** How far the times of pictures are apart. Some are late, so it is the one in the middle. */
export function paceOf(times: number[]): number {
  const apart = times.slice(1).map((at, i) => at - times[i]);
  return apart.sort((a, b) => a - b)[Math.floor(apart.length / 2)];
}

/** Something moves, so pictures come now: looks at how fast. */
function look() {
  const now = performance.now();
  if (most === 0 || now - looked < AGAIN) return;
  looked = now;
  const times: number[] = [];
  const came = (at: number) => {
    if (times.push(at) < LOOKS) return void requestAnimationFrame(came);
    pace = paceOf(times);
    apply();
  };
  requestAnimationFrame(came);
}

const heard = new Set<() => void>();
export const frameTime = () => every;

/** Milliseconds a gauge takes to glide: as the sheets have it. */
const GLIDE = 400;

/** How long it is until the next moment at which there may be a picture. They are the same in a worker, whose own clock began later. */
export const untilNext = (of: number, now = performance.now()) => of - ((performance.timeOrigin + now) % of);

/** Calls it for the next picture there may be. Gives how to call it off. */
export function nextFrame(run: () => void): () => void {
  look();
  let frame = 0;
  const ask = () => {
    frame = requestAnimationFrame(run);
  };
  // A timer that comes a hair early would be there twice for one moment.
  const timer = every > 0 ? setTimeout(ask, Math.ceil(untilNext(every))) : undefined;
  if (timer === undefined) ask();
  return () => {
    clearTimeout(timer);
    cancelAnimationFrame(frame);
  };
}

/** How far `ease` is after this share of the time. */
function eased(share: number): number {
  const curve = (a: number, b: number, at: number) => 3 * (1 - at) ** 2 * at * a + 3 * (1 - at) * at ** 2 * b + at ** 3;
  let [low, high] = [0, 1];
  for (let i = 0; i < 20; i++) {
    const middle = (low + high) / 2;
    if (curve(0.25, 0.25, middle) < share) low = middle;
    else high = middle;
  }
  return curve(0.1, 1, low);
}

/** `ease` in so many steps, as CSS. */
function easeIn(count: number): string {
  if (count < 2) return "steps(1, jump-start)";
  const at = (i: number) => `${((i / count) * 100).toFixed(2)}%`;
  const steps = Array.from({ length: count }, (_, i) => `${eased((i + 1) / count).toFixed(4)} ${at(i)} ${at(i + 1)}`);
  return `linear(${steps.join(", ")})`;
}

/** A second has 30 pictures of 33.333 ms, and not 29. */
const stepsIn = (ms: number) => Math.max(Math.floor(ms / every + 0.001), 1);

/** Has an animation go in as many steps as its round has pictures, or evenly. Whether it could. */
function count(animation: Animation): boolean {
  const { effect } = animation;
  const { duration } = effect?.getTiming() ?? {};
  if (!effect || typeof duration !== "number" || duration <= 0 || animation instanceof CSSTransition) return false;
  effect.updateTiming({ easing: every > 0 ? `steps(${stepsIn(duration)})` : "linear" });
  return true;
}

/** Has an animation go in steps, or evenly again. How it speeds up and slows down is in its keyframes, and stays. */
export function inSteps(animation: Animation) {
  look();
  const { effect, startTime } = animation;
  if (!count(animation) || every === 0 || typeof startTime !== "number") return;
  if (effect?.getTiming().iterations === Number.POSITIVE_INFINITY)
    animation.startTime = startTime - (every - untilNext(every, startTime));
}

/** Has one that goes in steps take them when there may be a picture, as all else does. */
export function onTime(animation: Animation) {
  const now = performance.now();
  if (every > 0) animation.startTime = now - (every - untilNext(every, now));
}

const others = new Set<HTMLElement>();
/** Says how long a round of what turns or pulses in this node takes. It can be another one while that goes on: its steps are counted again. */
export function setRound(node: HTMLElement, round: string) {
  if (node.style.getPropertyValue("--round") === round) return;
  node.style.setProperty("--round", round);
  if (every === 0) return;
  // All that are written now together: to look at an animation, the browser works out the styles.
  if (others.size === 0)
    queueMicrotask(() => {
      const nodes = [...others];
      others.clear();
      for (const one of nodes.flatMap((node) => node.getAnimations({ subtree: true }))) count(one);
    });
  others.add(node);
}

/** From now on what begins to move in this root keeps to the limit. An animation says so only in its own root. */
export function keepsPace(root: ShadowRoot) {
  root.addEventListener("animationstart", began);
  root.addEventListener("transitionrun", look);
}
function began({ target }: Event) {
  look();
  if (every > 0) for (const one of (target as Element).getAnimations()) inSteps(one);
}

export function* rootsIn(root: Document | ShadowRoot): Generator<ShadowRoot> {
  for (const { shadowRoot } of root.querySelectorAll("*")) {
    if (!shadowRoot) continue;
    yield shadowRoot;
    yield* rootsIn(shadowRoot);
  }
}

/** For all of this page, from now on, where the monitor is faster than that. */
export function atMost(fps: number) {
  most = fps;
  apply();
}

function apply() {
  const next = everyOf(most, pace);
  if (next === every) return;
  every = next;
  const { style } = document.documentElement;
  for (const [name, how] of [
    ["--glides", () => easeIn(stepsIn(GLIDE))],
    ["--flows", () => `steps(${stepsIn(1000)})`],
  ] as const)
    if (every > 0) style.setProperty(name, how());
    else style.removeProperty(name);
  for (const root of rootsIn(document)) for (const one of root.getAnimations()) inSteps(one);
  for (const hear of heard) hear();
}

/** Calls it when the limit is another one. */
export function onFrames(hear: () => void, signal: AbortSignal) {
  heard.add(hear);
  signal.addEventListener("abort", () => heard.delete(hear), { once: true });
}
