// What blinks in the drawings of a page. An animation of the browser would make each a layer of its own, and a page goes over all its layers
// in every picture it draws: lights on each card would cost more than the values do. So one clock turns them all on and off, only when one
// is due, and between that nothing of them is there to do.
interface Light {
  node: WeakRef<Element>;
  /** Milliseconds: how long it is on and off together, and how far ahead of the others. */
  round: number;
  ahead: number;
  since: number;
}

let all: Light[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;
/** Those that are due within so many ms are turned together. One that was only just made isn't on the page yet. */
const [TOGETHER, SOON] = [100, 1000];

/** How far it is in its half of a round, and whether that is the dark one. */
function placeOf({ round, ahead }: Light, now: number): [isDark: boolean, left: number] {
  const at = (now + ahead) % round;
  return [at >= round / 2, round / 2 - (at % (round / 2))];
}

function turn() {
  const now = performance.now();
  let next = Number.POSITIVE_INFINITY;
  all = all.filter((light) => {
    const node = light.node.deref();
    if (!node || (!node.isConnected && now - light.since > SOON)) return false;
    // One that is due in a moment is as good as there.
    const [isDark] = placeOf(light, now + TOGETHER / 2);
    if (node.hasAttribute("data-dark") !== isDark) node.toggleAttribute("data-dark", isDark);
    next = Math.min(next, placeOf(light, now + TOGETHER / 2)[1] + TOGETHER / 2);
    return true;
  });
  clearTimeout(timer);
  timer = all.length > 0 ? setTimeout(turn, next) : undefined;
}

let isAsked = false;
/** Has these go on and off from now on, for as long as they are on the page. Those of the same round go together. */
export function blink(nodes: Iterable<SVGElement>) {
  const since = performance.now();
  const seconds = (node: SVGElement, name: string) => Number.parseFloat(node.style.getPropertyValue(name)) || 0;
  for (const node of nodes) {
    const [round, ahead] = [seconds(node, "--round") || 4, seconds(node, "--ahead")].map((one) => one * 1000);
    all.push({ node: new WeakRef(node), round, ahead, since });
  }
  if (isAsked) return;
  // Those of all cards are made one after the other.
  isAsked = true;
  queueMicrotask(() => {
    isAsked = false;
    turn();
  });
}
