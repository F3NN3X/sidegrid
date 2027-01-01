// What blinks in the drawings of a page. An animation of the browser would make each a layer of its own, and a page goes over all its layers
// in every picture it draws: lights on each card would cost more than the values do. So one clock turns them all on and off, only when one
// is due, and between that nothing of them is there to do. While nothing may move, or nobody can see them, there is no clock at all.
interface Light {
  node: WeakRef<Element>;
  /** Milliseconds: how long it is on and off together, and how far ahead of the others. */
  round: number;
  ahead: number;
  since: number;
}

let all: Light[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;
/** Each goes on and off at a whole number of these, in ms, so that many are turned at once: at most five times a second. */
const STEP = 200;
/** The most that blink on a page. What is over that stays on. */
const MOST = 200;
/** Those that are due within so many ms are turned together. One that was only just made isn't on the page yet. */
const [TOGETHER, SOON] = [100, 1000];

/** How far it is in its half of a round, and whether that is the dark one. */
function placeOf({ round, ahead }: Light, now: number): [isDark: boolean, left: number] {
  const at = (now + ahead) % round;
  return [at >= round / 2, round / 2 - (at % (round / 2))];
}

/** The next one up that this fits, also out of the root it is in. */
export function above(node: Element, selector: string): Element | undefined {
  for (let at: Element | undefined = node; at; ) {
    const found = at.closest(selector);
    if (found) return found;
    const root = at.getRootNode();
    at = "host" in root ? (root.host as Element) : undefined;
  }
  return undefined;
}

/** Whether the page it is on moves, and it is there for what its drawing means now: see data-show in drawn.css. */
function goes(node: Element): boolean {
  if (above(node, ".stage")?.matches("[data-calm], [data-dark]")) return false;
  const now = node.closest("[data-now]")?.getAttribute("data-now")?.split(" ") ?? [];
  for (let at = node.closest("[data-show]"); at; at = at.parentElement?.closest("[data-show]") ?? null)
    if (
      !at
        .getAttribute("data-show")
        ?.split(/\s+/)
        .some((word) => now.includes(word))
    )
      return false;
  return true;
}

let less: MediaQueryList | undefined;

function turn() {
  clearTimeout(timer);
  timer = undefined;
  const now = performance.now();
  const isStill = document.hidden || less?.matches === true;
  let [next, going] = [Number.POSITIVE_INFINITY, 0];
  all = all.filter((light) => {
    const node = light.node.deref();
    if (!node || (!node.isConnected && now - light.since > SOON)) return false;
    if (isStill) return true;
    const isOver = going >= MOST;
    if (!isOver && !goes(node)) return true;
    going++;
    // One that is due in a moment is as good as there.
    const [isDark, left] = placeOf(light, now + TOGETHER / 2);
    const isOff = isDark && !isOver;
    if (node.hasAttribute("data-dark") !== isOff) node.toggleAttribute("data-dark", isOff);
    if (!isOver) next = Math.min(next, left + TOGETHER / 2);
    return true;
  });
  if (next < Number.POSITIVE_INFINITY) timer = setTimeout(turn, next);
}

let isAsked = false;
/** Looks again which of them go on and off: after a change of what is shown, or of whether anything may move. */
export function relight() {
  if (isAsked || all.length === 0) return;
  // Those of all cards are made one after the other.
  isAsked = true;
  queueMicrotask(() => {
    isAsked = false;
    turn();
  });
}

/** Has these go on and off from now on, for as long as they are on the page. Those of the same round go together. */
export function blink(nodes: Iterable<SVGElement | HTMLElement>) {
  if (!less) {
    less = matchMedia("(prefers-reduced-motion: reduce)");
    less.addEventListener("change", relight);
    document.addEventListener("visibilitychange", relight);
  }
  const since = performance.now();
  const steps = (node: SVGElement | HTMLElement, name: string, step: number) =>
    Math.round(((Number.parseFloat(node.style.getPropertyValue(name)) || 0) * 1000) / step) * step;
  // Half a round is a whole number of steps too.
  for (const node of nodes)
    all.push({
      node: new WeakRef(node),
      round: steps(node, "--round", STEP * 2) || 4000,
      ahead: steps(node, "--ahead", STEP),
      since,
    });
  relight();
}
